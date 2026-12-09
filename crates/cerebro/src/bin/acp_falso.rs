//! Agente ACP FALSO, só para os testes do `cerebro`: fala ACP v1 por stdio como `opencode acp` e
//! `dsh --profile acp`, sem modelo, conta ou rede.
//!
//! Responde a cada `session/prompt` repetindo, em pedaços, o texto do ÚLTIMO bloco (a fala), tal
//! como chegou. Marcas na fala mudam o comportamento (é um dublê de teste, não o Jarvis):
//! - `#devagar`: um caractere por vez, 15 ms entre eles, parando no `session/cancel`;
//! - `#morrer`: manda um pedaço e sai com código 3 no meio do turno;
//! - `#permissao`: pede `session/request_permission` e responde `permissao:<optionId escolhido>`;
//! - `#neto` / `#neto-preso`: antes de responder, abre um `sleep 300` no grupo dele (o pid vai para
//!   `ACP_FALSO_NETO`); o preso herda a saída padrão do agente.
//!
//! Ambiente: `ACP_FALSO_REGISTRO` (arquivo JSONL onde cada mensagem recebida é gravada com o pid),
//! `ACP_FALSO_SYSTEM_PROMPT=1` (anuncia `sessionCapabilities.systemPrompt`), `ACP_FALSO_RESUME=1`
//! (anuncia `sessionCapabilities.resume`), `ACP_FALSO_SURDO=1` (ignora o `session/cancel`).

use std::fs::{File, OpenOptions};
use std::io::{BufRead, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

type Saida = Arc<Mutex<std::io::Stdout>>;

fn liga(nome: &str) -> bool {
    std::env::var(nome).is_ok_and(|v| v == "1")
}

fn enviar(saida: &Saida, msg: &Value) {
    let mut s = saida.lock().unwrap_or_else(|e| e.into_inner());
    let _ = writeln!(s, "{msg}");
    let _ = s.flush();
}

fn registrar(registro: &Option<Mutex<File>>, msg: &Value) {
    if let Some(f) = registro {
        let linha = json!({ "pid": std::process::id(), "msg": msg });
        let mut f = f.lock().unwrap_or_else(|e| e.into_inner());
        let _ = writeln!(f, "{linha}");
        let _ = f.flush();
    }
}

fn pedacos(texto: &str, tamanho: usize) -> Vec<String> {
    let chars: Vec<char> = texto.chars().collect();
    chars.chunks(tamanho).map(|c| c.iter().collect()).collect()
}

fn atualizar(saida: &Saida, sessao: &str, texto: &str) {
    enviar(
        saida,
        &json!({ "jsonrpc": "2.0", "method": "session/update", "params": {
            "sessionId": sessao,
            "update": { "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": texto } }
        }}),
    );
}

fn main() {
    let registro = std::env::var_os("ACP_FALSO_REGISTRO").and_then(|p| {
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(p)
            .ok()
            .map(Mutex::new)
    });
    let registro = Arc::new(registro);
    let saida: Saida = Arc::new(Mutex::new(std::io::stdout()));
    let cancelado = Arc::new(AtomicBool::new(false));
    let surdo = liga("ACP_FALSO_SURDO");

    // Quem lê a entrada: o cancelamento é visto na hora, mesmo com um turno correndo.
    let (trabalho_tx, trabalho) = channel::<Value>();
    let (respostas_tx, respostas) = channel::<Value>();
    {
        let (registro, cancelado) = (registro.clone(), cancelado.clone());
        std::thread::spawn(move || {
            for linha in std::io::stdin().lock().lines() {
                let Ok(linha) = linha else { break };
                let Ok(msg) = serde_json::from_str::<Value>(&linha) else {
                    continue;
                };
                registrar(&registro, &msg);
                match msg.get("method").and_then(Value::as_str) {
                    Some("session/cancel") => {
                        if !surdo {
                            cancelado.store(true, Ordering::SeqCst);
                        }
                    }
                    Some(_) => {
                        let _ = trabalho_tx.send(msg);
                    }
                    None => {
                        let _ = respostas_tx.send(msg);
                    }
                }
            }
            // Fim da entrada: o agente ACP sai limpo.
            std::process::exit(0);
        });
    }

    let mut sessoes = 0u32;
    for msg in trabalho {
        let id = msg.get("id").cloned();
        let metodo = msg
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let params = msg.get("params").cloned().unwrap_or(Value::Null);
        let resultado = match metodo {
            "initialize" => {
                let mut caps = json!({ "loadSession": false, "promptCapabilities": {}, "sessionCapabilities": {} });
                if liga("ACP_FALSO_SYSTEM_PROMPT") {
                    caps["sessionCapabilities"]["systemPrompt"] = json!({});
                }
                if liga("ACP_FALSO_RESUME") {
                    caps["sessionCapabilities"]["resume"] = json!({});
                }
                json!({ "protocolVersion": 1, "agentCapabilities": caps, "authMethods": [],
                        "agentInfo": { "name": "acp-falso", "version": "0" } })
            }
            "session/new" => {
                sessoes += 1;
                json!({ "sessionId": format!("falso-{}-{sessoes}", std::process::id()) })
            }
            "session/resume" => json!({}),
            "session/prompt" => turno(&saida, &params, &cancelado, &respostas),
            _ => {
                if let Some(id) = id {
                    enviar(
                        &saida,
                        &json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": "não sei" } }),
                    );
                }
                continue;
            }
        };
        if let Some(id) = id {
            enviar(
                &saida,
                &json!({ "jsonrpc": "2.0", "id": id, "result": resultado }),
            );
        }
    }
}

