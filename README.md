# J.A.R.V.I.S

> **Recomeço (2026-12-09).** A base Python/Qt descrita abaixo foi removida desta árvore: o app, a
> voz, o barramento, a política, as capacidades e as ferramentas. Ficaram a extensão do navegador
> (`extensao/`), o host nativo dela e o motor de memória (`src/jarvis/memoryd`). O Jarvis recomeça
> como harness em Rust/Tauri sobre uma CLI de agente — ver [`docs/recomeco.md`](docs/recomeco.md) e
> [`docs/estudos/harness-rust-tauri.md`](docs/estudos/harness-rust-tauri.md). A seção
> «Histórico (a1ef225)» no fim é o que a base antiga dizia; a última versão dela é o commit `a1ef225`.

## Como rodar tudo

Os comandos abaixo são os do CI (`.github/workflows/ci.yml`, job `verificacao`, só Linux). Pré-requisitos:
[uv](https://docs.astral.sh/uv/) (Python ≥ 3.12: o uv acha ou baixa um) e Node 22 para os testes da extensão.

```bash
uv sync --frozen --group dev --group memoria
uv run --frozen ruff format --check .
uv run --frozen ruff check .
uv run --frozen mypy
uv run --frozen pytest
node --test tests/unit/navegador/*.test.mjs tests/unit/social/*.test.mjs
```

O `pytest` já roda os `.mjs` da extensão por `tests/unit/navegador/test_extensao.py`; o `node --test`
roda os mesmos arquivos direto, sem o pytest no meio.

O harness novo é um workspace Cargo (Rust ≥ 1.92: o Tauri 2.13 pede 1.92; o `crates/cerebro` sozinho compila desde a 1.88; job `rust` do CI):

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Os testes do cérebro usam um agente ACP **falso** (`crates/cerebro/src/bin/acp_falso.rs`): nenhum
teste fala com agente, modelo, conta ou rede de verdade. A janela (`app/`, Tauri 2) precisa das
bibliotecas do WebKitGTK 4.1 para compilar (no Fedora: `webkit2gtk4.1-devel`; no Ubuntu:
`libwebkit2gtk-4.1-dev`).

Para abrir a janela da fatia 1 (caixa de texto + resposta em streaming) com o cérebro que você
configurou:

```bash
JARVIS_CEREBRO=opencode cargo run -p jarvis-app   # ou JARVIS_CEREBRO=dsh, ou a linha de comando de outro agente ACP
```

O agente roda em `~/.local/share/jarvis/sessao/` (ou `$XDG_DATA_HOME/jarvis/sessao/`), uma pasta só
do Jarvis.

## O cérebro: uma CLI de agente por ACP

O Jarvis não integra provedor de modelo nenhum. Ele conversa, pelo
[Agent Client Protocol](https://agentclientprotocol.com) (stdio), com uma CLI de agente que **você**
instala e configura: [`opencode acp`](https://opencode.ai/docs/acp/) (padrão) ou
`dsh --profile acp` ([DeepSeek Harness](https://github.com/deepseek-ai/deepseek-harness), em prévia).
Os dois aceitam apontar para outros provedores — inclusive o Claude Agent SDK, se você o configurar
por conta própria. Chave de API fica em variável de ambiente ou no chaveiro do sistema, nunca em
arquivo do projeto.

> **Aviso.** Cada provedor de modelo tem os seus termos de uso. Usar uma assinatura pessoal por
> meio de uma CLI de terceiros, ou distribuir um app que faça isso, pode não ser permitido pelo
> provedor: confira os termos do seu antes de configurar. O Jarvis não bloqueia nada; a escolha é
> sua.

## O que ficou na árvore

- `Cargo.toml`, `crates/cerebro/` — o harness novo: o `trait Cerebro`, o adaptador ACP persistente
  e o agente ACP falso dos testes (ADR-0075);
- `app/` — a janela Tauri 2 (`src-tauri/`) e o front estático (`ui/`);
- `extensao/` — a extensão do navegador e o manifesto do host nativo (`extensao/host/`);
- `src/jarvis/navegador/` — o host nativo, o cliente e o estado da ponte;
- `src/jarvis/memoryd/` — o motor de memória; `schemas/memoria.sql` — o esquema dele;
- `src/jarvis/barramento/` (envelope), `src/jarvis/politica/` (política de memória),
  `src/jarvis/social/` (redes sociais), `src/jarvis/voz/` (interface de voz), mais `dados.py` e `posix.py`;
- `tests/` — a suíte desses pedaços (`tests/unit/{memoria,navegador,social}`);
- `docs/` — SPEC, ADRs, estudos, medições e handoffs; `corpus/` e `medicao/` — dados de medição;
- `licenses/`, `LICENSE` e `NOTICE` — licenças; `pyproject.toml` e `uv.lock` — dependências;
- `.github/workflows/ci.yml` — o CI.

## Histórico (a1ef225)

Tudo daqui para baixo descreve a base Python/Qt de antes do recomeço e **não vale mais** para esta
árvore. Foram removidos, e não existem mais: `tools/verificar.py`, `tools/rodar_esqueleto.py`,
`tools/harness_*.py`, `tools/corpus.py`, `tools/manifesto.py`, `tools/license_gate.py`,
`tools/instalar_omnivoice.py`, e os contratos `schemas/events.v1.json`, `schemas/event_log.sql` e
`schemas/manifesto.v1.json`. Para rodá-los, use o commit `a1ef225`.

Assistente pessoal de desktop com voz bidirecional, **Linux (Wayland e X11) e Windows desde a F0**.
Reescrita do zero; o código antigo é referência histórica fora deste repositório.

A especificação é a fonte de verdade: [`docs/SPEC-v0.md`](docs/SPEC-v0.md), decisões em
[`docs/adr/`](docs/adr/), cartões de tarefa da fase atual em [`docs/F0-tarefas.md`](docs/F0-tarefas.md).

### Estado F0

Fase **F0** — esqueleto, medição e portas de qualidade. Nenhuma capacidade real, nenhum
código de produto de voz: cada cartão entrega esqueleto, teste e número.

| Cartão | Estado |
|---|---|
| F0-01 repositório, licença, linter, CI nos dois SOs | feito |
| F0-02 barramento tipado com log encadeado por hash | feito |
| F0-09 porta de licença no CI | feito |
| F0-03 os sete processos e o evento que atravessa tudo | feito |
| F0-06 política: raízes, canonicalização, suíte de TOCTOU | feito |
| F0-05 harness da memória em grafo (SLO-11, SLO-12) | feito |
| F0-04 latência de captura e a proposta de D1 | feito |
| F0-07 ferramental de manifesto de capacidade | feito |
| F0-08 estrutura do corpus e exportador de C1 | feito |
| F0-10 ADRs com os números medidos | feito |

### Linguagem do núcleo

**D1 está decidida**: [ADR-0014](docs/adr/0014-d1-linguagem-e-ipc-do-nucleo.md), aceita em
2026-10-15 — **Python 3.12 nos sete processos no v0**, porque todo o nosso caminho de
captura→evento soma 0,575 ms p95 (0,72% do orçamento de 80 ms do SLO-1) e a diferença para
Rust é 0,14% do orçamento.

A fronteira continua trocável de propósito: o contrato do barramento vive em arquivos de dados
(`schemas/events.v1.json`, `schemas/event_log.sql`, `schemas/manifesto.v1.json`), então trocar
a linguagem de `audio-io` ou `agentd` não reescreve contrato. O **gatilho de reabertura** está
escrito na ADR: se a medição da F1, com AEC, ASR e TTS reais, passar de 80 ms p95 em
captura→evento, D1 reabre e esses dois processos voltam a ser candidatos a Rust.

### Licença

Apache-2.0 (uso comercial permitido, concessão de patente explícita) — ver [`LICENSE`](LICENSE) e
[ADR-0011](docs/adr/0011-reranker-licenca-comercial.md). Nenhuma dependência ou modelo com
cláusula não comercial entra no produto — dependências, pacote, download do produto e padrões; o
CI verifica isso em todo commit. A única exceção registrada é o motor de **uso pessoal** abaixo,
que fica fora de tudo isso e que a porta de licença confere que continua fora.

### Voz: o padrão e o OmniVoice (só uso pessoal)

**O uso padrão do Jarvis é o motor local `tts-piper-epitran`** (voz `pt_BR-faber-medium` do
`rhasspy/piper-voices`, repositório MIT e *dataset* CC0, lida pelo onnxruntime; fonemização pelo
`epitran`, MIT): roda na sua máquina e permite uso comercial.

**Se você usar o OmniVoice, é uso pessoal e não comercial.** O
[OmniVoice](https://github.com/k2-fsa/OmniVoice) (k2-fsa) clona uma voz a partir de 3–10 s de
referência; o código é Apache-2.0, mas os [pesos](https://huggingface.co/k2-fsa/OmniVoice) são
**CC-BY-NC** e o tokenizador de áudio que vem com eles segue a Boson Higgs Audio 2 Community
License (atribuições no [`NOTICE`](NOTICE)). Ele não é dependência, não vai no AppImage, no
`.deb` nem no `.rpm` e nunca é o padrão: você o instala para si, a partir do repositório, num
Python isolado, e liga declarando o uso pessoal na configuração —
[ADR-0039](docs/adr/0039-omnivoice-motor-opcional-de-uso-pessoal.md) e
[COMO-TESTAR §1.8](docs/COMO-TESTAR.md).

(O instalador `tools/instalar_omnivoice` e o cadastro de voz ficaram na base antiga, no commit `a1ef225`.)

**Clonagem de voz, com ética:** só a sua voz, ou a de quem lhe deu permissão — o model card
proíbe clonagem sem autorização, imitação de pessoa, fraude e golpe. O Jarvis só usa voz que você
cadastrou com essa declaração; não há ferramenta do assistente que clone voz por pedido falado.
O [VoiceStudio](https://github.com/debpalash/VoiceStudio) (AGPL-3.0) é outro programa que usa o
OmniVoice: citado aqui como referência, nenhum código dele está no Jarvis.

### Atribuições

Componentes de terceiros com **atribuição obrigatória** (CC-BY), que aparecem também na tela
"sobre" da interface e em `NOTICE`:

- **nvidia/parakeet-tdt-0.6b-v2** — © NVIDIA Corporation, CC-BY-4.0.
- **nvidia/parakeet-tdt-0.6b-v3** — © NVIDIA Corporation, CC-BY-4.0.

Do motor opcional de **uso pessoal** (não distribuído; ver acima e o `NOTICE`):
**k2-fsa/OmniVoice** (Han Zhu et al., k2-fsa, 2026 — pesos CC-BY-NC) e
**k2-fsa/OmniVoice:audio_tokenizer** ("Built with Higgs Materials licensed from Boson AI USA,
Inc. … and Meta Llama 3 licensed under the Meta Llama 3 Community License").

A lista completa de licenças (modelos, dependências e ferramentas externas) está em
`docs/licencas.md`, gerada pelo `tools/license_gate.py` da base antiga. A verificação era parte do CI dela:
`--verificar-atribuicao` falhava se a atribuição sair de qualquer um dos
três lugares.
