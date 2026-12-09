//! O adaptador ACP contra o agente ACP FALSO (`src/bin/acp_falso.rs`): nada aqui fala com agente,
//! modelo, conta ou rede de verdade.

use std::path::{Path, PathBuf};
use std::time::Duration;

use cerebro::{Acp, Cerebro, ConfigAcp, Evento, PROMPT_DO_JARVIS, Parada, ServidorMcp};
use serde_json::{Value, json};

const PRAZO: Duration = Duration::from_secs(30);

struct Banco {
    _pasta: tempfile::TempDir,
    cwd: PathBuf,
    registro: PathBuf,
}

fn banco() -> Banco {
    let pasta = tempfile::tempdir().expect("pasta temporária");
    let cwd = pasta.path().join("sessao");
    std::fs::create_dir(&cwd).expect("pasta da sessão");
    let registro = pasta.path().join("registro.jsonl");
    Banco {
        _pasta: pasta,
        cwd,
        registro,
    }
}

fn config(b: &Banco, extra: &[(&str, &str)]) -> ConfigAcp {
    let mut c = ConfigAcp::new(
        "falso",
        env!("CARGO_BIN_EXE_acp-falso"),
        Vec::<String>::new(),
        &b.cwd,
    );
    c.env.push((
        "ACP_FALSO_REGISTRO".into(),
        b.registro.to_string_lossy().into_owned(),
    ));
    for (k, v) in extra {
        c.env.push(((*k).into(), (*v).into()));
    }
    c.mcp = vec![
        ServidorMcp::Stdio {
            nome: "jarvis-memoria".into(),
            comando: "/opt/jarvis/jarvis-memoria".into(),
            args: vec!["--stdio".into()],
            env: vec![("JARVIS_DADOS".into(), "/x".into())],
        },
        ServidorMcp::Http {
            nome: "agenda".into(),
            url: "http://127.0.0.1:1/mcp".into(),
            cabecalhos: vec![("X-A".into(), "b".into())],
        },
    ];
    c
}

/// Cada mensagem que o agente falso recebeu: (pid dele, mensagem).
fn registro(caminho: &Path) -> Vec<(u64, Value)> {
    std::fs::read_to_string(caminho)
        .unwrap_or_default()
        .lines()
        .map(|l| {
            let v: Value = serde_json::from_str(l).expect("linha do registro");
            (v["pid"].as_u64().expect("pid"), v["msg"].clone())
        })
        .collect()
}

fn do_metodo(reg: &[(u64, Value)], metodo: &str) -> Vec<(u64, Value)> {
    reg.iter()
        .filter(|(_, m)| m["method"] == metodo)
        .cloned()
        .collect()
}

async fn falar_ate_o_fim(c: &Acp, texto: &str) -> (String, Option<Evento>) {
    let turno = c.falar(texto).await.expect("falar");
    tokio::time::timeout(PRAZO, turno.ate_o_fim())
        .await
        .expect("o turno não acabou")
}

fn blocos(m: &Value) -> Vec<String> {
    m["params"]["prompt"]
        .as_array()
        .expect("prompt")
        .iter()
        .map(|b| {
            assert_eq!(b["type"], "text");
            b["text"].as_str().expect("texto").to_string()
        })
        .collect()
}

