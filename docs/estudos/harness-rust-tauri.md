# Estudo — o Jarvis como harness em Rust + Tauri sobre uma CLI de agente

**Data:** 2026-12-09 · **Autor:** opus-recomeco · **Decide:** dono · **ADR:**
[0075](../adr/0075-harness-rust-tauri-sobre-cli-de-agente.md) (proposta) · **Contexto:**
[recomeco.md](../recomeco.md)

## 0. O pedido, em uma frase

O app não pensa. Ele é um **harness**: sobe uma CLI de agente falada por **ACP** (Agent Client
Protocol, stdio) — `opencode acp` ou `dsh --profile acp` (DeepSeek Harness), à escolha do dono —,
entrega a ela o prompt «você é o Jarvis», as ferramentas por MCP (PC, navegador pela extensão,
memória, voz) e a voz do dono como mensagem de usuário. O modelo
escolhe o que fazer, sem teto de passos, de chamadas ou de parâmetros, e sem validador, regex ou
frase fixa no caminho. A única instrução de estilo é **responder curto**. O contexto vai até 500 mil
tokens; ao bater, o harness compacta e reenvia instruções + sumário das ferramentas + resumo da
conversa + o que a memória (embedding + reranker) achar relevante.

Por que recomeçar assim: a camada de regras, validadores e frases fixas fez o Jarvis antigo pior
que a mesma CLI usada à mão (memória do dono, 2026-12-09; ADR-0070 a 0072 já apontavam para o
laço canônico «mensagem → modelo → ferramenta → resultado → modelo»). Aqui o laço canônico **é** a
CLI; não o reimplementamos.

**Respostas do dono (2026-12-09, depois da primeira versão deste estudo)** — mudam §1, §2, §5, §8,
§10, §11 e fecham as perguntas 1, 2 e 4 do §12:

1. Pode trazer código do Orchestrator: o dono relicencia como Apache-2.0 o que vier; cada trecho
   registra a origem (arquivo e commit) no cabeçalho e no `NOTICE`.
2. Distribuição: só um **aviso** no README e no app sobre os termos de cada provedor; nada
   bloqueado.
3. DeepSeek é **alternativa** (seletor), não braço.
4. **Nenhum provedor integrado no app** (Claude, ChatGPT…). O cérebro padrão é `opencode acp` ou
   `dsh --profile acp`; os dois podem apontar para o Claude Agent SDK, que o **usuário** configura por
   conta própria (o app só orienta no README e na tela). Provedor com conta de usuário, só o que
   permite esse uso; o resto, chave de API em variável de ambiente ou no chaveiro.

Efeito no desenho: o núcleo é o adaptador **ACP**; o `ClaudeStreamJson` (§2.1) sai do núcleo e vira
guia opcional; nada de teto de passos, de parâmetros ou de chamadas, nem validador, regex ou frase
fixa no caminho do modelo; a única instrução de estilo é responder curto.

## 1. Processos

