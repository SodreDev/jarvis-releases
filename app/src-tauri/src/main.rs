//! A janela do Jarvis, fatia 1 (`docs/estudos/harness-rust-tauri.md` §11): uma caixa de texto e a
//! resposta do cérebro em streaming. O app não pensa: a fala vai ao cérebro como foi digitada e o
//! que volta é mostrado como veio.
//!
//! O cérebro é escolhido por `JARVIS_CEREBRO`: `opencode` (padrão, `opencode acp`), `dsh`
//! (`dsh --profile acp`) ou a linha de comando de qualquer agente ACP por stdio.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use cerebro::{Acp, Cerebro, ConfigAcp, Evento, Parada};
use serde::Serialize;
use tauri::State;
use tauri::ipc::Channel;

/// O que a janela recebe de um turno.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "tipo", content = "dados")]
enum DaResposta {
    Texto(String),
    Pensamento(String),
    Ferramenta {
        titulo: String,
        estado: Option<String>,
    },
    /// O turno acabou; `motivo` é o `stopReason` em português.
    Fim {
        motivo: String,
    },
    /// O processo do agente caiu; a próxima fala sobe outro.
    Caiu(String),
    /// Não deu nem para mandar a fala (o agente não sobe, recusou a sessão…).
    Erro(String),
}

fn da_resposta(ev: Evento) -> DaResposta {
    match ev {
        Evento::Texto(t) => DaResposta::Texto(t),
        Evento::Pensamento(t) => DaResposta::Pensamento(t),
        Evento::Ferramenta { titulo, estado, .. } => DaResposta::Ferramenta { titulo, estado },
        Evento::Fim(p) => DaResposta::Fim {
            motivo: match p {
                Parada::FimDoTurno => "fim_do_turno".into(),
                Parada::Cancelado => "cancelado".into(),
                Parada::LimiteDeTokens => "limite_de_tokens".into(),
                Parada::LimiteDePedidos => "limite_de_pedidos".into(),
                Parada::Recusa => "recusa".into(),
                Parada::Outro(o) => o,
            },
        },
        Evento::Caiu(d) => DaResposta::Caiu(d),
    }
}

/// O cérebro escolhido em `JARVIS_CEREBRO`, rodando na pasta da sessão.
fn config_do_cerebro(escolha: Option<&str>, sessao: &Path) -> ConfigAcp {
    match escolha.map(str::trim) {
        None | Some("" | "opencode") => ConfigAcp::opencode(sessao),
        Some("dsh") => ConfigAcp::deepseek_harness(sessao),
        Some(linha) => {
            let mut partes = linha.split_whitespace().map(str::to_string);
            let comando = partes.next().unwrap_or_default();
            ConfigAcp::new(comando.clone(), comando, partes, sessao)
        }
    }
}

/// `$XDG_DATA_HOME/jarvis/sessao` (ou `~/.local/share/jarvis/sessao`): a pasta própria onde o
/// agente roda, para as regras de outros projetos do dono não entrarem no Jarvis.
fn pasta_da_sessao(xdg_data_home: Option<PathBuf>, home: Option<PathBuf>) -> Option<PathBuf> {
    let dados = xdg_data_home
        .filter(|p| p.is_absolute())
        .or_else(|| home.map(|h| h.join(".local").join("share")))?;
    Some(dados.join("jarvis").join("sessao"))
}

struct Estado {
    cerebro: Arc<Acp>,
}

#[tauri::command]
async fn falar(
    texto: String,
    canal: Channel<DaResposta>,
    estado: State<'_, Estado>,
) -> Result<(), String> {
    let cerebro = estado.cerebro.clone();
    let mut turno = match cerebro.falar(&texto).await {
        Ok(t) => t,
        Err(e) => {
            let _ = canal.send(DaResposta::Erro(e.to_string()));
            return Ok(());
        }
    };
    while let Some(ev) = turno.proximo().await {
        if canal.send(da_resposta(ev)).is_err() {
            break; // a janela fechou
        }
    }
    Ok(())
}

#[tauri::command]
async fn interromper(estado: State<'_, Estado>) -> Result<(), String> {
    estado
        .cerebro
        .interromper()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn nome_do_cerebro(estado: State<'_, Estado>) -> String {
    estado.cerebro.nome().to_string()
}

fn main() {
    let sessao = pasta_da_sessao(
        std::env::var_os("XDG_DATA_HOME").map(PathBuf::from),
        std::env::var_os("HOME").map(PathBuf::from),
    )
    .unwrap_or_else(|| std::env::temp_dir().join("jarvis-sessao"));
    if let Err(e) = std::fs::create_dir_all(&sessao) {
        eprintln!("jarvis: não consegui criar {}: {e}", sessao.display());
    }
    let escolha = std::env::var("JARVIS_CEREBRO").ok();
    let cerebro = Arc::new(Acp::new(config_do_cerebro(escolha.as_deref(), &sessao)));

    // Sobe o agente já, para a primeira fala não pagar a partida; um erro aqui reaparece na fala.
    let aquecer = cerebro.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = aquecer.iniciar().await {
            eprintln!("jarvis: o cérebro não subiu: {e}");
        }
    });

    let fechar = cerebro.clone();
    let app = tauri::Builder::default()
        .manage(Estado { cerebro })
        .invoke_handler(tauri::generate_handler![
            falar,
            interromper,
            nome_do_cerebro
        ])
        .build(tauri::generate_context!());
    match app {
        Ok(app) => app.run(move |_, ev| {
            if let tauri::RunEvent::Exit = ev {
                tauri::async_runtime::block_on(fechar.encerrar());
            }
        }),
        Err(e) => {
            eprintln!("jarvis: a janela não abriu: {e}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn escolha_do_cerebro() {
        let s = Path::new("/s");
        let c = config_do_cerebro(None, s);
        assert_eq!(
            (c.comando.as_str(), c.args.clone()),
            ("opencode", vec!["acp".to_string()])
        );
        let c = config_do_cerebro(Some("dsh"), s);
        assert_eq!(c.args, vec!["--profile".to_string(), "acp".into()]);
        let c = config_do_cerebro(Some(" /opt/agente --acp -v "), s);
        assert_eq!(c.comando, "/opt/agente");
        assert_eq!(c.args, vec!["--acp".to_string(), "-v".into()]);
        assert_eq!(c.cwd, PathBuf::from("/s"));
    }

    #[test]
    fn pasta_da_sessao_segue_o_xdg() {
        assert_eq!(
            pasta_da_sessao(Some("/x".into()), Some("/h".into())),
            Some(PathBuf::from("/x/jarvis/sessao"))
        );
        assert_eq!(
            pasta_da_sessao(Some("relativo".into()), Some("/h".into())),
            Some(PathBuf::from("/h/.local/share/jarvis/sessao"))
        );
        assert_eq!(pasta_da_sessao(None, None), None);
    }

    #[test]
    fn eventos_viram_mensagens_da_janela_sem_mexer_no_texto() {
        let t = "  linha\n\"x\"  ".to_string();
        assert_eq!(da_resposta(Evento::Texto(t.clone())), DaResposta::Texto(t));
        assert_eq!(
            da_resposta(Evento::Fim(Parada::Cancelado)),
            DaResposta::Fim {
                motivo: "cancelado".into()
            }
        );
        // O formato que o `app.js` lê.
        let json = serde_json::to_string(&DaResposta::Ferramenta {
            titulo: "ler".into(),
            estado: None,
        })
        .expect("json");
        assert_eq!(
            json,
            r#"{"tipo":"ferramenta","dados":{"titulo":"ler","estado":null}}"#
        );
    }
}