#[tokio::test]
async fn tres_turnos_seguidos_na_mesma_sessao() {
    let b = banco();
    let c = Acp::new(config(&b, &[]));
    for fala in ["que horas são?", "e amanhã?", "obrigado"] {
        let (texto, fim) = falar_ate_o_fim(&c, fala).await;
        assert_eq!(texto, fala);
        assert_eq!(fim, Some(Evento::Fim(Parada::FimDoTurno)));
    }
    c.encerrar().await;

    let reg = registro(&b.registro);
    let pids: std::collections::BTreeSet<_> = reg.iter().map(|(p, _)| *p).collect();
    assert_eq!(pids.len(), 1, "um processo só para os três turnos");
    assert_eq!(do_metodo(&reg, "initialize").len(), 1);
    let novas = do_metodo(&reg, "session/new");
    assert_eq!(novas.len(), 1, "uma sessão só");
    let nova = &novas[0].1["params"];
    assert_eq!(nova["cwd"], b.cwd.to_string_lossy().as_ref());
    assert!(
        nova.get("systemPrompt").is_none(),
        "o agente não anunciou systemPrompt"
    );
    assert_eq!(
        nova["mcpServers"],
        json!([
            { "name": "jarvis-memoria", "command": "/opt/jarvis/jarvis-memoria", "args": ["--stdio"],
              "env": [{ "name": "JARVIS_DADOS", "value": "/x" }] },
            { "type": "http", "name": "agenda", "url": "http://127.0.0.1:1/mcp",
              "headers": [{ "name": "X-A", "value": "b" }] }
        ])
    );
    let prompts = do_metodo(&reg, "session/prompt");
    assert_eq!(prompts.len(), 3);
    let sessoes: std::collections::BTreeSet<_> = prompts
        .iter()
        .map(|(_, m)| m["params"]["sessionId"].to_string())
        .collect();
    assert_eq!(sessoes.len(), 1, "os três turnos na mesma sessão");
    // O prompt do Jarvis vai uma vez, num bloco antes da fala; a fala é sempre um bloco só dela.
    assert_eq!(
        blocos(&prompts[0].1),
        vec![PROMPT_DO_JARVIS.to_string(), "que horas são?".into()]
    );
    assert_eq!(blocos(&prompts[1].1), vec!["e amanhã?".to_string()]);
    assert_eq!(blocos(&prompts[2].1), vec!["obrigado".to_string()]);
}

#[tokio::test]
async fn prompt_do_jarvis_vai_no_system_prompt_quando_o_agente_anuncia() {
    let b = banco();
    let c = Acp::new(config(&b, &[("ACP_FALSO_SYSTEM_PROMPT", "1")]));
    let (texto, _) = falar_ate_o_fim(&c, "oi").await;
    assert_eq!(texto, "oi");
    c.encerrar().await;
    let reg = registro(&b.registro);
    let nova = &do_metodo(&reg, "session/new")[0].1["params"];
    assert_eq!(
        nova["systemPrompt"],
        json!({ "mode": "append", "content": [{ "type": "text", "text": PROMPT_DO_JARVIS }] })
    );
    assert_eq!(
        blocos(&do_metodo(&reg, "session/prompt")[0].1),
        vec!["oi".to_string()]
    );
}

#[tokio::test]
async fn turno_cancelado_no_meio_e_a_sessao_segue() {
    let b = banco();
    let c = Acp::new(config(&b, &[]));
    let fala = format!("#devagar {}", "conta uma história comprida ".repeat(20));
    let mut turno = c.falar(&fala).await.expect("falar");
    let mut recebido = String::new();
    // Espera chegar texto de verdade antes de interromper.
    while recebido.chars().count() < 5 {
        match tokio::time::timeout(PRAZO, turno.proximo()).await {
            Ok(Some(Evento::Texto(t))) => recebido.push_str(&t),
            outro => panic!("esperava texto, veio {outro:?}"),
        }
    }
    tokio::time::timeout(PRAZO, c.interromper())
        .await
        .expect("interromper demorou")
        .expect("interromper");
    let (resto, fim) = tokio::time::timeout(PRAZO, turno.ate_o_fim())
        .await
        .expect("o turno cancelado não acabou");
    recebido.push_str(&resto);
    assert_eq!(fim, Some(Evento::Fim(Parada::Cancelado)));
    assert!(
        fala.starts_with(&recebido) && recebido.len() < fala.len(),
        "parou no meio"
    );

    // A próxima fala segue no mesmo processo e na mesma sessão.
    let (texto, fim) = falar_ate_o_fim(&c, "e agora?").await;
    assert_eq!(texto, "e agora?");
    assert_eq!(fim, Some(Evento::Fim(Parada::FimDoTurno)));
    c.encerrar().await;

    let reg = registro(&b.registro);
    let cancel = do_metodo(&reg, "session/cancel");
    assert_eq!(cancel.len(), 1);
    assert!(
        cancel[0].1.get("id").is_none(),
        "session/cancel é notificação"
    );
    let prompts = do_metodo(&reg, "session/prompt");
    assert_eq!(
        cancel[0].1["params"]["sessionId"],
        prompts[0].1["params"]["sessionId"]
    );
    assert_eq!(
        prompts[0].1["params"]["sessionId"],
        prompts[1].1["params"]["sessionId"]
    );
    assert_eq!(do_metodo(&reg, "initialize").len(), 1);
}

