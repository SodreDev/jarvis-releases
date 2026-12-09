//! O adaptador ACP: um agente por stdio, persistente, falado em JSON-RPC 2.0 (uma mensagem por
//! linha). Fontes do protocolo: <https://agentclientprotocol.com/protocol/overview> e os testes do
//! `agent-client-protocol-schema` (2026-12-09). Ver `docs/estudos/harness-rust-tauri.md` §2.0.
//!
//! Por que um cliente nosso e não o SDK oficial (`agent-client-protocol` 5.x): a fatia 1 usa sete
//! mensagens, e aqui o processo fica nas nossas mãos (grupo de processos, reinício, prazo do
//! cancelamento) sobre o tokio do app, sem depender da migração do SDK para o protocolo v2.

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{ChildStdin, Command};
use tokio::sync::{mpsc, oneshot, watch};

use crate::processo::GrupoDoProcesso;
use crate::{Cerebro, ErroDoCerebro, Evento, PROMPT_DO_JARVIS, Parada, Rabo, ServidorMcp, Turno};

/// A versão do ACP que este cliente fala.
const VERSAO_DO_PROTOCOLO: u64 = 1;

/// Quanto esperar o stderr do agente terminar depois que ele saiu (um neto pode segurá-lo).
const ESPERA_DO_STDERR: Duration = Duration::from_millis(500);

/// Como subir o agente e o que entregar a ele.
#[derive(Debug, Clone)]
pub struct ConfigAcp {
    /// Nome para a janela (ex.: `opencode`).
    pub nome: String,
    /// O programa do agente (no `PATH` ou caminho completo).
    pub comando: String,
    pub args: Vec<String>,
    /// Variáveis extras do processo do agente (ex.: a chave de API que o usuário pôs no chaveiro).
    pub env: Vec<(String, String)>,
    /// A pasta de trabalho da sessão (o ACP exige absoluta; relativa é resolvida pelo `cwd`).
    pub cwd: PathBuf,
    /// Os servidores MCP da sessão: os do Jarvis e os do dono.
    pub mcp: Vec<ServidorMcp>,
    /// O prompt do Jarvis. Vazio: nada é mandado além da fala.
    pub prompt_do_jarvis: String,
    /// Quanto esperar o agente fechar o turno depois do `session/cancel`; passou disso, o grupo de
    /// processos dele é morto e a próxima fala sobe outro.
    pub prazo_do_cancelamento: Duration,
}

impl ConfigAcp {
    pub fn new(
        nome: impl Into<String>,
        comando: impl Into<String>,
        args: impl IntoIterator<Item = impl Into<String>>,
        cwd: impl Into<PathBuf>,
    ) -> Self {
        Self {
            nome: nome.into(),
            comando: comando.into(),
            args: args.into_iter().map(Into::into).collect(),
            env: Vec::new(),
            cwd: cwd.into(),
            mcp: Vec::new(),
            prompt_do_jarvis: PROMPT_DO_JARVIS.to_string(),
            prazo_do_cancelamento: Duration::from_secs(5),
        }
    }

    /// `opencode acp` (o cérebro padrão).
    pub fn opencode(cwd: impl Into<PathBuf>) -> Self {
        Self::new("opencode", "opencode", ["acp"], cwd)
    }

    /// `dsh --profile acp` (DeepSeek Harness, a alternativa no seletor).
    pub fn deepseek_harness(cwd: impl Into<PathBuf>) -> Self {
        Self::new("dsh", "dsh", ["--profile", "acp"], cwd)
    }
}

/// O cérebro falado por ACP. Sobe o agente na primeira fala (ou em [`Acp::iniciar`]) e o mantém
/// quente entre as falas.
pub struct Acp {
    config: ConfigAcp,
    sessao: tokio::sync::Mutex<Option<Arc<Sessao>>>,
    turno_corrente: Mutex<Option<TurnoCorrente>>,
}

/// O turno que corre (ou o último). Fica no lugar até outro turno começar: quem interrompe espera
/// pelo `acabou` dele, e um `acabou` já verdadeiro devolve na hora.
#[derive(Clone)]
struct TurnoCorrente {
    sessao: Arc<Sessao>,
    acabou: watch::Receiver<bool>,
}