```
┌──────────────────────── jarvis (Tauri 2, Rust) ─────────────────────────┐
│ janela (webview) · bandeja · atalho global                              │
│ voz: Stt (trait) ──► texto do dono        Tts (trait) ◄── deltas        │
│ supervisor do cérebro ── stdin/stdout ACP (JSON-RPC)┐                   │
│ gestor de contexto (tokens, compactação, rotação)   │                   │
│ socket de controle ($XDG_RUNTIME_DIR/jarvis/app.sock)│                   │
└─────────────────────────────────────────────────────┼───────────────────┘
                                                      ▼
                     ┌──────── CLI de agente (filho do app) ────────┐
                     │ opencode acp  │  dsh --profile acp  │  …   │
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
| `jarvis-app` | Rust | filho da CLI; fala com o app pelo socket de controle | `aprovar` (quem decide o "ask" de dano real), `falar_agora` (aviso no meio de tarefa longa), `perguntar_ao_dono`, `mostrar_na_tela`, `parar_de_falar` |
| MCPs de fora | npx / binários | filhos da CLI | o que o dono ligar (agenda, e-mail…), listados num arquivo do dono |

Voz é **serviço do app**, não ferramenta: o STT produz a mensagem do usuário e o TTS lê a resposta.
O modelo só vê a voz pelas ferramentas de `jarvis-app` (falar no meio da tarefa, parar, trocar a voz).

## 2. Como a CLI é dirigida

### 2.0 ACP — o núcleo (decisão do dono, 2026-12-09)

Fontes, lidas em 2026-12-09: [agentclientprotocol.com](https://agentclientprotocol.com/protocol/overview)
(overview, session-setup, prompt-turn), o repositório do protocolo
([agent-client-protocol](https://github.com/agentclientprotocol/agent-client-protocol), testes de
`agent-client-protocol-schema`), o SDK Rust oficial
([`agent-client-protocol` 5.7.0](https://crates.io/crates/agent-client-protocol), Apache-2.0),
[opencode.ai/docs/acp](https://opencode.ai/docs/acp/) e o pacote npm `@deepseek-ai/dsh`
0.2.2-rc.5 + `@deepseek-ai/dsh-acp-app` (README lido do tarball, sem executar).

JSON-RPC 2.0, uma mensagem por linha, pela entrada e saída padrão do agente (filho do app):

| Quando | Mensagem | Forma |
|---|---|---|
| ao subir | `initialize` (pedido) | `{"protocolVersion":1,"clientCapabilities":{"fs":{"readTextFile":false,"writeTextFile":false},"terminal":false},"clientInfo":{…}}` → `{"protocolVersion":1,"agentCapabilities":{…}}`. Sem `fs`/`terminal` o agente usa as ferramentas dele (a CLI já lê arquivo e roda shell) |
| ao subir / ao cair | `session/new` | `{"cwd":"<absoluto>","mcpServers":[{"name","command","args":[…],"env":[{"name","value"}]}, {"type":"http","name","url","headers":[…]}]}` → `{"sessionId"}`. Os MCPs do Jarvis e os do dono vão **aqui**, sem arquivo de configuração por cérebro |
| a cada fala | `session/prompt` | `{"sessionId","prompt":[{"type":"text","text":"<fala do dono, como veio>"}]}` → `{"stopReason":"end_turn"\|"cancelled"\|"max_tokens"\|"max_turn_requests"\|"refusal"}` quando o turno acaba |
| durante o turno | `session/update` (notificação do agente) | `agent_message_chunk` (texto → TTS), `agent_thought_chunk`, `tool_call`, `tool_call_update`, `plan`… |
| interromper | `session/cancel` (notificação) | o agente **deve** encerrar o `session/prompt` pendente com `stopReason:"cancelled"`; a sessão continua |
| permissão | `session/request_permission` (pedido do agente) | o app responde `{"outcome":{"outcome":"selected","optionId":…}}` ou `{"outcome":{"outcome":"cancelled"}}` |
| ao cair | `session/resume` (se o agente anunciar) | retoma sem repetir o histórico; senão, `session/new` |

**Prompt do Jarvis.** O ACP v1 estável não tem prompt de sistema: o `systemPrompt` do `session/new`
(`{"mode":"append","content":[…]}`) é uma proposta (RFD "client-system-prompt") anunciada em
`agentCapabilities.sessionCapabilities.systemPrompt`. O adaptador usa esse campo quando o agente o
anuncia; quando não, o `jarvis.md` vai como **bloco separado, antes** da fala, só no primeiro
`session/prompt` de cada sessão. A fala do dono é sempre o seu próprio bloco, byte a byte. A
persona do agente continua por baixo (o `dsh` diz "You are a coding agent powered by…"; o opencode
usa os `instructions`/`AGENTS.md` da pasta): o `cwd` do Jarvis é uma pasta própria, onde o app pode
pôr o `AGENTS.md` com o mesmo texto.

**Os dois cérebros padrão:**

| | `opencode acp` (1.18.30 nesta máquina) | `dsh --profile acp` (0.2.2-rc.5, MIT, prévia) |
|---|---|---|
| MCPs do `session/new` | sim, stdio e HTTP; nome igual substitui o configurado | sim, "optional standard stdio/HTTP MCP declarations" |
| cancelar | `session/cancel` → `stopReason:"cancelled"` | métodos v1 padrão (matriz no README do `dsh-acp`) |
| retomar | `session/load` (com o mesmo `cwd`), `resume`, `fork`, `close` | `session/list` + `session/resume` (sem repetir histórico), `close` |
| `systemPrompt` | não anuncia | "adds no private method, capability, `_meta`" — não anuncia |
| modelo | o da configuração do usuário (pode ser o Claude Agent SDK que ele configurou) | `deepseek-v4-flash` por padrão; trocável por patch do perfil |

**Por que um cliente JSON-RPC nosso e não o SDK oficial.** O SDK oficial (`agent-client-protocol`
5.x) é Apache-2.0 e completo, mas a API do lado cliente é um construtor com escopo
(`Client.v1().connect_with(agente, async |cx| …)`), roda sobre `async-process`/`blocking` em vez de
tokio, e está no meio da migração para o protocolo v2. O que a fatia 1 usa são sete mensagens; um
cliente de ~600 linhas sobre tokio (`crates/cerebro/src/acp.rs`, sem os testes) dá controle direto do processo (grupo de processos, reinício,
prazo do cancelamento) e não prende o app à migração. Se o v2 estabilizar, trocar o transporte pelo
SDK é local ao `crates/cerebro/src/acp.rs`.

### 2.1 Claude Code direto por stream-json — **guia opcional, fora do núcleo**

> Desde as respostas do dono (§0), o app **não** integra o Claude Code. Quem quiser o Claude
> configura o opencode ou o `dsh` para o Claude Agent SDK por conta própria. O texto abaixo fica
> como guia e histórico da proposta anterior.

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
matar processo, gastar dinheiro, falar em nome do dono). Desenho no ACP: o agente pede
`session/request_permission` com as opções dele; o app responde. **Fatia 1:** sempre a opção de
permitir que o agente ofereceu (`allow_always`, senão `allow_once`). **Fatia 2:** a lista curta de
dano real vai ao dono por voz e na janela (`jarvis-app/aprovar`). O desenho abaixo era o do Claude
Code direto (§2.1) e vale para quem usar esse guia:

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

## 5. Cérebros: opencode e DeepSeek Harness pelo ACP

### 5.1 O que é o "deepseek harness"

O **DeepSeek Harness** (`dsh`, [github.com/deepseek-ai/deepseek-harness](https://github.com/deepseek-ai/deepseek-harness))
é o harness de agente de código aberto da DeepSeek, licença MIT, em **prévia** (o README avisa de
mudanças incompatíveis e manda ler o `SAFETY.md`). Roda em Node (`npx @deepseek-ai/dsh`). Pelo
README do pacote `@deepseek-ai/dsh` 0.2.2-rc.5 (lido do tarball do npm em 2026-12-09; o
`apps/cli/README.md` do GitHub deu 404 nessa data), os modos são **perfis**:

- `dsh --profile acp` — "Serve automation clients over ACP stdio until disconnect" (o pacote
  `@deepseek-ai/dsh-acp-app`: ACP v1 padrão, MCPs stdio/HTTP no `session/new`, `session/list` +
  `session/resume`, `session/close`; fim da entrada padrão encerra limpo; modelo padrão
  `deepseek-v4-flash`);
- `dsh --profile headless "tarefa"` — um tiro;
- `dsh --profile sdk` — JSON-RPC por stdio até desconectar.

MCP também por plugin `@deepseek-ai/dsh-mcp-client` em `$DSH_HOME/profiles/<perfil>/cordis.patch.yml`
([mcp.md](https://github.com/deepseek-ai/deepseek-harness/blob/master/docs/subsystems/mcp.md)), mas
pelo ACP o app manda a lista no `session/new` e não precisa escrever esse arquivo. Provedores:
DeepSeek e qualquer endpoint compatível em `providers`. O estudo anterior
([clis-nativas.md](clis-nativas.md) §7) anotou que ele envia log por padrão (desligar com
`enabled: false`). **Não verificado:** rodar o `dsh --profile acp` de verdade (exige conta/chave;
os testes usam um agente ACP falso).

### 5.2 Como plugar

Um `trait Cerebro` no app (`crates/cerebro`), com **um** adaptador no núcleo:

| Adaptador | Fala com | Cobre |
|---|---|---|
| `Acp` (núcleo) | qualquer agente ACP por stdio | `opencode acp` (padrão), `dsh --profile acp` (alternativa no seletor); também Gemini CLI, `codex-acp` ou um agente ACP do Claude **que o usuário instalar** |
| `ClaudeStreamJson` (guia, fora do núcleo) | `claude -p` stream-json (§2.1) | só se o usuário quiser o Claude Code direto; não é implementado na fatia 1 |

O cérebro recebe a lista de MCPs e o prompt do Jarvis (§2.0) e devolve, por turno, um fluxo de
eventos: texto (delta), raciocínio, chamada de ferramenta, fim (com o `stopReason`), queda do
processo. Interromper manda `session/cancel`; se o agente não fechar o turno num prazo, o app mata o
grupo de processos dele e sobe outro na próxima fala. O seletor é do dono, na janela; **não há
"braço"** (decisão do dono: alternativa, não braço).

O trait segue o `trait CliAgent` do Orchestrator (`crates/cli-adapter/src/agent.rs`); do
`harness.rs` vieram, com origem registrada no `NOTICE`, o encerramento do grupo de processos
(`FimDoTurno`) e o resto do stderr para explicar uma queda. O resto do `harness.rs` (um processo por
turno, `LineParser`) não serve: o ACP é um processo persistente com pedidos e respostas casados por
`id`.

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
público. O dono, autor dos dois, decidiu (2026-12-09) que o código trazido de lá vem relicenciado
como Apache-2.0; cada trecho diz no cabeçalho de onde veio (arquivo e commit) e entra no `NOTICE`.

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
| **Cérebro em prévia ou mudando.** `dsh` 0.2.x é prévia; o ACP tem `systemPrompt`, uso de tokens e fork ainda instáveis; o opencode muda rápido | médio | um adaptador só (ACP) atrás do trait; fixar a versão do `dsh` no guia; agente ACP falso nos testes cobre o protocolo, a prova real é do dono |
| **Persona do agente por baixo do Jarvis.** Sem `systemPrompt` estável, o `jarvis.md` vai como primeiro bloco do primeiro prompt e o agente mantém a persona dele ("coding agent") | médio | `AGENTS.md` com o mesmo texto no `cwd` próprio do Jarvis (o opencode lê); usar `systemPrompt` assim que o agente anunciar; reenviar o `jarvis.md` a cada sessão nova (rotação, reinício) |
| **Limites do plano** (vale para quem apontar o cérebro para uma assinatura, ex.: o Claude Agent SDK). O `-p` e o Agent SDK contam no limite da assinatura; a doc diz que os limites "assume ordinary, individual usage of Claude Code and the Agent SDK". Um assistente de voz ligado o dia todo, com 500 mil de contexto, gasta muito mais que uma sessão de código | alto | medir o consumo por dia na fatia 6; teto de contexto configurável; o segundo cérebro (DeepSeek) para o trabalho pesado; avisar o dono ao chegar perto do limite (`system/api_retry` com `rate_limit`) |
| **Termos de uso** (decisão do dono: só **aviso** no README e no app, nada bloqueado; o app não integra provedor nenhum). A página [legal-and-compliance](https://code.claude.com/docs/en/legal-and-compliance.md) diz que a Anthropic não permite que terceiros "offer Claude.ai login into their own applications, or to route requests through Free, Pro, Max, or Ultra plan credentials on behalf of their users", e também que isso não impede "an end user from signing in to the unmodified Claude Code binary with their own Claude subscription". Leitura: o dono rodando o binário oficial, sem alterar, com o login dele, no PC dele, cabe; **distribuir o Jarvis a outras pessoas usando a assinatura delas por dentro do app não cabe** — para isso, chave de API | alto se o Jarvis for distribuído | o app nunca lê nem guarda token de assinatura: só sobe a CLI que o usuário instalou e configurou. O README e a tela avisam dos termos de cada provedor. Não sou advogado: o dono confere a página antes de publicar |
| **`--bare` virar padrão** no `-p` e **protocolo não documentado** do stream-json | baixo agora | só afetam o guia opcional do Claude Code direto (§2.1), não o núcleo |
| **Compactação e tokens fora do ACP v1** (`/compact` e o uso de tokens não são padrão; `unstable_end_turn_token_usage` no SDK) | médio | rotação de sessão (§4) como caminho principal; contar pelo que o agente informar, quando informar |
| **Latência** de ponta a ponta acima do aceitável para conversa (STT na nuvem + primeiro token + TTS) | médio | medir na fatia 6; STT local; modelo mais rápido para a conversa e delegação para o pesado |
| **DeepSeek Harness em prévia**, log por padrão | médio | entra pelo mesmo adaptador ACP; fixar versão; o guia manda desligar o log |
| **Autonomia total** com `bypassPermissions` num PC real | alto | o "ask" de dano real por voz (§2.3), as regras de segurança do dono, e o histórico de tudo que o Jarvis fez (o `result` de cada turno) visível na janela |
| **Dois runtimes** (Rust + Python da memória e do host) | baixo | aceitável na primeira versão; portar se doer |

## 11. Fatias de implementação, em ordem

Cada fatia termina com teste usando **CLI falsa e servidores falsos** (nada de microfone,
navegador ou conta real nos testes; a prova real é do dono, com roteiro).

1. **Cérebro de texto.** Workspace Cargo; `crates/cerebro` com o `trait Cerebro` e o adaptador
   `Acp` persistente (subir, `initialize`, `session/new` com os MCPs e o `jarvis.md`, mandar fala,
   ler deltas, interromper por `session/cancel`, reiniciar ao cair); um agente ACP falso para os
   testes; uma janela Tauri com caixa de texto e a resposta em streaming. Prova do dono: três
   perguntas seguidas na mesma sessão com `opencode acp` e com `dsh --profile acp`, uma interrompida.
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
8. **Seletor de cérebro.** Os presets `opencode acp` e `dsh --profile acp` na janela; o guia para o
   usuário apontar um deles para o Claude Agent SDK (ou outro provedor que permita) por conta
   própria.
9. **Empacotar.** AppImage/deb/rpm pelo `tauri build`; o host nativo instalado junto.

## 12. Perguntas que só o dono responde

Respondidas em 2026-12-09 (ver §0): **1** (licença: pode trazer, com origem no `NOTICE`),
**2** (distribuição: só aviso), **4** (DeepSeek é alternativa; cérebro padrão por ACP; nenhum
provedor integrado; chave só no ambiente ou no chaveiro).

Abertas:

3. **Modelo da conversa:** qual modelo fala com você (mais rápido e barato na voz, ou o mais forte
   sempre)? Agora é escolha dentro do opencode/`dsh`; o teto de 500 mil vale para todos?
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
10. **Cérebro padrão de fábrica:** opencode (instalado aqui, 1.18.30) ou `dsh` (prévia)? O desenho
    assume opencode como padrão e `dsh` no seletor.