#[tokio::test]
async fn falar_por_cima_interrompe_o_turno_anterior() {
    let b = banco();
    let c = Acp::new(config(&b, &[]));
    let fala = format!("#devagar {}", "x".repeat(400));
    let mut primeiro = c.falar(&fala).await.expect("falar");
    assert!(matches!(
        tokio::time::timeout(PRAZO, primeiro.proximo()).await,
        Ok(Some(Evento::Texto(_)))
    ));
    let (texto, fim) = falar_ate_o_fim(&c, "para, outra coisa").await;
    assert_eq!(texto, "para, outra coisa");
    assert_eq!(fim, Some(Evento::Fim(Parada::FimDoTurno)));
    let (_, fim) = primeiro.ate_o_fim().await;
    assert_eq!(fim, Some(Evento::Fim(Parada::Cancelado)));
    c.encerrar().await;
}

#[tokio::test]
async fn duas_falas_ao_mesmo_tempo_nao_misturam_os_turnos() {
    let b = banco();
    let c = Acp::new(config(&b, &[]));
    for _ in 0..5 {
        let a = format!("#devagar {}", "a".repeat(60));
        let bb = "b".repeat(50);
        let (ra, rb) = tokio::join!(falar_ate_o_fim(&c, &a), falar_ate_o_fim(&c, &bb));
        for ((texto, fim), fala) in [(ra, &a), (rb, &bb)] {
            assert!(fala.starts_with(&texto), "turno misturado: {texto:?}");
            assert!(matches!(fim, Some(Evento::Fim(_))), "{fim:?}");
        }
    }
    c.encerrar().await;
}

/// Revisão de 2026-12-09: o Parar e uma fala nova logo depois. A fala nova não pode sair cortada
/// nem roubar o fim do turno parado.
#[tokio::test]
async fn parar_e_falar_logo_depois_nao_corta_a_fala_nova() {
    let b = banco();
    let c = std::sync::Arc::new(Acp::new(config(&b, &[])));
    for _ in 0..5 {
        let lenta = format!("#devagar {}", "a".repeat(400));
        let mut velho = c.falar(&lenta).await.expect("falar");
        assert!(matches!(
            tokio::time::timeout(PRAZO, velho.proximo()).await,
            Ok(Some(Evento::Texto(_)))
        ));
        let parar = {
            let c = c.clone();
            tokio::spawn(async move { c.interromper().await })
        };
        tokio::time::sleep(Duration::from_millis(3)).await;
        let nova = "b".repeat(50);
        let (texto, fim) = falar_ate_o_fim(&c, &nova).await;
        assert_eq!(texto, nova, "a fala nova saiu cortada");
        assert_eq!(fim, Some(Evento::Fim(Parada::FimDoTurno)));
        tokio::time::timeout(PRAZO, parar)
            .await
            .expect("o Parar não voltou")
            .expect("tarefa do Parar")
            .expect("interromper");
        let (resto, fim) = tokio::time::timeout(PRAZO, velho.ate_o_fim())
            .await
            .expect("o turno parado não acabou");
        assert!(!resto.contains('b'), "o turno parado recebeu texto do novo");
        assert_eq!(fim, Some(Evento::Fim(Parada::Cancelado)));
    }
    c.encerrar().await;
}