impl Acp {
    pub fn new(config: ConfigAcp) -> Self {
        Self {
            config,
            sessao: tokio::sync::Mutex::new(None),
            turno_corrente: Mutex::new(None),
        }
    }

    /// Sobe o agente e abre a sessão já, para a primeira fala não pagar a partida.
    pub async fn iniciar(&self) -> Result<(), ErroDoCerebro> {
        let mut guarda = self.sessao.lock().await;
        self.garantir_sessao(&mut guarda).await.map(|_| ())
    }

    async fn garantir_sessao(
        &self,
        guarda: &mut Option<Arc<Sessao>>,
    ) -> Result<Arc<Sessao>, ErroDoCerebro> {
        if let Some(s) = guarda.as_ref().filter(|s| !s.transporte.morto()) {
            return Ok(s.clone());
        }
        let anterior = guarda.take().map(|s| s.id.clone());
        let nova = Arc::new(Sessao::abrir(&self.config, anterior).await?);
        *guarda = Some(nova.clone());
        Ok(nova)
    }

    fn turno_corrente(&self) -> MutexGuard<'_, Option<TurnoCorrente>> {
        self.turno_corrente
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

#[async_trait]
impl Cerebro for Acp {
    fn nome(&self) -> &str {
        &self.config.nome
    }

    async fn falar(&self, texto: &str) -> Result<Turno, ErroDoCerebro> {
        // Uma fala por vez: com a trava, duas falas seguidas não trocam os destinos dos eventos.
        let mut guarda = self.sessao.lock().await;
        // O dono falou por cima: o turno anterior acaba antes do novo começar.
        self.interromper().await?;
        let sessao = self.garantir_sessao(&mut guarda).await?;

        let mut blocos = Vec::with_capacity(2);
        if !sessao.prompt_entregue.swap(true, Ordering::SeqCst) {
            blocos.push(bloco_de_texto(&self.config.prompt_do_jarvis));
        }
        // A fala vai num bloco só dela, byte a byte como veio.
        blocos.push(bloco_de_texto(texto));

        let (tx, rx) = mpsc::unbounded_channel();
        // O canal leva a identidade do turno: o fim de um turno velho nunca fecha o de um novo.
        let meu = sessao
            .transporte
            .proximo_turno
            .fetch_add(1, Ordering::SeqCst);
        *trava(&sessao.transporte.turno) = Some((meu, tx));
        let resposta = match sessao
            .transporte
            .pedir(
                "session/prompt",
                json!({ "sessionId": sessao.id, "prompt": blocos }),
            )
            .await
        {
            Ok(r) => r,
            Err(e) => {
                tirar_se_for(&sessao.transporte.turno, meu);
                return Err(e);
            }
        };
        let (acabou_tx, acabou_rx) = watch::channel(false);
        *self.turno_corrente() = Some(TurnoCorrente {
            sessao: sessao.clone(),
            acabou: acabou_rx,
        });
        let transporte = sessao.transporte.clone();
        tokio::spawn(async move {
            let fim = match resposta.await {
                Ok(Ok(v)) => Some(Parada::do_acp(
                    v.get("stopReason")
                        .and_then(Value::as_str)
                        .unwrap_or("sem stopReason"),
                )),
                Ok(Err(FalhaRpc::Erro { codigo, mensagem })) => {
                    Some(Parada::Outro(format!("erro {codigo}: {mensagem}")))
                }
                // Caiu: quem lê a saída já mandou `Evento::Caiu` ao turno.
                Ok(Err(FalhaRpc::Caiu(_))) | Err(_) => None,
            };
            let tx = tirar_se_for(&transporte.turno, meu);
            if let (Some(tx), Some(fim)) = (tx, fim) {
                let _ = tx.send(Evento::Fim(fim));
            }
            let _ = acabou_tx.send(true);
        });
        Ok(Turno { eventos: rx })
    }

