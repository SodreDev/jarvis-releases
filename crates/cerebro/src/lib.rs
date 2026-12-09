//! O cérebro do Jarvis (ADR-0075, `docs/estudos/harness-rust-tauri.md` §2.0 e §5).
//!
//! O app não pensa: ele sobe uma CLI de agente e conversa com ela. O núcleo fala **ACP** (Agent
//! Client Protocol) por stdio com `opencode acp` ou `dsh --profile acp` (decisão do dono,
//! 2026-12-09); qualquer agente ACP serve. A fala do dono vai ao agente como veio, sem filtro,
//! regex, validador nem teto de passos; o que volta é repassado como veio.

mod acp;
mod processo;

use std::collections::VecDeque;

use async_trait::async_trait;
use tokio::sync::mpsc;

pub use acp::{Acp, ConfigAcp};

/// O prompt do Jarvis: quem ele é e a única instrução de estilo (responder curto).
pub const PROMPT_DO_JARVIS: &str = include_str!("../jarvis.md");

/// O que o cérebro diz durante um turno, já sem o dialeto do agente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Evento {
    /// Pedaço da resposta (o que vai para a tela e para o TTS).
    Texto(String),
    /// Pedaço do raciocínio que o agente expõe.
    Pensamento(String),
    /// Uma chamada de ferramenta começou ou mudou de estado.
    Ferramenta {
        id: String,
        titulo: String,
        estado: Option<String>,
    },
    /// O turno acabou; o processo continua vivo para a próxima fala.
    Fim(Parada),
    /// O processo do agente morreu no meio do turno (o detalhe é o fim do stderr dele). A próxima
    /// fala sobe outro.
    Caiu(String),
}

/// Por que o turno acabou (o `stopReason` do ACP).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Parada {
    /// `end_turn`: o modelo terminou.
    FimDoTurno,
    /// `cancelled`: o dono interrompeu.
    Cancelado,
    /// `max_tokens`.
    LimiteDeTokens,
    /// `max_turn_requests`.
    LimiteDePedidos,
    /// `refusal`.
    Recusa,
    /// Outro motivo, ou um erro que o agente devolveu ao pedido do turno.
    Outro(String),
}

impl Parada {
    fn do_acp(motivo: &str) -> Self {
        match motivo {
            "end_turn" => Self::FimDoTurno,
            "cancelled" => Self::Cancelado,
            "max_tokens" => Self::LimiteDeTokens,
            "max_turn_requests" => Self::LimiteDePedidos,
            "refusal" => Self::Recusa,
            outro => Self::Outro(outro.to_string()),
        }
    }
}

/// Um servidor MCP que o agente deve subir para esta sessão (repassado no `session/new`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServidorMcp {
    Stdio {
        nome: String,
        /// Caminho absoluto do programa (o ACP pede absoluto; o agente sobe sem shell).
        comando: String,
        args: Vec<String>,
        env: Vec<(String, String)>,
    },
    Http {
        nome: String,
        url: String,
        cabecalhos: Vec<(String, String)>,
    },
}

/// Os eventos de um turno, em ordem. Termina depois de [`Evento::Fim`] ou [`Evento::Caiu`].
#[derive(Debug)]
pub struct Turno {
    eventos: mpsc::UnboundedReceiver<Evento>,
}

impl Turno {
    /// O próximo evento; `None` quando o turno acabou.
    pub async fn proximo(&mut self) -> Option<Evento> {
        self.eventos.recv().await
    }

    /// O próximo evento que já chegou, sem esperar.
    pub fn ja_chegou(&mut self) -> Option<Evento> {
        self.eventos.try_recv().ok()
    }

    /// Lê até o fim: o texto da resposta, junto, e o último evento (`Fim` ou `Caiu`).
    pub async fn ate_o_fim(mut self) -> (String, Option<Evento>) {
        let mut texto = String::new();
        let mut ultimo = None;
        while let Some(ev) = self.proximo().await {
            match ev {
                Evento::Texto(t) => texto.push_str(&t),
                ev @ (Evento::Fim(_) | Evento::Caiu(_)) => ultimo = Some(ev),
                _ => {}
            }
        }
        (texto, ultimo)
    }
}

/// Erros de falar com o cérebro (não do modelo: esses chegam como eventos).
#[derive(Debug, thiserror::Error)]
pub enum ErroDoCerebro {
    #[error("não consegui subir o agente `{comando}`: {causa}")]
    Subir {
        comando: String,
        #[source]
        causa: std::io::Error,
    },
    #[error("o agente respondeu fora do protocolo: {0}")]
    Protocolo(String),
    #[error("o agente recusou `{metodo}` ({codigo}): {mensagem}")]
    Agente {
        metodo: String,
        codigo: i64,
        mensagem: String,
    },
    #[error("o processo do agente caiu: {0}")]
    Caiu(String),
}

/// Um cérebro: recebe a fala do dono e devolve o turno em streaming.
#[async_trait]
pub trait Cerebro: Send + Sync {
    /// Nome para a janela e para os registros (ex.: `opencode`).
    fn nome(&self) -> &str;

    /// Manda a fala do dono, como veio. Se um turno ainda corre, ele é interrompido antes (o dono
    /// falou por cima). Se o agente caiu, sobe outro antes de mandar.
    async fn falar(&self, texto: &str) -> Result<Turno, ErroDoCerebro>;

    /// Interrompe o turno em andamento e espera ele acabar. Sem turno, não faz nada.
    async fn interromper(&self) -> Result<(), ErroDoCerebro>;

    /// Fecha o agente (fim da entrada padrão; se não sair, mata o grupo dele).
    async fn encerrar(&self);
}

/// As últimas linhas de um texto que chega aos poucos (o stderr do agente).
///
/// Origem: adaptado do Orchestrator, `crates/cli-adapter/src/harness.rs` (o `tail` do stderr no
/// `run`), commit `1e6b6b6`; relicenciado como Apache-2.0 pelo autor (ver `NOTICE`).
#[derive(Debug, Default)]
struct Rabo {
    linhas: VecDeque<String>,
}

impl Rabo {
    const MAX: usize = 20;

    fn empurrar(&mut self, linha: String) {
        if self.linhas.len() == Self::MAX {
            self.linhas.pop_front();
        }
        self.linhas.push_back(linha);
    }

    fn texto(&self) -> String {
        self.linhas.iter().cloned().collect::<Vec<_>>().join("\n")
    }
}
