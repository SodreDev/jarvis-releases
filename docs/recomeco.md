# Recomeço do Jarvis (2026-12-09)

O dono desistiu da base Python/Qt. O Jarvis recomeça como **harness em Rust + Tauri** sobre uma
CLI de agente (Claude Code; outro cérebro plugável), com as ferramentas expostas por MCP. O
desenho está em [`estudos/harness-rust-tauri.md`](estudos/harness-rust-tauri.md) e na
[ADR-0075](adr/0075-harness-rust-tauri-sobre-cli-de-agente.md).

**Último commit da base antiga: `a1ef225`** ("Janela não importa o áudio (ADR-0019)…"). O git
guarda tudo: `git show a1ef225:<caminho>` ou `git checkout a1ef225 -- <caminho>` traz qualquer
arquivo de volta.

## O que foi removido (863 arquivos, com `git rm`)

| Área | O que era | Arquivos |
|---|---|---|
| `src/jarvis/gui`, `ui` | a janela Qt/QML, as abas, a bandeja | 56 |
| `src/jarvis/voz`, `audio_io`, `agentd`, `microfone`, `chamada` | STT/TTS, captura, VAD, barge-in, a voz na ligação | 86 |
| `src/jarvis/s2`, `decisao`, `entrada`, `acerto`, `tarefas`, `delegacao` | o laço do modelo, o roteamento, os cenários, a delegação ao Claude Code | 55 |
| `src/jarvis/politica`, `policy`, `manifesto` | PDP, modos, catálogo, validadores (menos `politica/memoria.py`, que ficou) | 24 |
| `src/jarvis/capacidades`, `executor`, `caixa`, `apps`, `tela`, `mcp` | as ferramentas do PC, o executor, o cliente MCP | 114 |
| `src/jarvis/barramento` | o barramento de eventos entre os sete processos (menos `envelope.py`) | 8 |
| `src/jarvis/provedores`, `social` | provedores de modelo; o agente das redes sociais (menos `social/redes.py`) | 26 |
| `src/jarvis/navegador` | `ferramentas`, `controle`, `risco`, `alvo`: a parte do Jarvis antigo, não da ponte | 4 |
| `src/jarvis/memoryd/ferramentas.py`, `__main__.py` | as tools `memoria.*` presas ao catálogo e à política; o processo do barramento | 2 |
| demais módulos soltos de `src/jarvis` | `ambiente`, `arquivos`, `fatiador`, `imagem`, `licencas`, `medicao`, `processo`, `rede`, `relogio`, `supervisao`, `trilha`, `corpus` | 16 |
| `tests/` | os testes do que saiu (unit, integration, e2e) | 322 |
| `tools/` | harnesses de medição, portões de CI, empacotador, verificador | 64 |
| `catalogo/` | os 79 manifestos YAML das capacidades | 79 |
| `schemas/` (menos `memoria.sql`) | contrato do barramento, auditoria, manifesto, roteamento | 5 |
| `tabelas/s1.v1.json` | a tabela de reação rápida do S1 (frases fixas) | 1 |
| `packaging/linux/*.desktop` | o lançador do app | 1 |

Também saíram do `pyproject.toml`: os scripts `jarvis` e `jarvis-voz`, os grupos `gui`, `voz`,
`edge`, `asr`, `corpus`, `medicao`, `dispositivo`, e as dependências `jsonschema` e `pyyaml`. O
`uv.lock` foi regenerado.

`dist-teste/` (os pacotes de teste da base antiga) nunca esteve no git (`.git/info/exclude`).
A ferramenta de faxina `descartar` apagou os três pacotes (`.AppImage`, `.deb`, `.rpm`: 1,2 GB) e
**recusou** `AppDir/` (1,2 GB), `trabalho/` (108 MB), `ferramentas/` (39 MB) e `nativo/`, por não
terem cara de build: ficam no disco até o dono decidir.

## O que ficou, e por quê

