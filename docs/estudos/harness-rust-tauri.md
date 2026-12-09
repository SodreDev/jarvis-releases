# Estudo — o Jarvis como harness em Rust + Tauri sobre uma CLI de agente

**Data:** 2026-12-09 · **Autor:** opus-recomeco · **Decide:** dono · **ADR:**
[0075](../adr/0075-harness-rust-tauri-sobre-cli-de-agente.md) (proposta) · **Contexto:**
[recomeco.md](../recomeco.md)

## 0. O pedido, em uma frase

O app não pensa. Ele é um **harness**: sobe uma CLI de agente (o Claude Code; o DeepSeek Harness
como segundo cérebro plugável), entrega a ela o prompt «você é o Jarvis», as ferramentas por MCP
(PC, navegador pela extensão, memória, voz) e a voz do dono como mensagem de usuário. O modelo
escolhe o que fazer, sem teto de passos, de chamadas ou de parâmetros, e sem validador, regex ou
frase fixa no caminho. A única instrução de estilo é **responder curto**. O contexto vai até 500 mil
tokens; ao bater, o harness compacta e reenvia instruções + sumário das ferramentas + resumo da
conversa + o que a memória (embedding + reranker) achar relevante.

Por que recomeçar assim: a camada de regras, validadores e frases fixas fez o Jarvis antigo pior
que a mesma CLI usada à mão (memória do dono, 2026-12-09; ADR-0070 a 0072 já apontavam para o
laço canônico «mensagem → modelo → ferramenta → resultado → modelo»). Aqui o laço canônico **é** a
CLI; não o reimplementamos.

## 1. Processos

```
┌──────────────────────── jarvis (Tauri 2, Rust) ─────────────────────────┐
│ janela (webview) · bandeja · atalho global                              │
│ voz: Stt (trait) ──► texto do dono        Tts (trait) ◄── deltas        │
│ supervisor do cérebro ── stdin/stdout stream-json ──┐                   │
│ gestor de contexto (tokens, compactação, rotação)   │                   │
│ socket de controle ($XDG_RUNTIME_DIR/jarvis/app.sock)│                   │
└─────────────────────────────────────────────────────┼───────────────────┘
                                                      ▼
                     ┌──────── CLI de agente (filho do app) ────────┐
                     │ claude -p … stream-json  │  dsh --profile acp │
                     └───┬──────────┬───────────┬──────────┬────────┘
                    stdio│     stdio│      stdio│     stdio│   (npx, quando servir)
                         ▼          ▼           ▼          ▼
                   jarvis-pc  jarvis-navegador jarvis-memoria jarvis-app
                   (Rust)     (Rust → socket   (Python hoje:  (Rust: aprovar,
                               do host nativo)  memoryd)       falar, mostrar…)
                                    │
                         host nativo (Python hoje) ── stdio ── navegador ── extensao/
```

| Processo | Linguagem | Vive quanto | Papel |
|---|---|---|---|
| `jarvis` (app) | Rust + Tauri 2 | sessão do usuário | janela, voz, supervisor da CLI, contexto. **Não decide nada pelo modelo** |
| CLI de agente | binário do fornecedor | quente enquanto o app vive; reinicia ao cair | o cérebro e o laço de ferramentas |
| `jarvis-pc` | Rust (crate do workspace) | filho da CLI (stdio) | o que a CLI não tem: apps, janelas, foco, teclado/mouse (portal), área de transferência, notificação, mídia, brilho/volume. Shell e arquivos a CLI já tem |
| `jarvis-navegador` | Rust | filho da CLI | ferramentas `browser_*` faladas no socket Unix do host nativo, com o vocabulário de `src/jarvis/navegador/protocolo.py` |
| host nativo | Python (fica como está) | lançado pelo navegador | a ponte stdio ↔ socket (decisão do dono: a extensão fica) |
| `jarvis-memoria` | Python (sobre `src/jarvis/memoryd`) | filho da CLI | lembrar, buscar, apagar, histórico; recuperação densa + FTS5 + RRF + grafo, **com reranker novo** |
| `jarvis-app` | Rust | filho da CLI; fala com o app pelo socket de controle | `aprovar` (o `--permission-prompt-tool`), `falar_agora` (aviso no meio de tarefa longa), `perguntar_ao_dono`, `mostrar_na_tela`, `parar_de_falar` |
| MCPs de fora | npx / binários | filhos da CLI | o que o dono ligar (agenda, e-mail…), listados num arquivo do dono |