/// Abre um `sleep 300` no grupo do agente (como um servidor MCP que ele subiria) e grava o pid em
/// `ACP_FALSO_NETO`. Preso: o neto herda a saída padrão do agente e a segura aberta.
fn abrir_neto(preso: bool) {
    let mut cmd = std::process::Command::new("sleep");
    cmd.arg("300")
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    if !preso {
        cmd.stdout(std::process::Stdio::null());
    }
    let Ok(neto) = cmd.spawn() else { return };
    if let Some(caminho) = std::env::var_os("ACP_FALSO_NETO")
        && let Ok(mut f) = OpenOptions::new().create(true).append(true).open(caminho)
    {
        let _ = writeln!(f, "{}", neto.id());
    }
    // O `Child` sai de cena sem esperar: o neto continua vivo (quem o colhe é o init).
}

fn turno(
    saida: &Saida,
    params: &Value,
    cancelado: &AtomicBool,
    respostas: &Receiver<Value>,
) -> Value {
    let sessao = params
        .get("sessionId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let fala = params
        .get("prompt")
        .and_then(Value::as_array)
        .and_then(|b| b.last())
        .and_then(|b| b.get("text"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    if fala.contains("#neto") {
        abrir_neto(fala.contains("#neto-preso"));
    }
    let parada = if fala.contains("#morrer") {
        atualizar(saida, sessao, "vou cair");
        std::process::exit(3);
    } else if fala.contains("#permissao") {
        enviar(
            saida,
            &json!({ "jsonrpc": "2.0", "id": "perm-1", "method": "session/request_permission", "params": {
                "sessionId": sessao,
                "toolCall": { "toolCallId": "t1", "title": "apagar arquivo", "kind": "delete", "status": "pending" },
                "options": [
                    { "optionId": "nao", "name": "Não", "kind": "reject_once" },
                    { "optionId": "uma", "name": "Desta vez", "kind": "allow_once" },
                    { "optionId": "sempre", "name": "Sempre", "kind": "allow_always" }
                ]
            }}),
        );
        let escolha = respostas
            .recv_timeout(Duration::from_secs(10))
            .ok()
            .and_then(|r| r.pointer("/result/outcome/optionId").cloned())
            .map_or_else(
                || "nenhuma".to_string(),
                |v| v.as_str().unwrap_or("?").to_string(),
            );
        atualizar(saida, sessao, &format!("permissao:{escolha}"));
        "end_turn"
    } else if fala.contains("#devagar") {
        let mut parada = "end_turn";
        for c in pedacos(&fala, 1) {
            if cancelado.load(Ordering::SeqCst) {
                parada = "cancelled";
                break;
            }
            atualizar(saida, sessao, &c);
            std::thread::sleep(Duration::from_millis(15));
        }
        parada
    } else {
        for p in pedacos(&fala, 7) {
            atualizar(saida, sessao, &p);
        }
        "end_turn"
    };
    cancelado.store(false, Ordering::SeqCst);
    json!({ "stopReason": parada })
}