| Caminho | Por quê |
|---|---|
| `extensao/` | decisão do dono: a extensão do navegador fica (MV3, sem dependência de terceiros) |
| `src/jarvis/navegador/{host,protocolo,quadro,instalar,cliente,estado}.py` | **a ponte**: o host nativo é o que o navegador lança (`connectNative`), troca quadros por stdio com a extensão e escuta o Jarvis num socket Unix. Sem ele a extensão não fala com ninguém. `instalar` registra o host nos navegadores; `cliente` é o lado do Jarvis do socket; `estado` diz se a ponte está viva. Nenhum decide nada |
| `src/jarvis/social/redes.py` | só a lista `IDS` das redes, que o `protocolo` da ponte usa para validar o `modo` |
| `src/jarvis/memoryd/` (menos `ferramentas` e `__main__`) | decisão do dono: o motor de memória — livro-razão SQLite (`livro`, `esquema`), grafo (`grafo`), índice vetorial LanceDB (`indice_vetorial`), embedding local e5-small (`embedding`), busca híbrida densa + FTS5 + RRF (`fusao`, `recuperacao`), cofre Fernet (`cofre`), importação e conversa |
| `schemas/memoria.sql` | o esquema que `memoryd/esquema.py` aplica |
| `src/jarvis/{dados,posix}.py` | onde moram os dados; socket Unix e uid para a ponte |
| `src/jarvis/barramento/envelope.py` | o `uuid7` que o livro usa (o `__init__` do pacote agora só reexporta o envelope) |
| `src/jarvis/politica/memoria.py`, `src/jarvis/voz/interface.py` | `Estado` e `normalizar` da memória, e o `Onde` que ela usa (o `__init__` de `voz` agora só reexporta a interface) |
| `tests/` que sobraram | os da memória (6 arquivos + `test_indice_vetorial`, com o helper `_onde_esta` copiado de `tools/harness_indice.py`), os do host e da ponte, os `.mjs` da extensão, `tests/conftest.py` (sem o `audio_io`) e `tests/unit/conftest.py` (isola HOME e XDG) |
| `docs/` inteira | histórico de decisões; o dono decide depois |
| `LICENSE`, `NOTICE`, `README.md`, `.gitignore`, `licenses/` | pedido do dono; `licenses/modelos.toml` fixa o commit e o sha256 do e5-small que o `embedding` baixa |

### Mantidos por dúvida (o dono decide)

- `corpus/` e `medicao/` (`enderecamento/falas.jsonl`, `vad_bench.rs`): dados de avaliação de voz
  e uma medição de VAD em Rust — podem servir para medir a voz do harness novo.
- `CONTRIBUTING.md`: descreve o fluxo da base antiga.
- `.mcp.json`, `.claude/settings.json`, `.claude/orchestrator-rules.md`: **já estavam versionados**
  antes do recomeço, embora sejam arquivos locais do Orchestrator (o `.mcp.json` traz um caminho
  absoluto do PC). Não os mexi neste commit; tirá-los do índice (`git rm --cached`) é decisão do
  dono.

## O que o CI valida agora

`.github/workflows/ci.yml`, só Ubuntu: `ruff format --check`, `ruff check`, `mypy --strict`,
`pytest` (memória com LanceDB de verdade, host nativo, e os `.mjs` da extensão chamados pelo
`test_extensao.py`) e `node --test` nos testes da extensão. Saíram os passos que conferiam o que
foi removido: Qt offscreen, ffmpeg, procedência das ADRs (`tools/adr.py`), corpus
(`tools/corpus.py`), manifestos (`tools/manifesto.py`) e a porta de licença
(`tools/license_gate.py`). O Windows saiu da matriz: o host usa socket Unix e a suíte de lá já era
informativa.

## Lacunas conhecidas

- **Não há reranker no motor de memória.** `recuperacao.py` diz: "sem reranker e sem MMR nesta
  fatia". A busca é densa (e5-small) + léxica (FTS5) + RRF + grafo. O reranker do Orchestrator
  (cross-encoder) é o modelo a copiar — ver o estudo.
- O motor não tem mais processo próprio nem ferramenta exposta: o `__main__` falava com o
  barramento e as `memoria.*` passavam pela política. O servidor MCP de memória é a fatia 2 do
  estudo.
- A ponte do navegador continua em Python; o estudo propõe mantê-la como está até o servidor MCP do
  navegador existir.