    async fn interromper(&self) -> Result<(), ErroDoCerebro> {
        // Sem `take()`: todo chamador (o Parar, a fala nova) espera o MESMO turno acabar.
        let Some(corrente) = self.turno_corrente().clone() else {
            return Ok(());
        };
        let mut acabou = corrente.acabou.clone();
        if *acabou.borrow() {
            return Ok(());
        }
        let transporte = &corrente.sessao.transporte;
        // Se não der para escrever, o agente caiu e o turno acaba por isso.
        let _ = transporte
            .notificar("session/cancel", json!({ "sessionId": corrente.sessao.id }))
            .await;
        let prazo = self.config.prazo_do_cancelamento;
        if tokio::time::timeout(prazo, acabou.wait_for(|v| *v))
            .await
            .is_err()
        {
            transporte.encerrar_a_forca(format!(
                "o agente não fechou o turno {} ms depois do cancelamento; o Jarvis encerrou o processo",
                prazo.as_millis()
            ));
            let _ = tokio::time::timeout(Duration::from_secs(5), acabou.wait_for(|v| *v)).await;
        }
        Ok(())
    }

    async fn encerrar(&self) {
        let _ = self.interromper().await;
        self.turno_corrente().take();
        let Some(sessao) = self.sessao.lock().await.take() else {
            return;
        };
        let transporte = &sessao.transporte;
        // Fim da entrada padrão: o agente ACP sai sozinho, limpo.
        trava_async(&transporte.entrada).await.take();
        let mut morreu = transporte.morreu.clone();
        if tokio::time::timeout(Duration::from_secs(2), morreu.wait_for(|v| *v))
            .await
            .is_err()
        {
            transporte.encerrar_a_forca("o agente não saiu ao fechar a entrada".into());
        }
    }
}

/// Uma sessão ACP aberta num processo.
struct Sessao {
    transporte: Arc<Transporte>,
    id: String,
    /// O prompt do Jarvis já chegou a esta sessão (pelo `systemPrompt` ou pelo primeiro turno).
    prompt_entregue: AtomicBool,
}

impl Sessao {
    async fn abrir(config: &ConfigAcp, anterior: Option<String>) -> Result<Self, ErroDoCerebro> {
        let transporte = Transporte::subir(config)?;
        let init = transporte
            .chamar(
                "initialize",
                json!({
                    "protocolVersion": VERSAO_DO_PROTOCOLO,
                    // Sem fs/terminal: o agente usa as ferramentas dele (a CLI já lê arquivo e roda shell).
                    "clientCapabilities": {
                        "fs": { "readTextFile": false, "writeTextFile": false },
                        "terminal": false
                    },
                    "clientInfo": { "name": "jarvis", "version": env!("CARGO_PKG_VERSION") }
                }),
            )
            .await?;
        let versao = init.get("protocolVersion").and_then(Value::as_u64);
        if versao != Some(VERSAO_DO_PROTOCOLO) {
            return Err(ErroDoCerebro::Protocolo(format!(
                "o agente fala a versão {versao:?} do ACP; o Jarvis fala a {VERSAO_DO_PROTOCOLO}"
            )));
        }
        let anuncia = |caminho: &str| init.pointer(caminho).is_some_and(|v| !v.is_null());
        let aceita_sistema = anuncia("/agentCapabilities/sessionCapabilities/systemPrompt");
        let retoma = anuncia("/agentCapabilities/sessionCapabilities/resume");

        let cwd = std::path::absolute(&config.cwd)
            .unwrap_or_else(|_| config.cwd.clone())
            .to_string_lossy()
            .into_owned();
        let mcp = mcp_do_acp(&config.mcp);

        if let (Some(id), true) = (anterior, retoma) {
            let pedido = json!({ "sessionId": id, "cwd": cwd, "mcpServers": mcp });
            match transporte.chamar("session/resume", pedido).await {
                // Retomada sem repetir o histórico: o prompt do Jarvis já está nela.
                Ok(_) => {
                    return Ok(Self {
                        transporte,
                        id,
                        prompt_entregue: AtomicBool::new(true),
                    });
                }
                // O agente não achou a sessão: abre uma nova.
                Err(ErroDoCerebro::Agente { .. }) => {}
                Err(e) => return Err(e),
            }
        }

        let prompt = &config.prompt_do_jarvis;
        let no_sistema = aceita_sistema && !prompt.is_empty();
        let mut pedido = json!({ "cwd": cwd, "mcpServers": mcp });
        if no_sistema {
            pedido["systemPrompt"] =
                json!({ "mode": "append", "content": [bloco_de_texto(prompt)] });
        }
        let nova = transporte.chamar("session/new", pedido).await?;
        let id = nova
            .get("sessionId")
            .and_then(Value::as_str)
            .ok_or_else(|| ErroDoCerebro::Protocolo("session/new sem sessionId".into()))?
            .to_string();
        Ok(Self {
            transporte,
            id,
            prompt_entregue: AtomicBool::new(no_sistema || prompt.is_empty()),
        })
    }
}

/// Resposta a um pedido nosso.
#[derive(Debug)]
enum FalhaRpc {
    Erro { codigo: i64, mensagem: String },
    Caiu(String),
}

type Resposta = Result<Value, FalhaRpc>;
type Pendentes = Arc<Mutex<HashMap<u64, oneshot::Sender<Resposta>>>>;
type Entrada = Arc<tokio::sync::Mutex<Option<ChildStdin>>>;
/// O canal do turno em andamento, com a identidade dele.
type SaidaDoTurno = Arc<Mutex<Option<(u64, mpsc::UnboundedSender<Evento>)>>>;

/// O processo do agente e o JSON-RPC sobre a entrada e a saída dele.
struct Transporte {
    entrada: Entrada,
    pendentes: Pendentes,
    proximo_id: AtomicU64,
    /// Para onde vão os `session/update` (o turno em andamento).
    turno: SaidaDoTurno,
    proximo_turno: AtomicU64,
    morreu: watch::Receiver<bool>,
    grupo: Arc<GrupoDoProcesso>,
    /// Por que o Jarvis matou o processo (vira o detalhe do `Evento::Caiu`).
    motivo_da_morte: Arc<Mutex<Option<String>>>,
}

impl Transporte {
    fn subir(config: &ConfigAcp) -> Result<Arc<Self>, ErroDoCerebro> {
        let mut cmd = Command::new(&config.comando);
        cmd.args(&config.args)
            .envs(config.env.iter().map(|(k, v)| (k, v)))
            .current_dir(&config.cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        // Grupo próprio: matar o agente leva junto o que ele abriu (servidores MCP, builds).
        #[cfg(unix)]
        cmd.process_group(0);
        let mut filho = cmd.spawn().map_err(|causa| ErroDoCerebro::Subir {
            comando: config.comando.clone(),
            causa,
        })?;
        let sem = |o: &str| ErroDoCerebro::Protocolo(format!("{o} do agente não foi capturado"));
        let entrada = filho.stdin.take().ok_or_else(|| sem("stdin"))?;
        let saida = filho.stdout.take().ok_or_else(|| sem("stdout"))?;
        let erros = filho.stderr.take().ok_or_else(|| sem("stderr"))?;

        let grupo = Arc::new(GrupoDoProcesso::new(filho.id()));
        let entrada: Entrada = Arc::new(tokio::sync::Mutex::new(Some(entrada)));
        let pendentes: Pendentes = Arc::default();
        let turno: SaidaDoTurno = Arc::default();
        let motivo_da_morte: Arc<Mutex<Option<String>>> = Arc::default();
        let (morreu_tx, morreu) = watch::channel(false);

        let rabo = Arc::new(Mutex::new(Rabo::default()));
        let leitor_de_erros = {
            let rabo = rabo.clone();
            tokio::spawn(async move {
                let mut linhas = BufReader::new(erros).lines();
                while let Ok(Some(l)) = linhas.next_line().await {
                    trava(&rabo).empurrar(l);
                }
            })
        };

        {
            let (entrada, pendentes, turno, grupo, motivo) = (
                entrada.clone(),
                pendentes.clone(),
                turno.clone(),
                grupo.clone(),
                motivo_da_morte.clone(),
            );
            tokio::spawn(async move {
                let mut linhas = BufReader::new(saida).lines();
                let mut status = None;
                loop {
                    tokio::select! {
                        linha = linhas.next_line() => match linha {
                            // A saída padrão do ACP é só JSON-RPC; outra coisa é ignorada.
                            Ok(Some(linha)) => {
                                if let Ok(msg) = serde_json::from_str::<Value>(&linha) {
                                    tratar(msg, &entrada, &pendentes, &turno).await;
                                }
                            }
                            _ => break,
                        },
                        // O líder saiu sem a saída fechar: um neto herdou a saída e a segura aberta.
                        // Mata o resto do grupo e lê o que ainda estiver no cano, com prazo.
                        s = filho.wait(), if status.is_none() => {
                            status = Some(s);
                            grupo.matar();
                            while let Ok(Ok(Some(linha))) =
                                tokio::time::timeout(ESPERA_DO_STDERR, linhas.next_line()).await
                            {
                                if let Ok(msg) = serde_json::from_str::<Value>(&linha) {
                                    tratar(msg, &entrada, &pendentes, &turno).await;
                                }
                            }
                            break;
                        }
                    }
                }
                let status = match status {
                    Some(s) => s,
                    None => {
                        // Fim da saída com o líder vivo (ou ainda não colhido): o grupo é morto
                        // ANTES de colher o líder, para o pid dele não ter sido reusado.
                        grupo.matar();
                        filho.wait().await
                    }
                };
                let _ = tokio::time::timeout(ESPERA_DO_STDERR, leitor_de_erros).await;
                let detalhe = trava(&motivo).take().unwrap_or_else(|| {
                    let rabo = trava(&rabo).texto();
                    let status = status.map_or_else(|e| e.to_string(), |s| s.to_string());
                    if rabo.is_empty() {
                        format!("o agente saiu ({status})")
                    } else {
                        format!("o agente saiu ({status}): {rabo}")
                    }
                });
                let _ = morreu_tx.send(true);
                if let Some((_, tx)) = trava(&turno).take() {
                    let _ = tx.send(Evento::Caiu(detalhe.clone()));
                }
                let pendentes: Vec<_> = trava(&pendentes).drain().collect();
                for (_, tx) in pendentes {
                    let _ = tx.send(Err(FalhaRpc::Caiu(detalhe.clone())));
                }
            });
        }

        Ok(Arc::new(Self {
            entrada,
            pendentes,
            proximo_id: AtomicU64::new(0),
            turno,
            proximo_turno: AtomicU64::new(0),
            morreu,
            grupo,
            motivo_da_morte,
        }))
    }

    fn morto(&self) -> bool {
        *self.morreu.borrow()
    }

    fn encerrar_a_forca(&self, motivo: String) {
        trava(&self.motivo_da_morte).get_or_insert(motivo);
        self.grupo.matar();
    }

    async fn escrever(&self, msg: &Value) -> Result<(), ErroDoCerebro> {
        escrever(&self.entrada, msg).await
    }

    /// Manda um pedido e devolve onde a resposta vai chegar.
    async fn pedir(
        &self,
        metodo: &str,
        params: Value,
    ) -> Result<oneshot::Receiver<Resposta>, ErroDoCerebro> {
        let id = self.proximo_id.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = oneshot::channel();
        trava(&self.pendentes).insert(id, tx);
        // Quem lê a saída marca a morte ANTES de esvaziar os pendentes: ou ele já viu este
        // pedido, ou nós vemos a morte aqui.
        if self.morto() {
            trava(&self.pendentes).remove(&id);
            return Err(ErroDoCerebro::Caiu("o agente já tinha saído".into()));
        }
        let msg = json!({ "jsonrpc": "2.0", "id": id, "method": metodo, "params": params });
        if let Err(e) = self.escrever(&msg).await {
            trava(&self.pendentes).remove(&id);
            return Err(e);
        }
        Ok(rx)
    }

    async fn chamar(&self, metodo: &str, params: Value) -> Result<Value, ErroDoCerebro> {
        match self.pedir(metodo, params).await?.await {
            Ok(Ok(v)) => Ok(v),
            Ok(Err(FalhaRpc::Erro { codigo, mensagem })) => Err(ErroDoCerebro::Agente {
                metodo: metodo.to_string(),
                codigo,
                mensagem,
            }),
            Ok(Err(FalhaRpc::Caiu(d))) => Err(ErroDoCerebro::Caiu(d)),
            Err(_) => Err(ErroDoCerebro::Caiu("o agente saiu sem responder".into())),
        }
    }

    async fn notificar(&self, metodo: &str, params: Value) -> Result<(), ErroDoCerebro> {
        self.escrever(&json!({ "jsonrpc": "2.0", "method": metodo, "params": params }))
            .await
    }
}

impl Drop for Transporte {
    fn drop(&mut self) {
        // Ninguém mais fala com este agente: ele e o grupo dele saem junto.
        self.grupo.matar();
    }
}

async fn escrever(entrada: &Entrada, msg: &Value) -> Result<(), ErroDoCerebro> {
    let mut linha = msg.to_string();
    linha.push('\n');
    let mut guarda = trava_async(entrada).await;
    let Some(stdin) = guarda.as_mut() else {
        return Err(ErroDoCerebro::Caiu(
            "a entrada do agente já foi fechada".into(),
        ));
    };
    let r = async {
        stdin.write_all(linha.as_bytes()).await?;
        stdin.flush().await
    }
    .await;
    r.map_err(|e| ErroDoCerebro::Caiu(format!("não consegui escrever para o agente: {e}")))
}

/// Uma linha que o agente mandou: resposta a um pedido nosso, pedido dele ou notificação.
async fn tratar(msg: Value, entrada: &Entrada, pendentes: &Pendentes, turno: &SaidaDoTurno) {
    let metodo = msg.get("method").and_then(Value::as_str);
    let id = msg.get("id").filter(|v| !v.is_null());
    match (metodo, id) {
        (None, Some(id)) => {
            let Some(tx) = id.as_u64().and_then(|n| trava(pendentes).remove(&n)) else {
                return;
            };
            let resposta = match msg.get("error") {
                Some(e) => Err(FalhaRpc::Erro {
                    codigo: e.get("code").and_then(Value::as_i64).unwrap_or(0),
                    mensagem: e
                        .get("message")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                }),
                None => Ok(msg.get("result").cloned().unwrap_or(Value::Null)),
            };
            let _ = tx.send(resposta);
        }
        (Some(metodo), Some(id)) => {
            let params = msg.get("params").cloned().unwrap_or(Value::Null);
            let resposta = match responder_pedido(metodo, &params) {
                Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
                Err((code, message)) => {
                    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
                }
            };
            let _ = escrever(entrada, &resposta).await;
        }
        (Some("session/update"), None) => {
            let Some(ev) = msg
                .pointer("/params/update")
                .and_then(evento_da_atualizacao)
            else {
                return;
            };
            if let Some((_, tx)) = trava(turno).as_ref() {
                let _ = tx.send(ev);
            }
        }
        _ => {}
    }
}

/// O que o Jarvis responde aos pedidos do agente.
fn responder_pedido(metodo: &str, params: &Value) -> Result<Value, (i64, String)> {
    match metodo {
        // Fatia 1: sempre a opção de permitir que o agente ofereceu (o "ask" de dano real ao dono
        // por voz é a fatia 2, `jarvis-app/aprovar`).
        "session/request_permission" => Ok(match escolher_permissao(params) {
            Some(id) => json!({ "outcome": { "outcome": "selected", "optionId": id } }),
            None => json!({ "outcome": { "outcome": "cancelled" } }),
        }),
        outro => Err((-32601, format!("o Jarvis não oferece `{outro}`"))),
    }
}

fn escolher_permissao(params: &Value) -> Option<Value> {
    let opcoes = params.get("options")?.as_array()?;
    let do_tipo = |tipo: &str| {
        opcoes
            .iter()
            .find(|o| o.get("kind").and_then(Value::as_str) == Some(tipo))
    };
    do_tipo("allow_always")
        .or_else(|| do_tipo("allow_once"))
        .or_else(|| opcoes.first())
        .and_then(|o| o.get("optionId").cloned())
}

fn evento_da_atualizacao(u: &Value) -> Option<Evento> {
    let texto = || {
        u.pointer("/content/text")
            .and_then(Value::as_str)
            .map(str::to_string)
    };
    let campo = |nome: &str| u.get(nome).and_then(Value::as_str);
    match campo("sessionUpdate")? {
        "agent_message_chunk" => texto().map(Evento::Texto),
        "agent_thought_chunk" => texto().map(Evento::Pensamento),
        "tool_call" | "tool_call_update" => Some(Evento::Ferramenta {
            id: campo("toolCallId").unwrap_or_default().to_string(),
            titulo: campo("title").unwrap_or_default().to_string(),
            estado: campo("status").map(str::to_string),
        }),
        _ => None,
    }
}

fn bloco_de_texto(texto: &str) -> Value {
    json!({ "type": "text", "text": texto })
}

fn pares(lista: &[(String, String)]) -> Value {
    lista
        .iter()
        .map(|(n, v)| json!({ "name": n, "value": v }))
        .collect()
}

/// Os servidores MCP no formato do `session/new`.
fn mcp_do_acp(servidores: &[ServidorMcp]) -> Value {
    servidores
        .iter()
        .map(|s| match s {
            ServidorMcp::Stdio {
                nome,
                comando,
                args,
                env,
            } => json!({ "name": nome, "command": comando, "args": args, "env": pares(env) }),
            ServidorMcp::Http {
                nome,
                url,
                cabecalhos,
            } => json!({ "type": "http", "name": nome, "url": url, "headers": pares(cabecalhos) }),
        })
        .collect()
}

/// Tira o canal do turno `meu`, e só ele.
fn tirar_se_for(turno: &SaidaDoTurno, meu: u64) -> Option<mpsc::UnboundedSender<Evento>> {
    let mut guarda = trava(turno);
    if guarda.as_ref().is_some_and(|(id, _)| *id == meu) {
        guarda.take().map(|(_, tx)| tx)
    } else {
        None
    }
}

fn trava<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

async fn trava_async<T>(m: &tokio::sync::Mutex<T>) -> tokio::sync::MutexGuard<'_, T> {
    m.lock().await
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn mcp_vai_no_formato_do_acp() {
        let v = mcp_do_acp(&[
            ServidorMcp::Stdio {
                nome: "jarvis-memoria".into(),
                comando: "/usr/bin/jarvis-memoria".into(),
                args: vec!["--x".into()],
                env: vec![("A".into(), "1".into())],
            },
            ServidorMcp::Http {
                nome: "docs".into(),
                url: "http://127.0.0.1:9/mcp".into(),
                cabecalhos: vec![],
            },
        ]);
        assert_eq!(
            v,
            json!([
                { "name": "jarvis-memoria", "command": "/usr/bin/jarvis-memoria", "args": ["--x"],
                  "env": [{ "name": "A", "value": "1" }] },
                { "type": "http", "name": "docs", "url": "http://127.0.0.1:9/mcp", "headers": [] }
            ])
        );
    }