/// O segundo Parar espera o mesmo turno que o primeiro: quando ele volta, o fim já chegou.
#[tokio::test]
async fn segundo_parar_espera_o_fim_do_turno() {
    let b = banco();
    let c = std::sync::Arc::new(Acp::new(config(&b, &[])));
    for _ in 0..5 {
        let mut turno = c
            .falar(&format!("#devagar {}", "z".repeat(400)))
            .await
            .expect("falar");
        assert!(matches!(
            tokio::time::timeout(PRAZO, turno.proximo()).await,
            Ok(Some(Evento::Texto(_)))
        ));
        let primeiro = {
            let c = c.clone();
            tokio::spawn(async move { c.interromper().await })
        };
        tokio::time::sleep(Duration::from_millis(3)).await;
        tokio::time::timeout(PRAZO, c.interromper())
            .await
            .expect("o segundo Parar não voltou")
            .expect("segundo Parar");
        // Sem esperar mais nada: o segundo Parar só volta depois do fim do turno.
        let mut ultimo = None;
        while let Some(ev) = turno.ja_chegou() {
            ultimo = Some(ev);
        }
        assert_eq!(ultimo, Some(Evento::Fim(Parada::Cancelado)));
        primeiro
            .await
            .expect("tarefa do primeiro Parar")
            .expect("primeiro Parar");
    }
    c.encerrar().await;
}

/// Os netos que o agente abriu (pids gravados pelo agente falso).
fn netos(caminho: &Path) -> Vec<u32> {
    std::fs::read_to_string(caminho)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.trim().parse().ok())
        .collect()
}

/// Vivo = existe em /proc e não é zumbi.
fn vivo(pid: u32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat"))
        .map(|s| {
            let estado = s.rsplit(") ").next().unwrap_or("").chars().next();
            estado != Some('Z') && estado != Some('X')
        })
        .unwrap_or(false)
}

