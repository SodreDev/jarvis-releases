# ADR-0075 — O Jarvis é um harness em Rust + Tauri sobre uma CLI de agente

**Data:** 2026-12-09 · **Estado:** proposta · **Decide:** dono
**Pedido:** dono, 2026-12-09 — desistiu da base Python/Qt; apagar o app e os comandos, manter a
extensão e a memória; recomeçar como harness que dirige uma CLI de agente (Claude Code; DeepSeek
Harness plugável), com ferramentas por MCP, sem limites de tool calling, de parâmetros ou de
passos, sem validadores, regex nem frases fixas, e com a única instrução de estilo de responder
curto. Estudo: [docs/estudos/harness-rust-tauri.md](../estudos/harness-rust-tauri.md).
**Emenda (2026-12-09, mesmo dia):** respostas do dono às perguntas do estudo (§12) — o núcleo
passa a ser ACP, com `opencode acp` e `dsh --profile acp` como cérebros padrão; ver abaixo.
**Supera:** o desenho de processos da SPEC v0 e das ADR-0007, 0010, 0019, 0046, 0047, 0059, 0062,
0066, 0072 naquilo em que o código decidia, validava ou limitava pelo modelo. As ADRs ficam em
`docs/adr/` como histórico (último commit da base: `a1ef225`).

## Contexto

O Jarvis antigo reimplementava o laço do agente (roteamento, catálogo, PDP, teto de passos,
portões por frase) e, com o mesmo modelo, saía pior que a CLI usada à mão: nem guardava memória
direito. As ADR-0070 a 0072 já moviam a decisão para o modelo; o recomeço leva isso ao fim: o laço
**é** a CLI.

## Respostas do dono (2026-12-09) que mudaram o desenho

1. **Código do Orchestrator pode vir.** O Orchestrator (PolyForm Noncommercial) é do dono, que
   relicencia como Apache-2.0 os trechos trazidos. Cada trecho registra a origem (arquivo e commit)
   no cabeçalho do arquivo e no `NOTICE`.
2. **Distribuição:** só um **aviso** no README e no app (os termos de cada provedor valem para quem
   usa); nada é bloqueado no código.
3. **DeepSeek é alternativa** (seletor do cérebro), não braço chamado pelo outro.
4. **Nenhum provedor integrado no app** (nem Claude, nem ChatGPT, nem outro). O cérebro **padrão** é
   uma CLI de agente falada por **ACP** (Agent Client Protocol, stdio): `opencode acp` ou
   `dsh --profile acp` (DeepSeek Harness). Os dois podem apontar para o Claude Agent SDK, mas quem
   configura isso é o **usuário**, por conta própria; o app só orienta (README e tela). Provedor
   externo com conta de usuário, só o que permite esse uso; o resto, por chave de API, que mora só
   em variável de ambiente ou no chaveiro.

Efeito: o adaptador `ClaudeStreamJson` **sai do núcleo** (vira guia opcional); o núcleo é o
adaptador `Acp`.

## Opções consideradas

1. **Harness sobre uma CLI de agente falada por ACP**, processo persistente, ferramentas por MCP
   (repassadas no `session/new`), voz e contexto no app.
2. **Harness sobre o Claude Code em stream-json** (`claude -p --input-format stream-json
   --output-format stream-json`): era a proposta anterior; prende o núcleo a um fornecedor e à
   assinatura dele.
3. **Harness sobre a CLI interativa num PTY** (como os cartões do Orchestrator): fim de turno
   adivinhado pelo silêncio da tela, estado raspado da tela.
4. **Laço próprio sobre a API** (Messages API com tool use), como a base antiga.
5. **Um processo por fala** com retomada de sessão (como o chat do Orchestrator).

Critérios: latência de voz, autonomia igual à da CLI, quanto código nosso fica entre o dono e o
modelo, nenhum provedor preso ao app, troca de cérebro.

## Decisão (proposta)

**Opção 1.** O app Tauri/Rust mantém uma sessão ACP persistente com o cérebro escolhido
(`opencode acp` por padrão; `dsh --profile acp` no seletor; qualquer agente ACP por stdio serve):
`initialize` → `session/new` com o `cwd` do Jarvis, a lista de servidores MCP (`jarvis-pc`,
`jarvis-navegador`, `jarvis-memoria`, `jarvis-app` e os do dono) e o prompt do Jarvis
(`jarvis.md`: «você é o Jarvis», responder curto) → cada fala vira um `session/prompt` com o texto
do dono **inalterado** → os `session/update` (`agent_message_chunk`) são o texto que vai para o TTS
→ `session/cancel` interrompe o turno → se o processo cai, o app sobe outro e abre (ou retoma, se o
agente anunciar `session/resume`) a sessão. Voz (STT/TTS plugáveis) e gestão do contexto (teto de
500 mil, rotação com resumo + sumário das ferramentas + recuperação por embedding e reranker) ficam
em volta. Permissões: o `session/request_permission` é respondido pelo app; na fatia 1, sempre com
a opção de permitir que o agente ofereceu; na fatia 2, o "ask" de dano real passa ao dono por voz.

Sem teto de passos, de parâmetros ou de chamadas, sem validador, regex ou frase fixa no caminho do
modelo. A única instrução de estilo é responder curto.

O Claude Code entra **pelo usuário**: ele aponta o opencode ou o `dsh` para o Claude Agent SDK, ou
usa um agente ACP do Claude que ele mesmo instalou; o README ensina. O adaptador `ClaudeStreamJson`
do estudo (§2.1) fica como guia, fora do núcleo.

## Consequências

- **Positivas:** nenhum código nosso entre o pedido e a decisão do modelo; um protocolo aberto
  (ACP, com SDK oficial Apache-2.0) no lugar do formato de um fornecedor; o processo quente corta a
  partida a cada fala; a troca de cérebro é um comando no seletor; os MCPs vão no `session/new`, sem
  arquivo de configuração por cérebro; o motor de memória e a extensão, já testados, são
  reaproveitados.
- **Negativas:** o ACP v1 não tem prompt de sistema estável (o `systemPrompt` do `session/new` é
  proposta, RFD): o `jarvis.md` vai como primeiro bloco do primeiro `session/prompt` de cada sessão
  quando o agente não anunciar `sessionCapabilities.systemPrompt`, e a persona do próprio agente
  continua por baixo; `/compact` e contagem de tokens não são padrão no ACP v1 (a rotação de sessão
  do §4 do estudo vira o caminho principal); o DeepSeek Harness está em prévia (versão a fixar);
  dois runtimes (Rust + Python da memória e do host nativo) no começo.
- **Neutras:** a opção 2 vira guia para quem quiser o Claude Code direto; a opção 3 fica como modo
  "ver o terminal"; a opção 4 só volta se as CLIs deixarem de servir.

## Quando revisar

- Quando o ACP estabilizar o `systemPrompt`, o uso de tokens no fim do turno ou o fork de sessão
  (hoje `unstable_*` no SDK oficial).
- Depois da medição da fatia 6 (latência e consumo): se o p95 da primeira fala ou o consumo diário
  não couberem, revisar cérebro, modelo e STT local.
- Se o Jarvis for distribuído: o aviso dos termos de cada provedor no README e no app.