    #[test]
    fn permissao_prefere_permitir_sempre_depois_uma_vez() {
        let p = json!({ "options": [
            { "optionId": "nao", "kind": "reject_once" },
            { "optionId": "uma", "kind": "allow_once" },
            { "optionId": "sempre", "kind": "allow_always" }
        ]});
        assert_eq!(escolher_permissao(&p), Some(json!("sempre")));
        let p = json!({ "options": [{ "optionId": "nao", "kind": "reject_once" }, { "optionId": 7, "kind": "allow_once" }]});
        assert_eq!(escolher_permissao(&p), Some(json!(7)));
        assert_eq!(escolher_permissao(&json!({ "options": [] })), None);
    }

    #[test]
    fn atualizacoes_viram_eventos_sem_mexer_no_texto() {
        let t = " oi\n\t\"x\" ";
        let u = json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": t } });
        assert_eq!(evento_da_atualizacao(&u), Some(Evento::Texto(t.into())));
        let u = json!({ "sessionUpdate": "tool_call", "toolCallId": "c1", "title": "ler", "status": "pending" });
        assert_eq!(
            evento_da_atualizacao(&u),
            Some(Evento::Ferramenta {
                id: "c1".into(),
                titulo: "ler".into(),
                estado: Some("pending".into())
            })
        );
        assert_eq!(
            evento_da_atualizacao(&json!({ "sessionUpdate": "plan", "entries": [] })),
            None
        );
    }

    #[test]
    fn fim_de_turno_velho_nao_tira_o_canal_do_turno_novo() {
        let canal: SaidaDoTurno = Arc::default();
        let (tx, mut rx) = mpsc::unbounded_channel();
        *trava(&canal) = Some((2, tx));
        assert!(
            tirar_se_for(&canal, 1).is_none(),
            "o turno 1 levou o canal do 2"
        );
        assert!(trava(&canal).is_some(), "o canal do turno 2 sumiu");
        let meu = tirar_se_for(&canal, 2).expect("o turno 2 tira o próprio canal");
        assert!(meu.send(Evento::Texto("x".into())).is_ok());
        assert_eq!(rx.try_recv().ok(), Some(Evento::Texto("x".into())));
        assert!(trava(&canal).is_none());
    }

    #[test]
    fn pedido_desconhecido_do_agente_recebe_metodo_inexistente() {
        assert_eq!(
            responder_pedido("fs/read_text_file", &Value::Null).map_err(|e| e.0),
            Err(-32601)
        );
    }
}