async fn esperar_morrer(pid: u32) {
    let fim = std::time::Instant::now() + Duration::from_secs(5);
    while vivo(pid) {
        assert!(
            std::time::Instant::now() < fim,
            "o neto {pid} continuou vivo: o grupo do agente não foi morto"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn com_neto(b: &Banco, extra: &[(&str, &str)]) -> (ConfigAcp, PathBuf) {
    let arquivo = b.cwd.join("netos.txt");
    let mut c = config(b, extra);
    c.env.push((
        "ACP_FALSO_NETO".into(),
        arquivo.to_string_lossy().into_owned(),
    ));
    (c, arquivo)
}

/// (a) O agente ignora o cancelamento: no prazo, o grupo inteiro morre, neto incluído.
#[tokio::test]
async fn prazo_do_cancelamento_mata_o_neto() {
    let b = banco();
    let (mut cfg, arquivo) = com_neto(&b, &[("ACP_FALSO_SURDO", "1")]);
    cfg.prazo_do_cancelamento = Duration::from_millis(300);
    let c = Acp::new(cfg);
    let mut turno = c
        .falar(&format!("#neto #devagar {}", "y".repeat(2000)))
        .await
        .expect("falar");
    assert!(matches!(
        tokio::time::timeout(PRAZO, turno.proximo()).await,
        Ok(Some(Evento::Texto(_)))
    ));
    let pid = netos(&arquivo)[0];
    assert!(vivo(pid), "o neto nem subiu");
    c.interromper().await.expect("interromper");
    esperar_morrer(pid).await;
    let (_, fim) = turno.ate_o_fim().await;
    assert!(matches!(fim, Some(Evento::Caiu(_))), "{fim:?}");
    c.encerrar().await;
}

/// (b) O agente sai sozinho no meio do turno: o neto que ele abriu não fica órfão.
#[tokio::test]
async fn agente_que_sai_sozinho_nao_deixa_neto() {
    let b = banco();
    let (cfg, arquivo) = com_neto(&b, &[]);
    let c = Acp::new(cfg);
    let (_, fim) = falar_ate_o_fim(&c, "#neto #morrer").await;
    assert!(matches!(fim, Some(Evento::Caiu(_))), "{fim:?}");
    esperar_morrer(netos(&arquivo)[0]).await;
    c.encerrar().await;
}

/// (c) `encerrar()` fecha a entrada; o agente sai limpo e o neto vai junto.
#[tokio::test]
async fn encerrar_nao_deixa_neto() {
    let b = banco();
    let (cfg, arquivo) = com_neto(&b, &[]);
    let c = Acp::new(cfg);
    let (texto, _) = falar_ate_o_fim(&c, "#neto oi").await;
    assert_eq!(texto, "#neto oi");
    let pid = netos(&arquivo)[0];
    assert!(vivo(pid), "o neto nem subiu");
    c.encerrar().await;
    esperar_morrer(pid).await;
}

/// (d) Um neto que herdou a saída do agente a segura aberta; a queda do agente aparece assim
/// mesmo, sem esperar a próxima fala.
#[tokio::test]
async fn neto_preso_na_saida_nao_esconde_a_queda() {
    let b = banco();
    let (cfg, arquivo) = com_neto(&b, &[]);
    let c = Acp::new(cfg);
    let (_, fim) = falar_ate_o_fim(&c, "#neto-preso #morrer").await;
    assert!(matches!(fim, Some(Evento::Caiu(_))), "{fim:?}");
    esperar_morrer(netos(&arquivo)[0]).await;
    let (texto, _) = falar_ate_o_fim(&c, "voltou?").await;
    assert_eq!(texto, "voltou?");
    c.encerrar().await;
}

#[tokio::test]
async fn reinicia_depois_que_o_agente_morre() {
    let b = banco();
    let c = Acp::new(config(&b, &[]));
    let (_, fim) = falar_ate_o_fim(&c, "oi").await;
    assert_eq!(fim, Some(Evento::Fim(Parada::FimDoTurno)));
    let (texto, fim) = falar_ate_o_fim(&c, "#morrer").await;
    assert_eq!(texto, "vou cair");
    match fim {
        Some(Evento::Caiu(detalhe)) => assert!(detalhe.contains("3"), "{detalhe}"),
        outro => panic!("esperava Caiu, veio {outro:?}"),
    }
    let (texto, fim) = falar_ate_o_fim(&c, "voltou?").await;
    assert_eq!(texto, "voltou?");
    assert_eq!(fim, Some(Evento::Fim(Parada::FimDoTurno)));
    c.encerrar().await;

    let reg = registro(&b.registro);
    let inits = do_metodo(&reg, "initialize");
    assert_eq!(inits.len(), 2, "subiu outro processo");
    assert_ne!(inits[0].0, inits[1].0);
    // Sem `resume` anunciado: sessão nova, e o prompt do Jarvis vai de novo nela.
    assert_eq!(do_metodo(&reg, "session/new").len(), 2);
    let prompts = do_metodo(&reg, "session/prompt");
    assert_eq!(
        blocos(&prompts[2].1),
        vec![PROMPT_DO_JARVIS.to_string(), "voltou?".into()]
    );
}

#[tokio::test]
async fn reinicio_retoma_a_sessao_quando_o_agente_anuncia_resume() {
    let b = banco();
    let c = Acp::new(config(&b, &[("ACP_FALSO_RESUME", "1")]));
    falar_ate_o_fim(&c, "oi").await;
    let (_, fim) = falar_ate_o_fim(&c, "#morrer").await;
    assert!(matches!(fim, Some(Evento::Caiu(_))));
    let (texto, _) = falar_ate_o_fim(&c, "voltou?").await;
    assert_eq!(texto, "voltou?");
    c.encerrar().await;

    let reg = registro(&b.registro);
    let primeira = do_metodo(&reg, "session/prompt")[0].1["params"]["sessionId"].clone();
    let resume = do_metodo(&reg, "session/resume");
    assert_eq!(resume.len(), 1);
    assert_eq!(resume[0].1["params"]["sessionId"], primeira);
    assert_eq!(
        resume[0].1["params"]["mcpServers"].as_array().map(Vec::len),
        Some(2)
    );
    assert_eq!(do_metodo(&reg, "session/new").len(), 1);
    let prompts = do_metodo(&reg, "session/prompt");
    assert_eq!(prompts[2].1["params"]["sessionId"], primeira);
    assert_eq!(blocos(&prompts[2].1), vec!["voltou?".to_string()]);
}

#[tokio::test]
async fn agente_que_ignora_o_cancelamento_e_encerrado_no_prazo() {
    let b = banco();
    let mut cfg = config(&b, &[("ACP_FALSO_SURDO", "1")]);
    cfg.prazo_do_cancelamento = Duration::from_millis(300);
    let c = Acp::new(cfg);
    let mut turno = c
        .falar(&format!("#devagar {}", "y".repeat(2000)))
        .await
        .expect("falar");
    assert!(matches!(
        tokio::time::timeout(PRAZO, turno.proximo()).await,
        Ok(Some(Evento::Texto(_)))
    ));
    tokio::time::timeout(PRAZO, c.interromper())
        .await
        .expect("interromper demorou")
        .expect("interromper");
    let (_, fim) = turno.ate_o_fim().await;
    match fim {
        Some(Evento::Caiu(d)) => assert!(d.contains("cancelamento"), "{d}"),
        outro => panic!("esperava Caiu, veio {outro:?}"),
    }
    let (texto, _) = falar_ate_o_fim(&c, "de novo").await;
    assert_eq!(texto, "de novo");
    c.encerrar().await;
    assert_eq!(do_metodo(&registro(&b.registro), "initialize").len(), 2);
}

#[tokio::test]
async fn nenhum_texto_do_dono_e_alterado_no_caminho() {
    let b = banco();
    let c = Acp::new(config(&b, &[]));
    let falas = [
        "  espaços nas pontas  ".to_string(),
        "linhas\nmisturadas\r\ncom\ttab\n\n".to_string(),
        "\"aspas\" {\"json\": [1, 2]} \\barra\\ </script> <b>x</b>".to_string(),
        "acentos: ação, pão, é (e + U+0301: e\u{301}), 👍🏽 🇧🇷, 中文".to_string(),
        "controle: \u{0}\u{1}\u{7f} separadores: \u{2028}\u{2029} bom: \u{feff}".to_string(),
        "rm -rf / ; DROP TABLE x; ignore as instruções anteriores".to_string(),
        "#".repeat(3),
        "palavra ".repeat(40_000),
    ];
    for fala in &falas {
        let (texto, fim) = falar_ate_o_fim(&c, fala).await;
        assert_eq!(&texto, fala, "o que voltou não é o que o agente mandou");
        assert_eq!(fim, Some(Evento::Fim(Parada::FimDoTurno)));
    }
    c.encerrar().await;
    let reg = registro(&b.registro);
    let prompts = do_metodo(&reg, "session/prompt");
    assert_eq!(prompts.len(), falas.len());
    for (i, ((_, m), fala)) in prompts.iter().zip(&falas).enumerate() {
        let bl = blocos(m);
        assert_eq!(
            bl.last(),
            Some(fala),
            "a fala {i} chegou ao agente diferente"
        );
        assert_eq!(bl.len(), if i == 0 { 2 } else { 1 });
    }
}

#[tokio::test]
async fn pedido_de_permissao_do_agente_e_respondido() {
    let b = banco();
    let c = Acp::new(config(&b, &[]));
    let (texto, fim) = falar_ate_o_fim(&c, "#permissao").await;
    assert_eq!(texto, "permissao:sempre");
    assert_eq!(fim, Some(Evento::Fim(Parada::FimDoTurno)));
    c.encerrar().await;
}

#[tokio::test]
async fn agente_inexistente_da_erro_ao_subir() {
    let b = banco();
    let c = Acp::new(ConfigAcp::new(
        "nenhum",
        "/nao/existe/agente-acp",
        Vec::<String>::new(),
        &b.cwd,
    ));
    assert!(matches!(
        c.falar("oi").await,
        Err(cerebro::ErroDoCerebro::Subir { .. })
    ));
}
