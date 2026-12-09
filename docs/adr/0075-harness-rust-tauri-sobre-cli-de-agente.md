# ADR-0075 — O Jarvis é um harness em Rust + Tauri sobre uma CLI de agente

**Data:** 2026-12-09 · **Estado:** proposta · **Decide:** dono
**Pedido:** dono, 2026-12-09 — desistiu da base Python/Qt; apagar o app e os comandos, manter a
extensão e a memória; recomeçar como harness que dirige uma CLI de agente (Claude Code; DeepSeek
Harness plugável), com ferramentas por MCP, sem limites de tool calling, de parâmetros ou de
passos, sem validadores, regex nem frases fixas, e com a única instrução de estilo de responder
curto. Estudo: [docs/estudos/harness-rust-tauri.md](../estudos/harness-rust-tauri.md).
**Supera:** o desenho de processos da SPEC v0 e das ADR-0007, 0010, 0019, 0046, 0047, 0059, 0062,
0066, 0072 naquilo em que o código decidia, validava ou limitava pelo modelo. As ADRs ficam em
`docs/adr/` como histórico (último commit da base: `a1ef225`).

## Contexto

O Jarvis antigo reimplementava o laço do agente (roteamento, catálogo, PDP, teto de passos,
portões por frase) e, com o mesmo modelo, saía pior que a CLI usada à mão: nem guardava memória
direito. As ADR-0070 a 0072 já moviam a decisão para o modelo; o recomeço leva isso ao fim: o laço
**é** a CLI.

## Opções consideradas

1. **Harness sobre a CLI em modo headless persistente** (`claude -p --input-format stream-json
   --output-format stream-json`), ferramentas por MCP, voz e contexto no app. 
2. **Harness sobre a CLI interativa num PTY** (como os cartões do Orchestrator): fim de turno
   adivinhado pelo silêncio da tela, estado raspado da tela.
3. **Laço próprio sobre a API** (Messages API com tool use), como a base antiga.
4. **Um processo `claude -p` por fala** com `--resume` (como o chat do Orchestrator).

Critérios: latência de voz, autonomia igual à da CLI, quanto código nosso fica entre o dono e o
modelo, uso da assinatura do dono, troca de cérebro.

## Decisão (proposta)

**Opção 1.** O app Tauri/Rust mantém uma sessão `claude` persistente por stream-json, gera o
`mcp.json` com os servidores do Jarvis (`jarvis-pc`, `jarvis-navegador`, `jarvis-memoria`,
`jarvis-app`) e os do dono, carrega o plugin do Jarvis (`--plugin-dir`: prompt «você é o Jarvis»,
skills, hooks) e põe a voz (STT/TTS plugáveis) e a gestão do contexto (teto de 500 mil, rotação com
resumo + sumário das ferramentas + recuperação por embedding e reranker) em volta. Permissões:
`bypassPermissions` mais um "ask" por voz só para dano real. O cérebro é um trait com dois
adaptadores: `ClaudeStreamJson` e `Acp` (DeepSeek Harness `dsh --profile acp`, opencode, Gemini,
Codex).

## Consequências

- **Positivas:** nenhum código nosso entre o pedido e a decisão do modelo; o processo quente corta
  a partida a cada fala (opção 4); a troca de cérebro é um adaptador; o motor de memória e a
  extensão, já testados, são reaproveitados.
- **Negativas:** dependemos de partes da CLI que a doc não detalha (formato cru da entrada
  stream-json, interrupção sem SIGINT, `/compact` por stream) — cada uma tem alternativa
  documentada e vira teste na fatia 1; o consumo do plano num assistente sempre ligado é alto; os
  termos da Anthropic limitam a distribuição com assinatura (o release para terceiros precisa de
  chave de API); dois runtimes (Rust + Python da memória e do host nativo) no começo.
- **Neutras:** a opção 2 fica como modo "ver o terminal"; a opção 3 só volta se a CLI deixar de
  servir.

## Quando revisar

- Quando o `--bare` virar o padrão do `-p` (a doc anuncia) ou a CLI mudar o stream-json.
- Depois da medição da fatia 6 (latência e consumo): se o p95 da primeira fala ou o consumo diário
  não couberem, revisar modelo, STT local e o papel do segundo cérebro.
- Se o Jarvis for distribuído a outras pessoas (termos de uso).