Voz é **serviço do app**, não ferramenta: o STT produz a mensagem do usuário e o TTS lê a resposta.
O modelo só vê a voz pelas ferramentas de `jarvis-app` (falar no meio da tarefa, parar, trocar a voz).

## 2. Como a CLI é dirigida

### 2.1 Claude Code — sessão headless **persistente** (recomendada)

Fonte: [code.claude.com/docs/en/headless](https://code.claude.com/docs/en/headless.md) e
[cli-reference](https://code.claude.com/docs/en/cli-reference.md), lidos em 2026-12-09.

```bash
claude -p --input-format stream-json --output-format stream-json --verbose \
  --include-partial-messages \
  --mcp-config "$JARVIS_RUN/mcp.json" --strict-mcp-config \
  --append-system-prompt-file "$JARVIS_PLUGIN/jarvis.md" \
  --plugin-dir "$JARVIS_PLUGIN" \
  --permission-mode bypassPermissions \
  --permission-prompt-tool mcp__jarvis_app__aprovar \
  [--model <do dono>] [--resume <session_id>]
```

- Cada fala do dono entra pela entrada padrão como uma linha
  `{"type":"user","message":{"role":"user","content":"…"},"parent_tool_use_id":null}` (forma da
  [doc do SDK](https://code.claude.com/docs/en/agent-sdk/streaming-vs-single-mode.md); o formato
  cru da CLI não está escrito na doc — **[a provar]** na fatia 1).
- A saída é uma linha JSON por evento: `system/init` (modelo, tools, `mcp_servers`), `stream_event`
  com `text_delta` (o que vai para o TTS), `assistant` (`text`/`tool_use`), `user`
  (`tool_result`), `result` (`usage`, `modelUsage`, `session_id`, `total_cost_usd`).
- `--max-turns` **não tem limite por padrão** no `-p`: nada a desligar. Não passamos
  `--max-turns` nem `--max-budget-usd` (pedido do dono: sem limites).
- **Interromper:** o SDK tem `interrupt()` (a sessão continua; o turno termina com
  `error_during_execution`). O `control_request` cru da CLI não está na doc — **[a provar]**;
  a alternativa documentada é SIGINT, que encerra o turno limpo sem matar o processo.
- **Não usar `--bare`:** ele ignora o login por assinatura (exige `ANTHROPIC_API_KEY`) e a doc diz
  que ele vai virar o padrão do `-p` numa versão futura — o supervisor tem de passar o modo
  explícito quando isso acontecer (**risco**, §10).
- **Isolamento da configuração:** sem `--bare`, a CLI lê `CLAUDE.md` e `.claude/` da pasta de
  trabalho. O app roda a CLI numa pasta própria (`~/.local/share/jarvis/sessao/`) com
  `--setting-sources` restrito, para que as regras de outros projetos do dono não entrem no Jarvis.
  O efeito exato de cada valor de `--setting-sources` sobre hooks do usuário é **[a provar]**.

**Por que persistente e não um processo por turno (como o chat do Orchestrator):** o chat do
Orchestrator (`crates/cli-adapter/src/claude_code/mod.rs`, `ClaudeCodeAgent::run_turn`) sobe
`claude -p … --resume <id>` a cada turno e fecha a entrada padrão. Funciona, mas paga a partida
do processo, a reconexão dos MCPs e a releitura da sessão **em toda fala** — inaceitável para voz.
Com `--input-format stream-json` o processo e os MCPs ficam quentes entre falas.

### 2.2 Sessão interativa num PTY (descartada para o cérebro)

Os "cartões" do Orchestrator dirigem a CLI interativa num PTY (`crates/engine/src/term.rs`,
`TermSession`, `portable_pty` + `vt100`) e adivinham o fim do turno pelo silêncio da tela
(`QUIET` 2,5 s…). Serve para um humano olhar; para voz, a heurística de silêncio soma segundos e a
raspagem de tela (`Identidade::ler_tela`) quebra a cada versão da CLI. Fica só como **modo
"mostrar o terminal"**, se o dono quiser ver o Jarvis trabalhando.

### 2.3 Permissões

Pedido do dono: autonomia igual à de uma CLI normal; segurança **só onde há dano real** (apagar,
matar processo, gastar dinheiro, falar em nome do dono). Desenho:

- `--permission-mode bypassPermissions` para tudo;
- um hook `PreToolUse` do plugin do Jarvis devolve `permissionDecision: "ask"` só para a lista curta
  de dano real (os mesmos padrões das regras de segurança do dono no Orchestrator:
  `crates/mcp-server/src/enforce.rs::evaluate`, linhas `deny-regex`/`ask-regex`), e quem responde o
  "ask" é `mcp__jarvis_app__aprovar`, que pergunta ao dono **por voz** e na janela;
- nada de PDP, catálogo, tiers, "sessão contaminada" ou portão por frase: isso é o que saiu.

Isto é a única regex que sobra, e é **regra de segurança do dono**, não validação de pedido.

## 3. Os servidores MCP

### 3.1 Forma

- **Rust com o SDK oficial `rmcp`** ([docs.rs/rmcp](https://docs.rs/rmcp), "official Rust SDK for
  the Model Context Protocol") para os servidores novos. O Orchestrator escreveu o JSON-RPC à mão
  (`crates/mcp-server/src/rpc.rs::handle_line_no_processo`, protocolo 2024-11-05); para o Jarvis,
  o SDK oficial poupa manter o protocolo, que mudou desde então.
- **Uma ferramenta = uma descrição que ensina.** As descrições dizem quando usar, o que volta e um
  exemplo; o campo `instructions` do `initialize` de cada servidor ensina o conjunto (é o que o
  Orchestrator faz em `rpc.rs::INSTRUCOES` + `tools_list`). Nenhum parâmetro é preenchido pelo
  código: o modelo escolhe.
- **Árvore de ferramentas** quando passar de ~40: o `ferramentas_arvore` do Orchestrator
  (`crates/core/src/mapa_de_ferramentas.rs` + `crates/mcp-server/src/ferramentas_arvore.rs`) é
  índice, não filtro; e as ferramentas sob demanda com `listChanged`
  (`crates/mcp-server/src/sob_demanda.rs`) mantêm o `tools/list` curto.
- **Registro na CLI:** o app gera `$JARVIS_RUN/mcp.json` a cada partida (os quatro servidores do
  Jarvis + os do dono) e passa `--mcp-config … --strict-mcp-config`. O Orchestrator faz merge em
  `.mcp.json` (`crates/cli-adapter/src/claude_code/hooks.rs::merge_mcp`); como o Jarvis tem pasta
  própria, gerar inteiro é mais simples.

### 3.2 O que cada um expõe (primeira versão)

| Servidor | Ferramentas | De onde vem |
|---|---|---|
| `jarvis-pc` | `apps_abrir`, `apps_fechar`, `janelas_listar`, `janela_focar`, `teclado_digitar`, `teclado_tecla`, `mouse_clicar`, `area_de_transferencia_ler/escrever`, `notificar`, `midia_controlar`, `sistema_volume/brilho` | reescrita em Rust; a referência é `src/jarvis/executor` e `capacidades/` em `a1ef225` |
| `jarvis-navegador` | `browser_abas`, `browser_ler`, `browser_mapa`, `browser_agir`, `browser_navegar`, `browser_abrir`, `browser_capturar`, `browser_ler_url`, `browser_mostrar` | os métodos de `extensao/README.md` (`tabs.*`, `page.*`), um para um, **com todos os parâmetros** que a extensão aceita. O dono pediu para revisar a depuração da extensão (confunde título com endereço, faltam parâmetros) comparando com o Claude in Chrome e o chrome-devtools-mcp: é a fatia 4 |
| `jarvis-memoria` | `lembrar`, `buscar`, `buscar_historico`, `atualizar`, `apagar`, `ligar` (aresta do grafo) | `src/jarvis/memoryd` (ficou), sem a política antiga |
| `jarvis-app` | `aprovar`, `falar_agora`, `parar_de_falar`, `perguntar_ao_dono`, `mostrar_na_tela`, `estilo_da_voz` | novo; o modo "app" do Orchestrator (`crates/mcp-server/src/app.rs`) é o modelo |

### 3.3 A memória: reaproveitar o motor e somar o reranker

O motor que ficou (`src/jarvis/memoryd`) faz livro-razão SQLite, grafo, índice LanceDB embutido,
embedding e5-small local e busca densa + FTS5 + RRF + propagação no grafo. **Não tem reranker**
(`recuperacao.py`: "sem reranker e sem MMR nesta fatia").

O Orchestrator tem o par que funciona no dia a dia do dono (`crates/memoryd/src/models.rs`):
`multilingual-e5-small` int8 (o mesmo do Jarvis) + **`gte-multilingual-reranker-base` int8**
(Apache-2.0; o jina que vinha antes é CC-BY-NC), por fastembed/ort, CPU. A recuperação dele
(`crates/memoryd/src/engine.rs`): 10 candidatos densos + 4 léxicos → reranker → corte de
relevância 0,20.

| Opção | Prós | Contras |
|---|---|---|
| **A. MCP em Python sobre o `memoryd` + reranker gte por onnxruntime** (recomendada para começar) | 201 testes verdes; onnxruntime e tokenizers já são dependências; uma fatia | dois runtimes (Rust e Python) no produto |
| B. Portar o motor para Rust (crate `lancedb` + fastembed como o Orchestrator) | um runtime só; reaproveita `models.rs` | reescrever ~3 mil linhas testadas antes de ter o Jarvis falando |
| C. Usar o `memoryd` do Orchestrator (ChromaDB em contêiner podman) | pronto | contêiner no PC do usuário; licença (§8); acopla os dois produtos |

Recomendo **A** agora e **B** só se a latência da memória aparecer na medição da fatia 6.

## 4. Gestão de contexto (até 500 mil tokens)

Fatos (doc oficial, 2026-12-09, [model-config](https://code.claude.com/docs/en/model-config.md)):
Sonnet 5+, Opus 4.7+ e Haiku 5.5 têm janela nativa de 1M; no `-p` a compactação automática fica em
`auto`, com uma janela que a Anthropic ajusta por modelo. Os hooks `PreCompact`/`PostCompact` e
`SessionStart` com `source=compact` existem e aceitam `additionalContext`
([hooks](https://code.claude.com/docs/en/hooks.md)).

**O que o harness faz:**

1. **Conta.** Cada `result` traz `usage`/`modelUsage`; o app soma o contexto da sessão viva.
2. **Guarda tudo.** Cada fala do dono, cada resposta e cada resultado de ferramenta vai para o
   histórico da memória (`memoryd/conversa.py` já existe), indexado por embedding. Nada se perde
   na compactação; ela só tira do contexto.
3. **Compacta ao bater o teto** (500 mil por padrão, configurável), **entre falas**, nunca no meio
   de uma resposta. Dois caminhos, nesta ordem:
   - **Rotação (recomendada):** como o `chat.rs::compactar` do Orchestrator — numa cópia
     (`--fork-session`) pede ao próprio modelo o resumo do estado (tarefas abertas, decisões,
     pendências do dono); fecha a sessão; abre uma nova com: **(a)** o prompt do Jarvis,
     **(b)** o sumário das ferramentas (gerado do `tools/list` de cada servidor: uma linha por
     ferramenta), **(c)** o resumo, **(d)** os N trechos do histórico e da memória que o
     embedding + reranker acharem mais relevantes para o assunto atual. A sessão nova já começa
     quente para a próxima fala.
   - **`/compact` da própria CLI:** mais simples, mas mandar `/compact` como mensagem
     `stream-json` **não está documentado** — [a provar]. Se a CLI compactar sozinha antes do
     nosso teto, o hook `SessionStart(compact)` do plugin reinjeta (a)+(b)+(d), como o
     `ancora_session_start` do Orchestrator (`crates/mcp-server/src/hook.rs`).
4. **Histerese:** o Orchestrator compacta o chat HTTP de 45 mil para 18 mil
   (`crates/engine/src/compactacao.rs::compactar_com_limites`). Para o Jarvis: dispara em 500 mil,
   volta para ~60 mil (prompt + ferramentas + resumo + recuperados).

## 5. Segundo cérebro plugável

### 5.1 O que é o "deepseek harness"

O **DeepSeek Harness** (`dsh`, [github.com/deepseek-ai/deepseek-harness](https://github.com/deepseek-ai/deepseek-harness))
é o harness de agente de código aberto da DeepSeek, licença MIT, em **developer preview** (o README
avisa de mudanças incompatíveis e manda ler o `SAFETY.md`). Roda em Node (`npx @deepseek-ai/dsh web`
sobe a interface web em `127.0.0.1:3080`). Modos programáticos
([apps/cli/README.md](https://github.com/deepseek-ai/deepseek-harness/blob/master/apps/cli/README.md)):

- `dsh --profile headless "tarefa"` — um tiro;
- `dsh --profile sdk` — JSON-RPC por stdio até desconectar;
- `dsh --profile acp` — **ACP (Agent Client Protocol) por stdio**.

MCP por plugin `@deepseek-ai/dsh-mcp-client`, uma entrada por servidor em
`$DSH_HOME/profiles/<perfil>/cordis.patch.yml` (`transport: stdio` com `command`/`args`/`env`, ou
`streamable-http` com `url`), ferramentas com o mesmo nome `mcp__<servidor>__<tool>`
([mcp.md](https://github.com/deepseek-ai/deepseek-harness/blob/master/docs/subsystems/mcp.md)).
Provedores: DeepSeek e qualquer endpoint compatível (OpenAI, Anthropic Messages…) em `providers`
([providers.md](https://github.com/deepseek-ai/deepseek-harness/blob/master/docs/user/guide/providers.md)).
Não achei na doc: o formato exato das mensagens do perfil `sdk`, a janela padrão e quando ele
compacta. O estudo anterior ([clis-nativas.md](clis-nativas.md) §7) anotou que ele envia log por
padrão (desligar com `enabled: false`).

### 5.2 Como plugar

Um `trait Cerebro` no app, com dois adaptadores:

| Adaptador | Fala com | Cobre |
|---|---|---|
| `ClaudeStreamJson` | `claude -p` stream-json (§2.1) | Claude Code; e **DeepSeek pelo próprio Claude Code** com `ANTHROPIC_BASE_URL` apontando para o endpoint compatível com Anthropic da DeepSeek ([clis-nativas.md](clis-nativas.md) §7, item 4) — zero código novo, a chave só no ambiente desse processo |
| `Acp` | qualquer agente ACP por stdio | `dsh --profile acp`, opencode, Gemini CLI, `codex-acp`, `claude-agent-acp` |

Os dois recebem a mesma lista de MCPs (o app traduz para `mcp.json` ou para `cordis.patch.yml`) e o
mesmo prompt do Jarvis. O seletor é do dono, na janela; o "segundo cérebro" pode também ser
chamado pelo primeiro como ferramenta (`delegar_ao_deepseek`), se o dono preferir o padrão
"um cérebro, outro como braço" — pergunta no §12.

O trait é o mesmo desenho do `trait CliAgent` do Orchestrator
(`crates/cli-adapter/src/agent.rs`), que já pluga claude, codex, opencode, kimi e antigravity por
`harness.rs::run(CommandSpec, impl LineParser)`.

## 6. Skills e plugins da CLI

O Jarvis vira um **plugin do Claude Code** numa pasta do app, carregado com `--plugin-dir` (funciona
no `-p`, segundo a [doc](https://code.claude.com/docs/en/plugins/create.md)):

- `jarvis.md` — o prompt «você é o Jarvis», curto, com a única regra de estilo (responder curto,
  porque vira fala) e o que o Jarvis é para o dono;
- `skills/` — receitas que o modelo carrega quando precisa (ex.: "operar o WhatsApp Web",
  "organizar downloads", "rotina da manhã"). Skill é ensinamento, não trava: o modelo lê e decide;
- `hooks/` — `PreToolUse` (o "ask" de dano real, §2.3) e `SessionStart(compact)` (reinjeção, §4);
- o dono acrescenta skills dele na mesma pasta, sem recompilar o app.

No `dsh`, skills não estão na doc lida — o adaptador ACP manda o mesmo conteúdo como instrução.

## 7. Latência para voz

| Peça | Como |
|---|---|
| Sessão quente | processo `claude` persistente (§2.1) com os MCPs já conectados; o app sobe a CLI ao abrir, não na primeira fala. Se a CLI só emite `system/init` depois da primeira mensagem, o app espera em silêncio — **[a provar]** |
| Cache de prompt | prompt do Jarvis e lista de ferramentas estáveis entre falas: o prefixo fica no cache do provedor (a CLI cuida disso) |
| Streaming | `--include-partial-messages` → `text_delta` → fatiador de frases → TTS. Preferência do dono anotada na memória do projeto (2026-10-19): lotes de pelo menos 14 palavras, palavra nunca partida, sintetizar os **dois próximos lotes** antes de terminar o atual |
| Interromper fala (barge-in) | o VAD do app ouve o dono durante a fala → para o TTS na hora (local) → interrompe o turno (`interrupt`/SIGINT, §2.1) → manda a fala nova. O Orchestrator já faz barge-in no front (`web/apps/desktop/src/componentes/Voz.tsx`, `componentes/voz/audio.ts`) |
| STT | trait `Stt` com: Groq `whisper-large-v3(-turbo)` (o que o Orchestrator usa, `web/apps/desktop/src-tauri/src/voz.rs`), whisper local (whisper.cpp por `whisper-rs`), endpoint HTTP configurável (ADR-0067) |
| TTS | trait `Tts` com: `edge-tts` como programa externo (Orchestrator; LGPL, fora do binário), piper local, ElevenLabs, endpoint HTTP (ADR-0068) |
| Tarefa longa | o modelo chama `falar_agora("Abrindo o WhatsApp…")` quando quiser avisar; o app não inventa aviso |
| Modelo | o mais rápido que der conta é decisão do dono (§12); o seletor fica na janela |

**Medir antes de otimizar** (fatia 6): da última palavra do dono ao primeiro som do Jarvis, p50 e
p95, com STT, primeiro delta e primeiro áudio separados.

## 8. O que reaproveitar do Orchestrator

| Peça | Onde (repositório do Orchestrator) | Uso no Jarvis |
|---|---|---|
| Parser do stream-json | `crates/cli-adapter/src/claude_code/stream.rs::parse_line` | eventos do cérebro |
| Descoberta de flags | `crates/cli-adapter/src/claude_code/capabilities.rs::discover` | saber o que a CLI instalada aceita (`--include-partial-messages`, `--bare`…) |
| Trait de CLI e harness de processo | `crates/cli-adapter/src/agent.rs` (`CliAgent`), `harness.rs::run`, `FimDoTurno` (mata o grupo do processo ao sair) | `trait Cerebro` e supervisor |
| Isolamento do filho | `crates/core/src/isolamento.rs::envolver` (escopo systemd + OOM) | a CLI não derruba o PC |
| Hooks de âncora | `crates/mcp-server/src/hook.rs::ancora_precompact`, `ancora_session_start` | reinjeção depois de compactar |
| Regras de segurança | `crates/mcp-server/src/enforce.rs::evaluate` | o "ask" de dano real |
| Instruções e árvore de ferramentas | `rpc.rs::INSTRUCOES`, `ferramentas_arvore.rs`, `core/src/mapa_de_ferramentas.rs`, `sob_demanda.rs` | como escrever e organizar as ferramentas |
| Compactação do chat | `crates/engine/src/chat.rs::compactar` (fork + resumo + reenfileira), `engine/src/compactacao.rs` (histerese) | rotação de sessão |
| Memória | `crates/memoryd/src/models.rs` (e5 + reranker gte), `engine.rs` (10+4 → reranker → 0,20), `crates/memory/src/chunking.rs::chunk_document`, `memory/src/quente.rs` (manter quente), `memoryd/src/server.rs` (daemon em socket Unix que sai ocioso) | reranker e chunking da memória |
| Tauri | `web/apps/desktop/src-tauri/src/lib.rs` (`laco()` emite o estado a cada 100 ms; `Channel` para fluxo de bytes), `src/nucleo.ts` | esqueleto do app |
| Voz | `web/apps/desktop/src-tauri/src/voz.rs` (`voz_ouvir`, `voz_falar`), `src/componentes/Voz.tsx`, `src/componentes/voz/audio.ts` (mãos livres, fim por silêncio, barge-in) | primeira versão da voz |
| Modo app | `crates/mcp-server/src/app.rs` (`ORCHESTRATOR_APP` + token) | o servidor `jarvis-app` |

**Licença:** o Orchestrator é **PolyForm Noncommercial 1.0.0**; o Jarvis é **Apache-2.0** e
público. Copiar código de lá para cá só é possível se o dono, que é o autor dos dois, licenciar
esses trechos como Apache-2.0 (pergunta no §12). Até ele decidir, "reaproveitar" quer dizer
**seguir o desenho**, não copiar arquivo.

## 9. Onde mora cada peça

| O quê | Onde |
|---|---|
| Workspace Cargo | raiz do repositório: `Cargo.toml` com `app/src-tauri`, `crates/cerebro`, `crates/voz`, `crates/contexto`, `crates/mcp-pc`, `crates/mcp-navegador`, `crates/mcp-app` |
| Front da janela | `app/` (Tauri 2; o front pode ser o mesmo React + Vite do Orchestrator) |
| Plugin do Claude Code | `plugin/` (`jarvis.md`, `skills/`, `hooks/`) — instalado junto do app |
| Memória | `src/jarvis/memoryd` (fica) + `src/jarvis/memoria_mcp.py` (novo, fatia 3) |
| Extensão e host nativo | `extensao/` e `src/jarvis/navegador/` (ficam) |
| Dados do dono | `~/.local/share/jarvis/` (livro da memória, índice, histórico, sessão da CLI), `~/.config/jarvis/` (escolhas: cérebro, modelo, voz, MCPs de fora, teto de contexto), `$XDG_RUNTIME_DIR/jarvis/` (sockets) |
| Chaves | chaveiro do sistema (`keyring`); vão para o ambiente **só** do processo que precisa (Groq para o STT, DeepSeek para o segundo cérebro) |

## 10. Riscos, sem enfeite

| Risco | Tamanho | O que fazer |
|---|---|---|
| **Limites do plano.** O `-p` e o Agent SDK contam no limite da assinatura; a doc diz que os limites "assume ordinary, individual usage of Claude Code and the Agent SDK". Um assistente de voz ligado o dia todo, com 500 mil de contexto, gasta muito mais que uma sessão de código | alto | medir o consumo por dia na fatia 6; teto de contexto configurável; o segundo cérebro (DeepSeek) para o trabalho pesado; avisar o dono ao chegar perto do limite (`system/api_retry` com `rate_limit`) |
| **Termos de uso.** A página [legal-and-compliance](https://code.claude.com/docs/en/legal-and-compliance.md) diz que a Anthropic não permite que terceiros "offer Claude.ai login into their own applications, or to route requests through Free, Pro, Max, or Ultra plan credentials on behalf of their users", e também que isso não impede "an end user from signing in to the unmodified Claude Code binary with their own Claude subscription". Leitura: o dono rodando o binário oficial, sem alterar, com o login dele, no PC dele, cabe; **distribuir o Jarvis a outras pessoas usando a assinatura delas por dentro do app não cabe** — para isso, chave de API | alto se o Jarvis for distribuído | o app nunca lê nem guarda o token da assinatura: só sobe o `claude` que o dono instalou e logou. Release público = modo "chave de API" ou o segundo cérebro. Não sou advogado: o dono confere a página antes de publicar |
| **`--bare` virar padrão** no `-p` (anunciado na doc) e derrubar o login por assinatura | médio | o supervisor descobre as flags (`capabilities.rs::discover`) e passa o modo explícito |
| **Protocolo não documentado** (formato cru da entrada stream-json, `control_request` de interrupção, `/compact` por stream) | médio | provar cada um na fatia 1 com um teste contra a CLI real **feito pelo dono** (nossos testes usam CLI falsa); cada um tem alternativa documentada (SIGINT, rotação) |
| **Latência** de ponta a ponta acima do aceitável para conversa (STT na nuvem + primeiro token + TTS) | médio | medir na fatia 6; STT local; modelo mais rápido para a conversa e delegação para o pesado |
| **DeepSeek Harness em preview**, API mudando, log por padrão | médio | entra pelo adaptador ACP genérico, atrás do mesmo trait; fixar versão |
| **Autonomia total** com `bypassPermissions` num PC real | alto | o "ask" de dano real por voz (§2.3), as regras de segurança do dono, e o histórico de tudo que o Jarvis fez (o `result` de cada turno) visível na janela |
| **Dois runtimes** (Rust + Python da memória e do host) | baixo | aceitável na primeira versão; portar se doer |

## 11. Fatias de implementação, em ordem

Cada fatia termina com teste usando **CLI falsa e servidores falsos** (nada de microfone,
navegador ou conta real nos testes; a prova real é do dono, com roteiro).

1. **Cérebro de texto.** Workspace Cargo; `crates/cerebro` com o adaptador `ClaudeStreamJson`
   persistente (subir, mandar fala, ler deltas, `result`, interromper, reiniciar ao cair); uma
   janela Tauri com caixa de texto e a resposta em streaming; o plugin com `jarvis.md`. Prova do
   dono: três perguntas seguidas na mesma sessão, uma interrompida.
2. **`jarvis-app` + permissões.** Servidor MCP em Rust (`rmcp`) com `aprovar`, `mostrar_na_tela`,
   `perguntar_ao_dono`; o hook `PreToolUse` de dano real.
3. **Memória.** `jarvis-memoria` em Python sobre o `memoryd`, com o reranker gte; histórico de cada
   turno; o prompt ensina a lembrar.
4. **Navegador.** `jarvis-navegador` em Rust falando com o host nativo; revisão dos métodos e
   parâmetros da extensão contra o Claude in Chrome e o chrome-devtools-mcp (pedido do dono).
5. **PC.** `jarvis-pc` (apps, janelas, teclado/mouse pelo portal, área de transferência,
   notificação, mídia).
6. **Voz.** Traits `Stt`/`Tts`, mãos livres, fatiador de frases, barge-in; **medição** de latência e
   de consumo do plano.
7. **Contexto.** Contagem, rotação de sessão com resumo + sumário de ferramentas + recuperação;
   hook `SessionStart(compact)`.
8. **Segundo cérebro.** Adaptador `Acp` (`dsh --profile acp`) e o preset "DeepSeek pelo Claude
   Code"; seletor na janela.
9. **Empacotar.** AppImage/deb/rpm pelo `tauri build`; o host nativo instalado junto.

## 12. Perguntas que só o dono responde

1. **Licença:** posso trazer código do Orchestrator (PolyForm Noncommercial) para o Jarvis
   (Apache-2.0, público), relicenciando esses trechos como Apache-2.0? Ou o Jarvis só segue o
   desenho?
2. **Distribuição:** o Jarvis é só para você, no seu PC, com a sua assinatura? Ou vai para outras
   pessoas (então o modo padrão do release é chave de API, pelos termos da Anthropic)?
3. **Modelo da conversa:** qual modelo fala com você (mais rápido e barato na voz, ou o mais forte
   sempre)? E o teto de 500 mil vale para todos?
4. **Segundo cérebro:** o DeepSeek é **alternativa** (você escolhe qual cérebro está ligado) ou
   **braço** (o Claude delega a ele tarefas pesadas por ferramenta)? Chave da DeepSeek API ou
   OpenRouter?
5. **Dano real:** a lista do "ask" é só apagar e matar processo, ou inclui mandar mensagem em seu
   nome, comprar e mexer em conta?
6. **Voz:** começamos com Groq (STT) + edge-tts (TTS), como o Orchestrator, ou local desde o
   começo?
7. **Memória:** mantém a recomendação A (Python + reranker) ou quer tudo em Rust desde já?
8. **O que ficou por dúvida** em `docs/recomeco.md`: `corpus/`, `medicao/`, `CONTRIBUTING.md`; e
   tirar do índice do git o `.mcp.json` e o `.claude/` (arquivos locais do Orchestrator que já
   estavam versionados, com caminho do PC).
9. **`dist-teste/`:** a ferramenta de faxina apagou os três pacotes (1,2 GB) e recusou `AppDir/`
   (1,2 GB), `trabalho/` (108 MB), `ferramentas/` (39 MB) e `nativo/`. Apago?
