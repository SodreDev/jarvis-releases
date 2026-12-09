# Estudo — a extensão de navegador do novo Jarvis: o que Claude, DevTools e Playwright fazem, e o que a nossa `extensao/` precisa

*sonnet-extensao, 2026-12-09. Pesquisa e estudo, sem implementar. Só leitura em `extensao/`. O que foi
**rodado** nesta sessão está marcado **[PROVADO]** e tem a saída guardada em
`docs/estudos/extensao-navegador-referencias-sondas/saidas/`; o que veio de documentação ou de outro
projeto está marcado **[DOC]**; o que não deu para confirmar está em **NÃO VERIFICADO** (seção 5).*

## 0. Resumo (para decidir)

1. **Título e endereço se confundem por três causas, todas provadas** (seção 3.1):
   (a) o navegador **preenche `tab.title` com o endereço** (`host/caminho`, sem o `http://`) quando a
   página não tem `<title>` ou ainda está carregando — e a extensão repassa `tab.title` cru como
   `titulo` (`extensao/background.js:113`); (b) na página de erro de rede (`ERR_CONNECTION_REFUSED`)
   o `chrome.tabs` diz `title="127.0.0.1"` e `url="http://127.0.0.1:19999/"` (o endereço pedido),
   enquanto o CDP/DevTools diz `chrome-error://chromewebdata/`; (c) em SPA a URL muda **antes** do
   título (evento `url`, depois evento `title`), e a extensão lê os dois num instante só
   (`conferido`, `background.js:486`). Nenhuma das três distingue "sem título" de "título igual ao
   endereço".
2. **O que o Playwright MCP e o chrome-devtools-mcp (os dois rodados; o Claude in Chrome não foi chamado, seção 1.1) têm em comum**: cada resposta
   de página traz `URL` e `Título` em **campos separados** (Playwright: linhas `Page URL:` /
   `Page Title:`; DevTools: `N: título (url)` e `RootWebArea "título" url="…"` por frame). **O caso "sem
   título" é tratado de modos diferentes**: Playwright simplesmente omite a linha `Page Title`
   (`[]` na lista de abas); o DevTools mostra a URL no lugar do título — a armadilha que não
   queremos.
3. **A árvore de acessibilidade pelo CDP resolve de uma vez** o que a nossa extensão não faz:
   atravessa shadow DOM **aberto e fechado**, atravessa iframe de mesma origem e (com
   `Target.setAutoAttach` + `flatten`) iframe **de outro site (OOPIF)**; todos provados no Chromium 158
   dentro de uma extensão MV3 de teste (seção 1.6). A nossa extensão lê o DOM por `querySelectorAll`
   no frame de topo: **não vê iframe nem shadow DOM** (`manifest.json` `all_frames:false`;
   `content.js:13-17`).
4. **Limites artificiais da nossa extensão** (seção 3.3): 80 alvos resolvíveis, 120 no mapa, 300
   links, 12 000 caracteres de texto, 200 mensagens de console, 200 pedidos de rede **sem cabeçalho,
   corpo nem falha**, resultado de `eval` com 10 000 caracteres, rolagem ±2 000 px por chamada, 15 s
   para carregar. Em página com mais de 80 botões/links o alvo por texto **some em silêncio**
   (`content.js:476,526,577,593`).
5. **Proposta** (seção 4): 31 ferramentas MCP (contadas no §4.3); toda resposta leva um objeto `pagina` com `url`,
   `titulo` (nulo quando não há `<title>`, **nunca** a URL), `status`, `url_pendente`, `frame_id`; refs
   baseados em `backendNodeId` do CDP; console e rede gravados **desde o anexo**, com cursor e sem
   teto; diálogos tratados; `esperar` de verdade. A extensão passa a ser **CDP-primeiro** com o
   content script só para a faixa e o PARAR.

## 1. Como o Claude (e os outros) controlam e depuram o navegador

### 1.1 Método e o que NÃO foi feito

- **Playwright MCP** `@playwright/mcp` 0.0.86 e **chrome-devtools-mcp** 1.16.0 foram instalados
  por `npm install` e rodados por um cliente MCP de 25 linhas
  (`docs/estudos/extensao-navegador-referencias-sondas/mcp/client.mjs`), contra um **Chromium 158 do
  próprio Playwright com perfil temporário isolado** (`--headless --isolated`), nunca o Brave do dono.
  **Essas flags isolam o perfil; elas NÃO cortam a rede.** Nas rodadas que geraram as saídas de
  `saidas/` a máquina tinha rede e o tráfego não foi medido. Dois pontos do chrome-devtools-mcp: ele
  coleta estatísticas de uso por padrão e checa atualização. As saídas guardadas **não registram** a
  linha de comando das rodadas originais: se `--no-usage-statistics` foi usado nelas é **NÃO VERIFICADO**
  (a reprodução do §6 o usa); a variável `CHROME_DEVTOOLS_MCP_NO_UPDATE_CHECKS=1` não estava no
  `client.mjs` do commit 76dcfa1 (confirmável no histórico) e passou a estar nele; a CrUX só é consultada em *traces* de desempenho, que não usei. O isolamento de
  rede só passou a ser **provado** na reprodução do §6, feita num *namespace* de rede com só o
  loopback (`unshare -rn`; `curl https://registry.npmjs.org` falha com exit 7 lá dentro), com o mesmo
  resultado. As ferramentas foram listadas por `tools/list` (esquema JSON real) e chamadas só em
  páginas servidas por mim em `127.0.0.1:18765`, `127.0.0.1:18766` e `localhost:18766`
  (`docs/estudos/extensao-navegador-referencias-sondas/site/`): título diferente da URL, página sem `<title>`, SPA que troca URL e título,
  título tardio, iframes (mesma origem, outra origem, `srcdoc`, outro site/OOPIF), shadow DOM aberto
  e **fechado**, formulário, `alert`/`confirm`, console, `fetch` 200 e 500, `window.open` e
  `target=_blank`, lista virtual (10 000 itens, 12 no DOM), página 404 e página de erro de rede.
- **Claude in Chrome (`mcp__claude-in-chrome__*`) NÃO foi chamado.** Ele age no Chrome real do dono
  (com os logins dele): a regra do dono é nunca usar esse navegador. As ferramentas foram
  enumeradas **só pelos esquemas** que o harness entrega (seção 1.2); o formato do que elas devolvem
  fica **NÃO VERIFICADO** (seção 5).
- A extensão MV3 de sonda (`docs/estudos/extensao-navegador-referencias-sondas/cdp/ext/`) foi carregada com `--load-extension` no mesmo
  Chromium e dirigida por CDP para provar `chrome.tabs`, `chrome.webNavigation`, `chrome.scripting`,
  `chrome.dom` e `chrome.debugger` (anexo, OOPIF, diálogo, captura). **Nenhuma** conta, site de
  terceiro, nem o Brave do dono foi aberto. `example.com` não foi necessário.

### 1.2 Claude in Chrome — as 20 ferramentas (esquemas do harness) **[DOC do harness]**

| ferramenta | finalidade | parâmetros (`*` obrigatório) |
|---|---|---|
| `tabs_context_mcp` | lista as abas do **grupo** da sessão (ids); cria o grupo/janela | `createIfEmpty`: boolean |
| `tabs_create_mcp` | cria aba vazia no grupo | — |
| `tabs_close_mcp` | fecha aba do grupo | `tabId`*: integer |
| `navigate` | vai a uma URL, ou `"back"`/`"forward"` | `url`*: string; `tabId`: number; `force`: boolean (descarta o "Sair do site?") |
| `read_page` | árvore de acessibilidade do DOM (com `ref_N`) | `tabId`*; `filter`: `"interactive"`\|`"all"`; `depth` (padrão 15); `ref_id` (subárvore); `max_chars` (padrão 50 000) |
| `find` | acha elementos em linguagem natural (até 20, com ref) | `query`*, `tabId`* |
| `get_page_text` | texto bruto, priorizando o artigo | `tabId`*; `max_chars` (padrão 50 000) |
| `computer` | mouse, teclado e tela | `action`*: `left_click`\|`right_click`\|`double_click`\|`triple_click`\|`type`\|`screenshot`\|`wait`\|`scroll`\|`key`\|`left_click_drag`\|`zoom`\|`scroll_to`\|`hover`; `tabId`*; `coordinate`:[x,y]; `start_coordinate`; `ref`; `text`; `region`:[x0,y0,x1,y1]; `scroll_direction`: up/down/left/right; `scroll_amount` 1–10 (3); `duration` ≤10 s; `repeat` 1–100; `modifiers` (`ctrl+shift`…); `scale` 0,1–1; `save_to_disk`; `action_summary` |
| `form_input` | preenche campo/checkbox/select por ref | `ref`*, `value`* (string\|boolean\|number), `tabId`*, `action_summary` |
| `javascript_tool` | roda JS na página (REPL, `await` no topo) | `action`* = `"javascript_exec"`; `text`*; `tabId`* |
| `read_console_messages` | console da aba (só do domínio atual) | `tabId`*; `pattern` (regex); `onlyErrors`; `limit` (100); `clear` |
| `read_network_requests` | requisições HTTP da aba (limpa ao trocar de domínio; auth = `REDACTED`) | `tabId`*; `urlPattern`; `limit` (100); `clear` |
| `file_upload` | envia arquivo a `<input type=file>` por ref (≤10 MB) | `paths`*: string[]; `ref`*; `tabId`* |
| `upload_image` | envia screenshot já tirado a um alvo | `imageId`*; `tabId`*; `ref`\|`coordinate`; `filename` |
| `gif_creator` | grava e exporta GIF das ações | `action`*: `start_recording`\|`stop_recording`\|`export`\|`clear`; `tabId`*; `download`; `filename`; `options`:{showClickIndicators, showDragPaths, showActionLabels, showProgressBar, showWatermark, quality 1–30} |
| `resize_window` | tamanho da janela | `width`*, `height`*, `tabId`* |
| `browser_batch` | executa N chamadas em sequência numa ida só (não aninha; para no 1º erro) | `actions`*: [{`name`, `input`}] |
| `list_connected_browsers` / `select_browser` / `switch_browser` | escolhe qual Chrome (extensão) usar | `deviceId`* (só `select_browser`) |

O que **não** existe nesse conjunto: espera por condição (só `computer.wait` de até 10 s), tratamento
de diálogo JS, histórico/recarregar, parâmetro de **frame**, `url` e `título` como campos próprios
(a lista de abas vem de `tabs_context_mcp`; o formato exato é NÃO VERIFICADO), cookies, downloads,
emulação. A documentação oficial confirma: um diálogo JS **trava** os comandos do navegador e o
usuário precisa dispensá-lo à mão ([Claude Code + Chrome](https://code.claude.com/docs/en/chrome)).

### 1.3 Playwright MCP 0.0.86 — 25 ferramentas padrão **[PROVADO: `tools/list`]**

Os parâmetros completos (tipo, padrão, descrição) estão em `docs/estudos/extensao-navegador-referencias-sondas/saidas/pw.schema.md`.

| ferramenta | finalidade (da descrição oficial) | parâmetros (`*` = obrigatório) |
|---|---|---|
| `browser_close` | Close the browser and all open tabs. | — |
| `browser_resize` | Resize the browser window | `width`*: number; `height`*: number |
| `browser_console_messages` | Returns all console messages | `level`: "error"\|"warning"\|"info"\|"debug"; `all`: boolean; `filename`: string |
| `browser_handle_dialog` | Handle a dialog | `accept`*: boolean; `promptText`: string |
| `browser_emulate_media` | Emulate CSS media features for the page, for example switch between the light and dark color scheme. Omitted parameters are left unchanged; null clears an override. | `colorScheme`: "light"\|"dark"; `reducedMotion`: "reduce"\|"no-preference"; `forcedColors`: "active"\|"none"; `contrast`: "more"\|"no-preference"; `media`: "screen"\|"print" |
| `browser_evaluate` | Evaluate JavaScript expression on page or element | `element`: string; `target`: string; `function`*: string; `filename`: string |
| `browser_file_upload` | Upload one or multiple files | `paths`: string[] |
| `browser_drop` | Drop files or MIME-typed data onto an element, as if dragged from outside the page. At least one of "paths" or "data" must be provided. | `element`: string; `target`*: string; `paths`: string[]; `data`: object |
| `browser_find` | Search the accessibility snapshot of the current page for text or a regular expression. Returns matching snapshot nodes with a few lines of surrounding context (like sear… | `text`: string; `regex`: string; `maxResults`: number; `filename`: string |
| `browser_fill_form` | Fill multiple form fields | `fields`*: {element,target,name,type,value}[] |
| `browser_press_key` | Press a key on the keyboard | `key`*: string |
| `browser_type` | Type text into editable element | `element`: string; `target`*: string; `text`*: string; `submit`: boolean; `slowly`: boolean |
| `browser_navigate` | Navigate to a URL | `url`*: string |
| `browser_navigate_back` | Go back to the previous page in the history | — |
| `browser_network_requests` | Returns a numbered list of network requests since loading the page. Use browser_network_request with the number to get full details. | `static`: boolean; `filter`: string; `all`: boolean; `filename`: string |
| `browser_network_request` | Returns full details (headers and body) of a single network request, or a single part if `part` is set. Use the number from browser_network_requests. | `index`*: integer; `part`: "request-headers"\|"request-body"\|"response-headers"\|"response-body"; `filename`: string |
| `browser_run_code_unsafe` | Run a Playwright code snippet. Unsafe: executes arbitrary JavaScript in the Playwright server process and is RCE-equivalent. | `code`: string; `filename`: string |
| `browser_take_screenshot` | Take a screenshot of the current page. Use browser_snapshot for actions by default. With the vision capability enabled, use screenshot coordinates with the coordinate-bas… | `element`: string; `target`: string; `type`: "png"\|"jpeg"\|"webp"; `filename`: string; `fullPage`: boolean; `scale`: "css"\|"device" |
| `browser_snapshot` | Capture accessibility snapshot of the current page, this is better than screenshot | `target`: string; `filename`: string; `depth`: number; `boxes`: boolean |
| `browser_click` | Perform click on a web page | `element`: string; `target`*: string; `doubleClick`: boolean; `button`: "left"\|"right"\|"middle"; `modifiers`: "Alt"\|"Control"\|"ControlOrMeta"\|"Meta"\|"Shift"[] |
| `browser_drag` | Perform drag and drop between two elements | `startElement`: string; `startTarget`*: string; `endElement`: string; `endTarget`*: string |
| `browser_hover` | Hover over element on page | `element`: string; `target`*: string |
| `browser_select_option` | Select an option in a dropdown | `element`: string; `target`*: string; `values`*: string[] |
| `browser_tabs` | List, create, close, or select a browser tab. | `action`*: "list"\|"new"\|"close"\|"select"; `index`: number; `url`: string; `isolatedContext`: string |
| `browser_wait_for` | Wait for text to appear or disappear or a specified time to pass. When both text and textGone are provided, waits for the first one to happen | `time`: number; `text`: string; `textGone`: string |

Com `--caps vision,pdf,devtools` entram mais 20 (`saidas/pwextra.schema.md`):

| ferramenta | finalidade (da descrição oficial) | parâmetros (`*` = obrigatório) |
|---|---|---|
| `browser_resume` | Resume script execution after it was paused. When called with step set to true, execution will pause again before the next action. | `step`: boolean; `location`: string |
| `browser_highlight` | Show a persistent highlight overlay around the element on the page. | `element`: string; `target`*: string; `style`: string |
| `browser_hide_highlight` | Remove a highlight overlay previously added for the element. | `element`: string; `target`: string |
| `browser_annotate` | Open the Playwright Dashboard in annotation mode for the current page and wait for the user to draw annotations. Returns the annotated screenshot, ARIA snapshot, and the … | — |
| `browser_mouse_move_xy` | Move mouse to a given position | `x`*: number; `y`*: number |
| `browser_mouse_click_xy` | Click mouse button at a given position | `x`*: number; `y`*: number; `button`: "left"\|"right"\|"middle"; `clickCount`: number; `delay`: number |
| `browser_mouse_drag_xy` | Drag left mouse button to a given position | `startX`*: number; `startY`*: number; `endX`*: number; `endY`*: number |
| `browser_mouse_down` | Press mouse down | `button`: "left"\|"right"\|"middle" |
| `browser_mouse_up` | Press mouse up | `button`: "left"\|"right"\|"middle" |
| `browser_mouse_wheel` | Scroll mouse wheel | `deltaX`: number; `deltaY`: number |
| `browser_pdf_save` | Save page as PDF | `filename`: string |
| `browser_start_recording` | Start recording actions that the user performs in the browser as Playwright code. Use it when the user wants to demonstrate a flow manually. Call browser_stop_recording w… | — |
| `browser_stop_recording` | Stop the recording started with browser_start_recording and return the recorded actions as Playwright code. | — |
| `browser_start_tracing` | Start trace recording | — |
| `browser_stop_tracing` | Stop trace recording | — |
| `browser_start_video` | Start video recording | `filename`: string; `size`: {width,height}; `fps`: number; `cursor`: boolean |
| `browser_stop_video` | Stop video recording | — |
| `browser_video_chapter` | Add a chapter marker to the video recording. Shows a full-screen chapter card with blurred backdrop. | `title`*: string; `description`: string; `duration`: number |
| `browser_video_show_actions` | Annotate subsequent actions performed on the page with a callout that names the action and, when styled, marks the action point and highlights the target element. Useful … | `duration`: number; `position`: "top-left"\|"top"\|"top-right"\|"bottom-left"\|"bottom"\|"bottom-right"; `cursor`: "none"\|"pointer"; `style`: {point,highlight,title} |
| `browser_video_hide_actions` | Stop annotating actions performed on the page. | — |

Opções do servidor que mexem nos limites (todas do `--help`): `--timeout-action` (padrão 5 000 ms),
`--timeout-navigation` (60 000 ms), `--timeout-settle` (500 ms), `--snapshot-mode full|none`,
`--snapshot-boxes`, `--image-responses allow|omit|only`, `--console-level`, `--output-max-size`,
`--extension` (liga a um navegador já aberto pela extensão "Playwright Extension"), `--cdp-endpoint`,
`--allowed-origins/--blocked-origins`, `--caps`.

### 1.4 chrome-devtools-mcp 1.16.0 — 37 ferramentas **[PROVADO: `tools/list`]**

Todas as ferramentas "de página" exigem `pageId` (roteamento por id, `--page-id-routing` ligado por
padrão). Esquemas completos em `saidas/dt.schema.md`.

| ferramenta | finalidade (da descrição oficial) | parâmetros (`*` = obrigatório) |
|---|---|---|
| `click` | Clicks on the provided element | `pageId`*: number; `uid`*: string; `dblClick`: boolean; `includeSnapshot`: boolean |
| `close_page` | Closes the page by its index. The last open page cannot be closed. | `pageId`*: number |
| `drag` | Drag an element onto another element | `pageId`*: number; `from_uid`*: string; `to_uid`*: string; `includeSnapshot`: boolean |
| `emulate` | Emulates various features on the target page. Each call replaces all emulation settings (except extraHttpHeaders), so pass all desired settings in a single call. | `pageId`*: number; `networkConditions`: "Offline"\|"Slow 3G"\|"Fast 3G"\|"Slow 4G"\|"Fast 4G"; `cpuThrottlingRate`: number; `geolocation`: string; `userAgent`: string; `colorScheme`: "dark"\|"light"\|"auto"; `forcedColors`: "active"\|"none"\|"auto"; `prefersContrast`: "more"\|"less"\|"custom"\|"no-preference"\|"auto"; `prefersReducedMotion`: "reduce"\|"no-preference"\|"auto"; `viewport`: string; `extraHttpHeaders`: string |
| `evaluate_script` | Evaluate JavaScript inside the target page. The source can be provided inline or loaded from a local file. Returns the response as JSON, so returned values have to be JSO… | `pageId`*: number; `function`: string; `sourcePath`: string; `format`: "function"\|"script"; `args`: string[]; `filePath`: string; `dialogAction`: string; `waitForStableDom`: boolean |
| `fill` | Type text into an input, text area or select an option from a <select> element. | `pageId`*: number; `uid`*: string; `value`*: string; `includeSnapshot`: boolean |
| `fill_form` | Fill out multiple form elements (inputs, selects, checkboxes, radios) at once. ALWAYS prefer this tool over multiple individual 'fill' or 'click' calls when interacting w… | `pageId`*: number; `elements`*: {uid,value}[]; `includeSnapshot`: boolean |
| `get_console_message` | Gets a console message by its ID. You can get all messages by calling list_console_messages. | `pageId`*: number; `msgid`*: number |
| `get_css_styles` | Retrieve computed styles, matched CSS rules, inline styles (element.style), inherited styles, custom properties, and cascade wrappers (@layer, @media, @container, @scope)… | `pageId`*: number; `uid`*: string; `pageSize`: integer; `pageIdx`: integer; `computedProperties`: string[] |
| `get_devtools_comments` | Retrieve user comments from the DevTools window for the page. If no comment is pending, waits up to `timeout` ms for the user to send one, then returns. Call it again to … | `pageId`*: number; `timeout`: integer; `includeTransmitted`: boolean |
| `get_network_request` | Gets a network request by an optional reqid, if omitted returns the currently selected request in the DevTools Network panel. Useful for inspecting request headers (inclu… | `pageId`*: number; `reqid`: number; `requestFilePath`: string; `responseFilePath`: string |
| `handle_dialog` | If a browser dialog was opened, use this command to handle it | `pageId`*: number; `action`*: "accept"\|"dismiss"; `promptText`: string |
| `hover` | Hover over the provided element | `pageId`*: number; `uid`*: string; `includeSnapshot`: boolean |
| `lighthouse_audit` | Get Lighthouse scores, failing audits, and the DOM nodes they flag for accessibility, SEO, best practices, and agentic browsing. Full reports are saved to disk. This excl… | `pageId`*: number; `mode`: "navigation"\|"snapshot"; `device`: "desktop"\|"mobile"; `outputDirPath`: string |
| `list_console_messages` | List all console messages for the target page since the last navigation. | `pageId`*: number; `pageSize`: integer; `pageIdx`: integer; `types`: "log"\|"debug"\|"info"\|"error"\|"warn"\|"dir"\|"dirxml"\|"table"\|"trace"\|"clear"\|"startGroup"\|"startGroupCollapsed"\|"endGroup"\|"assert"\|"profile"\|"profileEnd"\|"count"\|"timeEnd"\|"verbose"\|"issue"[]; `includePreservedMessages`: boolean; `includeStackTraces`: boolean |
| `list_network_requests` | Lists the most recent requests for the target page since the last navigation. | `pageId`*: number; `pageSize`: integer; `pageIdx`: integer; `resourceTypes`: "document"\|"stylesheet"\|"image"\|"media"\|"font"\|"script"\|"texttrack"\|"xhr"\|"fetch"\|"prefetch"\|"eventsource"\|"manifest"\|"signedexchange"\|"ping"\|"cspviolationreport"\|"preflight"\|"fedcm"\|"other"[]; `includePreservedRequests`: boolean |
| `list_pages` | Get a list of pages open in the browser. | — |
| `navigate_page` | Go to a URL, or back, forward, or reload. Use project URL if not specified otherwise. | `pageId`*: number; `type`: "url"\|"back"\|"forward"\|"reload"; `url`: string; `ignoreCache`: boolean; `handleBeforeUnload`: "accept"\|"dismiss"; `initScript`: string; `timeout`: integer |
| `new_page` | Open a new tab and load a URL. Use project URL if not specified otherwise. | `url`*: string; `background`: boolean; `isolatedContext`: string; `timeout`: integer |
| `open_devtools` | Open a DevTools window for the selected page. | `pageId`*: number |
| `performance_analyze_insight` | Provides more detailed information on a specific Performance Insight of an insight set that was highlighted in the results of a trace recording. | `pageId`*: number; `insightSetId`*: string; `insightName`*: string |
| `performance_start_trace` | Start a performance trace on the target webpage. Use to find frontend performance issues, Core Web Vitals (LCP, INP, CLS), and improve page load speed. | `pageId`*: number; `reload`: boolean; `autoStop`: boolean; `ignoreCache`: boolean; `filePath`: string |
| `performance_stop_trace` | Stop the active performance trace recording on the target webpage. | `pageId`*: number; `filePath`: string |
| `press_key` | Press a key or key combination. Use this when other input methods like fill() cannot be used (e.g., keyboard shortcuts, navigation keys, or special key combinations). Not… | `pageId`*: number; `key`*: string; `includeSnapshot`: boolean |
| `resize_page` | Requests the specified page dimensions. Chrome may enforce a minimum window size, so the resulting page dimensions can differ from the requested values. | `pageId`*: number; `width`*: integer; `height`*: integer |
| `resolve_devtools_comment` | Append an agent reply to a DevTools comment thread and mark it as resolved. | `pageId`*: number; `threadId`*: string; `replyText`: string |
| `reveal_in_devtools` | Navigate DevTools to a specified panel and highlight a target DOM node or network request. The parameters uid and reqid are mutually exclusive. | `pageId`*: number; `panelName`: string; `uid`: string; `reqid`: number |
| `screencast_start` | Starts recording a screencast (video) of the target page. | `pageId`*: number; `filePath`: string |
| `screencast_stop` | Stops the active screencast recording on the target page. | `pageId`*: number |
| `select_page` | Select a page as a context for future tool calls. | `pageId`*: number; `bringToFront`: boolean |
| `set_logpoints` | Set the complete set of logpoints of the selected page: logpoints not in the list are removed, new ones are added, and an empty list removes all. A logpoint logs expressi… | `pageId`*: number; `logpoints`*: string[] |
| `take_heapsnapshot` | Capture a heap snapshot of the target page. Use to analyze the memory distribution of JavaScript objects and debug memory leaks. | `pageId`*: number; `filePath`*: string |
| `take_screenshot` | Take a screenshot of the page or element. | `pageId`*: number; `format`: "png"\|"jpeg"\|"webp"; `quality`: number; `uid`: string; `fullPage`: boolean; `omitBackground`: boolean; `filePath`: string |
| `take_snapshot` | Take a text snapshot of the target page based on the a11y tree. The snapshot lists page elements along with a unique identifier (uid). Always use the latest snapshot. Pre… | `pageId`*: number; `selector`: string; `verbose`: boolean; `filePath`: string |
| `type_text` | Type text using keyboard into a previously focused input | `pageId`*: number; `text`*: string; `submitKey`: string |
| `upload_file` | Upload a file through a provided element. | `pageId`*: number; `uid`*: string; `filePaths`*: string[]; `includeSnapshot`: boolean |
| `wait_for` | Wait for the specified text to appear on the selected page. By default, hidden text is also matched. Set visible to true to wait until the matched text is visible. | `pageId`*: number; `text`*: string[]; `timeout`: integer; `visible`: boolean |

Categorias ligáveis (`--categoryX`): input, navigation, emulation, performance, network, debugging,
memory (padrão ligadas); network mocks, extensions, WebMCP, PWA, WebAuthn (desligadas). `--slim` expõe
só 3 ferramentas. `--autoConnect` conecta ao Chrome do usuário (≥144) pelo depurador remoto, e
`--redactNetworkHeaders`, `--blockedUrlPattern`, `--allowedUrlPattern` limitam o que o agente vê/faz.

### 1.5 O que cada ferramenta DEVOLVE (rodado em Chromium 158) **[PROVADO]**

| aspecto | Playwright MCP | chrome-devtools-mcp | Claude in Chrome |
|---|---|---|---|
| **URL × título** | todo retorno de página traz `### Page` com `- Page URL:` e `- Page Title:` em linhas **separadas**. Página sem `<title>`: a linha `Page Title` **some**; na lista de abas aparece `[](url)` (título vazio). Página 404: `Page Title: Error response`, `HTTP status: 404 File not found` | `list_pages` → `N: <título> (<url>) [selected]`. Página **sem `<title>`**: `2: http://127.0.0.1:18765/semtitulo.html` (a **URL no lugar do título**, sem parênteses — o formato muda). Página de erro: `127.0.0.1 (chrome-error://chromewebdata/)`. Nó raiz do snapshot: `RootWebArea "<título>" url="<url>"`, e **um por iframe** | NÃO VERIFICADO |
| **snapshot** | YAML de acessibilidade: `- button "Abrir alerta" [ref=e15] [cursor=pointer]`, `- link … : - /url: /outra.html`. `boxes:true` põe `[box=x,y,w,h]`. Nas ações (click, navigate) o snapshot vai para **arquivo** (`.playwright-mcp/page-…yml`) e a resposta só traz o link; só `browser_snapshot` devolve inline | texto: `uid=1_15 button "Abrir alerta"`, `url="…"` nos links, `value=`, `checked`, `selected`, `focused`, `expanded`. `verbose:true` põe todo o nó. `selector:` restringe | `read_page` → árvore com `ref_N` (formato exato NÃO VERIFICADO) |
| **ids de elemento** | `e<n>` no frame de topo, `f<k>e<n>` em iframe (`f1e3`). **O mapa ref→elemento é o do último snapshot**: tirar um snapshot parcial (`target:`) **invalida os refs dos outros nós** (`Ref e19 not found in the current page snapshot`); só um snapshot completo os restaura. O clique traduz o ref num locator (`getByRole('button',{name:'SPA push'})`) e **mostra o código rodado** | `uid=<snapshot>_<n>`; **o uid de um nó que já existia é reaproveitado** em snapshots seguintes (`1_30` continuou `1_30`; nó novo ganhou `3_0`) — estável entre chamadas | `ref_N`, estabilidade NÃO VERIFICADA |
| **iframes** | entra por padrão, mesma origem e outra origem (`f2e3`) e `srcdoc` (`f3e2`); o iframe de **outro site (OOPIF)** não foi testado nesta ferramenta | entra, com o `RootWebArea "<título do iframe>" url="…"` próprio, `Iframe "<title>"` como pai; `about:srcdoc` também | sem parâmetro de frame |
| **shadow DOM** | **aberto: aparece; fechado: NÃO aparece** (o botão do shadow fechado sumiu do snapshot; `e28` pulado) | **aberto e fechado aparecem** (`uid=1_35 button "Botão no shadow FECHADO"`) | NÃO VERIFICADO |
| **abas** | `browser_tabs list` → `- 0: (current) [<título>](<url>)`; título e URL atualizam ao vivo (SPA: URL `/rota-spa`, título `SPA mudou o título`, depois `Título tardio`). Popup/`_blank` abre aba nova **sem trocar a atual**; a resposta ganha `### Open tabs` | `list_pages` + bloco `## Opened pages` na resposta do clique que abriu a aba | `tabs_context_mcp` |
| **console** | `browser_console_messages level=info` → `[LOG] LOG-clique @ url:15`, `[WARNING]`, `[ERROR]`, e a exceção assíncrona com pilha; resumo `Console: 3 errors, 1 warnings` em toda resposta; entradas novas viram arquivo `.log#L3-L7` | `list_console_messages` com `msgid=`, tipo `[issue]`, `[verbose]`, `[error] Uncaught Error: exc-assincrona`; `includeStackTraces:true` dá `at onclick (index.html:15:175)` e a cadeia `--- setTimeout ---`; erros novos aparecem **no próprio retorno da ação** (`## Console errors during this call`) | `read_console_messages` com `pattern` |
| **rede** | `browser_network_requests` → lista numerada `4. [GET] url => [200] OK` (a numeração conta as estáticas ocultas); `browser_network_request index part` dá cabeçalhos/corpo | `list_network_requests` → `reqid=5 GET url [200]`; `get_network_request reqid` dá **cabeçalhos de pedido e resposta e o corpo** (`{"ok":true,"valor":42}`); retém só as últimas **3 navegações** (`--maxNavigationSaved`, até 25) | `read_network_requests` (esquema: `urlPattern`, `limit`, `clear`; auth `REDACTED`; se traz corpo/cabeçalhos: **NÃO VERIFICADO**, o esquema não tem parâmetro para isso) |
| **diálogo** | o `alert` vira `### Modal state` na resposta do clique; `browser_snapshot` **recusou** (`does not handle the modal state`) até `browser_handle_dialog {accept, promptText}` | idem: `The element was clicked and it opened a dialog.` + bloco `# Open dialog` em **toda** resposta seguinte; `handle_dialog` sem diálogo → `No open dialog found` | trava; usuário dispensa à mão (doc) |
| **esperar** | `browser_wait_for {text, textGone, time ≤30 s}` → `Waited for pronto-tardio` + `Page Title` já atualizado | `wait_for {text[] (qualquer), timeout, visible}`; o texto casa nome acessível **ou** texto do DOM, com distinção de maiúsculas | `computer wait ≤10 s` |
| **screenshot** | arquivo + link; `fullPage`, `target`, `type`, `scale css\|device` | `format`, `quality`, `uid`, `fullPage`, `filePath` | `computer screenshot`, `zoom`, `save_to_disk` |
| **navegação que falha** | `ERR_CONNECTION_REFUSED` vira **erro** da ferramenta com `Call log` | **não** é erro: `Unable to navigate…` e a aba vira `chrome-error://chromewebdata/` | — |

### 1.6 O que `chrome.debugger`/CDP e as APIs de extensão dão, medido **[PROVADO]**

Extensão MV3 de sonda no Chromium 158 (`saidas/cdp-t1.txt`, `cdp-t2.txt`, `cdp-t3.txt`):

| pergunta | resultado medido |
|---|---|
| página **sem `<title>`**: `chrome.tabs.query`, `Target.getTargets`, `document.title`, `Page.getNavigationHistory` | `tab.title = "127.0.0.1:18765/semtitulo.html"`, `Target.title` idem; **`document.title = ""`** e `navigationHistory.entries[].title = ""`. Só as duas últimas fontes dizem a verdade |
| `chrome.tabs.onUpdated` ao navegar | `{status:"loading",url:…}` já com `tab.title = "127.0.0.1:18765/index.html"` (o endereço como título); o título real chega depois, em evento **separado** `{title:"Painel Secreto — Relatório 2026"}` |
| SPA (`pushState` + `document.title=`) | ordem: `onUpdated{status:loading,url:/rota-spa}` (título **antigo**), `webNavigation.onHistoryStateUpdated`, `onUpdated{status:complete}`, e só então `onUpdated{title:"SPA mudou o título"}` |
| página de erro de rede | `chrome.tabs`: `title="127.0.0.1"`, `url="http://127.0.0.1:19999/"` (o endereço **pedido**); `chrome-devtools-mcp`: `chrome-error://chromewebdata/` |
| `about:blank` | `tab.title = "about:blank"` |
| frames | `webNavigation.getAllFrames` → `frameId` (0 = topo), `parentFrameId` (−1 no topo), `documentId`, `parentDocumentId`, `frameType` (`outermost_frame`/`sub_frame`), `processId`, `url` — **sem título**. `chrome.scripting.executeScript({allFrames:true})` devolve `href` e `document.title` **por frame** (incluindo `about:srcdoc`) |
| shadow DOM **fechado** no content script | `host.shadowRoot` = `null`, mas `chrome.dom.openOrClosedShadowRoot(host)` devolve `<button>Botão no shadow FECHADO</button>` |
| `chrome.debugger.attach({tabId},'1.3')` | ok; **2º attach do mesmo cliente** → `Another debugger is already attached to the tab with id: N`; `chrome://version` → `Cannot access a chrome:// URL`; um 2º cliente CDP (WebSocket do navegador) **conseguiu** anexar à mesma aba |
| `Accessibility.getFullAXTree` (frame de topo) | traz `button "Botão no shadow ABERTO"` **e `button "Botão no shadow FECHADO"`**; cada nó tem `backendDOMNodeId` (gancho para clicar); os 3 iframes aparecem só como `Iframe "<title do atributo>"` |
| `DOM.getDocument{depth:-1,pierce:true}` | traz `shadowRoots` com `shadowRootType` `open`, **`closed`** e `user-agent`, e `contentDocument` dos iframes de mesma origem e `srcdoc`. `DOM.getFlattenedDocument` (deprecado) devolveu **zero** `shadowRootType` — não use |
| `Accessibility.getFullAXTree{frameId}` de iframe de mesma origem | funciona sem sessão filha (`RootWebArea "Título do iframe"`, botão, campo) |
| iframe de **outro site** (`localhost` dentro de `127.0.0.1`) | `Page.getFrameTree` do topo **não o lista** como filho; `Target.setAutoAttach{autoAttach:true,flatten:true}` emite `Target.attachedToTarget` (`type:"iframe"`, `parentFrameId`) com `sessionId`; com `{tabId, sessionId}` o `getFullAXTree` e o `Runtime.evaluate` funcionam no OOPIF (`["http://localhost:18766/frame.html","Título do iframe"]`). **O `Target.title` desse iframe era a própria URL** (ainda carregando) |
| diálogo | `onEvent` recebe `Page.javascriptDialogOpening{type,message,url,frameId,hasBrowserHandler,defaultPrompt}`; `Page.handleJavaScriptDialog{accept}` ok |
| captura | `Page.getLayoutMetrics` (`cssContentSize` 765×675 contra `cssVisualViewport` 765×380) + `Page.captureScreenshot{clip, captureBeyondViewport:true}` ok |
| `debugger.getTargets()` | `{type, title, url, tabId, attached}` — título/URL de novo com o mesmo preenchimento |

Banner "…começou a depurar este navegador": **NÃO VERIFICADO** aqui (Chromium headless não o
desenha). A [documentação](https://developer.chrome.com/docs/extensions/reference/api/debugger) diz que
a barra aparece em todas as janelas do perfil enquanto houver sessão e que "Cancel" encerra a sessão
(`onDetach` com `canceled_by_user`).

## 2. Repositórios e extensões semelhantes

*Esta seção vem de leitura de fontes públicas feita por dois subagentes (README, código no GitHub/unpkg,
docs oficiais), **sem executar nada**. É **[DOC]**, não **[PROVADO]**; os pontos que dependem do que o
próprio Chromium faz foram provados na seção 1.6. O que eles não confirmaram na fonte continua marcado
NÃO VERIFICADO. BrowserMCP e browser-use foram reescritos: o que se lê hoje difere de blogs antigos.*

### 2.1 Arquitetura: quem age na página e como o servidor fala com a extensão

| projeto | camada que age na página | transporte servidor ↔ extensão | fonte |
|---|---|---|---|
| **Claude in Chrome** (Anthropic) | `chrome.debugger` (cliques, digitação, screenshots), `scripting` (texto), `tabs`, `tabGroups`, `webNavigation`, `downloads`, `alarms`… | **native messaging host** (`com.anthropic.claude_code_browser_extension.json`) + relé em nuvem `bridge.claudeusercontent.com`; exige a mesma conta/organização; o service worker ocioso derruba a conexão («Receiving end does not exist» → `/chrome` → Reconnect) | [code.claude.com/docs/en/chrome](https://code.claude.com/docs/en/chrome), [permissões](https://support.claude.com/en/articles/12902446-claude-in-chrome-permissions-guide) |
| **BrowserMCP** (atual) | `chrome.debugger` (relé fino) + Playwright num daemon | MCP stdio → daemon local por usuário → extensão em `127.0.0.1`, pareamento por código de 6 dígitos | [README](https://raw.githubusercontent.com/BrowserMCP/mcp/main/README.md) |
| **hangwin/mcp-chrome** | **híbrido**: content script (ref, seletor, clique por ref) + `chrome.debugger` (digitar, tecla, `Runtime.evaluate`, rede) | MCP por HTTP/SSE em `127.0.0.1:12306/mcp` ou stdio → native messaging → background | [README](https://raw.githubusercontent.com/hangwin/mcp-chrome/master/README.md), [ARCHITECTURE](https://raw.githubusercontent.com/hangwin/mcp-chrome/master/docs/ARCHITECTURE.md) |
| **Playwright MCP `--extension`** | `chrome.debugger` na aba escolhida; a lógica Playwright roda no servidor | relé WebSocket; NÃO VERIFICADO no repositório oficial (vem de DeepWiki) | [README](https://raw.githubusercontent.com/microsoft/playwright-mcp/main/README.md), [DeepWiki](https://deepwiki.com/microsoft/playwright-mcp/7.3-cdp-relay-and-connection-system) |
| **Playwriter** | `chrome.debugger`; código Playwright no servidor; uma ferramenta `execute` | WebSocket `localhost:19988` | [README](https://raw.githubusercontent.com/remorses/playwriter/main/README.md) |
| **browser-use 1.0** | CDP puro (sem Playwright); o modelo escreve Python num REPL | CLI/MCP (`browser_exec`) → CDP direto | [README](https://raw.githubusercontent.com/browser-use/browser-use/main/README.md) |
| **browser-use 0.x** | CDP + *watchdogs*; ações tipadas por índice | idem | [dom_watchdog.py](https://raw.githubusercontent.com/browser-use/browser-use/0.13.14/browser_use/browser/watchdogs/dom_watchdog.py) |
| **Stagehand v3** | CDP direto (Playwright removido); `act`/`observe`/`extract` | biblioteca no processo do usuário | [blog v3](https://browserbase.com/blog/stagehand-v3), [iframes](https://browserbase.com/blog/taming-iframes-a-stagehand-update) |
| **agent-browser** (Vercel) | CDP; CLI em Rust + daemon | CLI → daemon por sessão | [README](https://raw.githubusercontent.com/vercel-labs/agent-browser/main/README.md) |
| **Vimium / Surfingkeys** | content script puro (para humanos) | mensagens entre frames via background | [link_hints.js](https://raw.githubusercontent.com/philc/vimium/master/content_scripts/link_hints.js), [hints.js](https://raw.githubusercontent.com/brookhong/Surfingkeys/master/src/content_scripts/common/hints.js) |

Detalhes que valem copiar:

- **BrowserMCP** aplica política **na própria extensão**: nega à CDP vinda do daemon `Network.*Cookies`,
  `Network.clearBrowserCache`, `Network.loadNetworkResource`, `Target.*` e os domínios `Storage`,
  `IndexedDB`, `CacheStorage`, `DOMStorage`; bloqueia incógnito, páginas do navegador e tudo depois do
  **Stop** do usuário ([cdp-policy.ts](https://raw.githubusercontent.com/BrowserMCP/mcp/main/packages/extension-core/src/background/cdp-policy.ts)).
  `Input.*` entra numa fila por aba com timeout de 5 s; no estouro lê `document.visibilityState` e
  explica que o Chrome não aceita entrada em aba que não é renderizada
  ([debugger.ts](https://raw.githubusercontent.com/BrowserMCP/mcp/main/packages/extension-core/src/background/debugger.ts)).
  Trata o «Cancelar» do banner como `onDetach` e limpa banners órfãos após o service worker reiniciar.
- **mcp-chrome**: `CdpSessionManager` anexa/desanexa com **contagem de referências**, usa protocolo
  `1.3`, devolve `debugger_conflict` se o DevTools já está anexado e **cai para `chrome.scripting`**
  (mundo isolado) avisando ([cdp-session-manager.ts](https://raw.githubusercontent.com/hangwin/mcp-chrome/master/app/chrome-extension/utils/cdp-session-manager.ts)).
  O banner pisca em vez de ficar fixo, porque o anexo dura só a ação.
- **Playwright MCP e BrowserMCP** agrupam as abas do agente (`tabGroups`); Claude in Chrome também.

### 2.2 Ferramentas e parâmetros (resumo; o que cada projeto expõe)

| projeto | ferramentas / ações (parâmetros principais) |
|---|---|
| **BrowserMCP** | **uma** ferramenta `browser {commands: string}` (linhas, para no 1º erro): `goto/back/forward/reload`; `click <alvo> [--double --button --modifiers]`, `hover`, `drag`; `scroll down\|up [px] \| top\|bottom \| <alvo> [--in]`; `fill <alvo> "t" [--submit]`, `type [--submit --slowly --paste]`, `press`, `select`, `check/uncheck`; `upload`, `dialog accept\|dismiss`, `download <url\|alvo>` (busca com os cookies), `pdf`; `wait <ms>` \| `--text` \| `--gone` \| `--url <glob>` \| `<alvo> --timeout` (padrão 10 s); `tab list\|new\|select\|close`; `snapshot [alvo] [-i] [--depth N] [--max N\|all]`, `find "t"`, `get text\|value\|count\|attr\|url\|title`, `screenshot [--full]`, `eval`; `console [--errors]`, `requests [--static --filter]`, `request <id> [--body]`, `cdp <Domínio.método> [json]` (só com `--caps cdp`). **Alvo** = ref `e12`/`f1e3`, expressão estilo Playwright (`getByRole('button',{name:'Go'})`, `frameLocator`) ou CSS — as expressões são **parseadas, não executadas** (lista fixa de métodos) |
| **Playwright MCP** | as 25 da seção 1.3 (+20 por `--caps`) |
| **browser-use 0.13** | `navigate{url,new_tab}`, `go_back`, `search{query,engine}`, `click{index}` (ou coordenadas), `input{index,text,clear}`, `scroll{down,pages,index}`, `send_keys{keys}`, `find_text{text}` (rola até o texto), `wait`, `dropdown_options`, `select_dropdown`, `upload_file`, `switch{tab_id}`, `close{tab_id}`, `extract{query,extract_links,start_from_char,output_schema}` (LLM sobre o markdown), **`search_page{pattern,regex,case_sensitive,context_chars,css_scope,max_results}`** (grep sem LLM), **`find_elements{selector,attributes,max_results,include_text}`**, `screenshot`, `save_as_pdf`, `evaluate{code}`, `done` |
| **browser-use 1.0** | sem lista fixa: helpers Python `new_tab`, `goto_url`, `wait_for_load`, `list_tabs`, `switch_tab`, `mark_tab`, `release_tabs`, `click_at_xy`, `js`, `capture_screenshot`, `upload_file`, `cdp("Domínio.método", …, session_id=)`, `drain_events`, `solve_captcha`; estado `bu.state(max=3000)` (assinaturas completas NÃO VERIFICADO) |
| **Stagehand v3** | API: `act(instruction,{variables,timeout,model})`, `observe(instruction,{selector,…})` → `{selector:"xpath=…",description,method,arguments}`, `extract(instruction,schema,{selector})`. Agente: `act, ariaTree, click, clickAndHold, dragAndDrop, extract, fillForm, goto, keys, navback, screenshot, scroll{direction,percentage}, type, think, wait, search` (parâmetros de `type/keys/wait/goto` NÃO VERIFICADO) |
| **mcp-chrome** (27 ativas) | `get_windows_and_tabs`, `chrome_navigate{url,newWindow,tabId,windowId,background,width,height,refresh}` (`"back"`/`"forward"`), `chrome_close_tabs`, `chrome_switch_tab`, `chrome_read_page{filter:"interactive",depth,refId,tabId}`, `chrome_get_web_content{url,tabId,htmlContent,textContent,selector}`, `chrome_screenshot{name,selector,width,height,storeBase64,fullPage,savePng}`, `chrome_computer{action…, ref, coordinates, text, repeat, modifiers, region, timeout (máx 120 000), duration (máx 30)}`, `chrome_click_element{selector,selectorType:css\|xpath,ref,coordinates,waitForNavigation,timeout,frameId}`, `chrome_fill_or_select`, `chrome_keyboard{keys,delay}`, `chrome_javascript{code,timeoutMs=15000,maxOutputBytes=51200}`, `chrome_console{mode:snapshot\|buffer,pattern,onlyErrors,limit,maxMessages=100}`, `chrome_handle_dialog`, `chrome_upload_file{selector,filePath\|fileUrl\|base64Data}`, `chrome_handle_download{filenameContains,timeoutMs=60000}`, `chrome_network_request`, `chrome_network_capture{action:start\|stop,needResponseBody,inactivityTimeout,…}`, `chrome_history`, `chrome_bookmark_*`, `chrome_request_element_selection` (pede ao humano para clicar), `chrome_gif_recorder`, `performance_*` |
| **Playwriter / agent-browser** | `execute` (código Playwright com `context`, `state`, `snapshot`, `getCDPSession`) / CLI com `snapshot -i`, refs `@e1`, `frame`, `dialog`, `console`, `errors`, `network`, `cookies`, `storage`, `diff`, `trace` (parâmetros NÃO VERIFICADO) |

### 2.3 Como representam a página (e como separam URL, título e frame)

| projeto | formato | ids | URL / título / frame |
|---|---|---|---|
| Playwright MCP | YAML aria, `[ref=e3]` em todo nó | `eN`/`fNeM`, **únicos por snapshot**, válidos até a página mudar (`Ref … not found in the current page snapshot`) | linhas `Page URL`/`Page Title` (provado, 1.5); frame no prefixo do ref |
| BrowserMCP | `ariaSnapshotJSON mode:"ai"` filtrado localmente (`-i`: interativos, `cursor:pointer`, landmarks, headings) | `e12`/`f2e12`; quando a página principal navega o número do documento muda e o ref velho **falha** em vez de apontar outro | snapshot **sem** cabeçalho; `get url`/`get title` separados; `tab list` com id/título/URL |
| browser-use 1.0 | AX do Chrome em texto: `[state] {título} \| {url} \| loading: N`, `[id] role "nome" = "valor" estados`, `--- frame {url} ---` | `backendDOMNodeId`; `*` marca nó novo | título e URL **na mesma linha**; frame por separador |
| browser-use 0.13 | DOM filtrado, `[12]<button aria-label=Buscar />`, `*[15]` novo, `\|SHADOW(open\|closed)\|`, `\|IFRAME\|`, `\|scroll element\|`; filtra por ordem de pintura (some o coberto) e contenção de caixa 99 % | `backendNodeId` (contador de reserva se colidir), estável enquanto o nó existe | estado tem `url`, título (timeout 1 s, fallback `'Page'`) e abas (`tab_id` de 4 caracteres) |
| Stagehand v3 | AX híbrida `[0-123] role: nome` + elementos interativos do DOM + *piercing* de shadow, com mapa id → XPath absoluto | `ordinalDoFrame-backendNodeId` | `ariaTree` → `{success, content, pageUrl}`; **sem título** |
| mcp-chrome | `- role "rótulo" [ref=ref_N] (x=…,y=…) id=… href=…` | `ref_N` **estável por elemento** (`WeakRef` em `window.__claudeElementMap`), reaproveitado entre chamadas | **`read_page` não devolve nem URL nem título** (confirmado no código); só `get_windows_and_tabs` |
| Claude in Chrome | árvore de acessibilidade com `ref_N` | opaco, por aba (a geração é NÃO VERIFICADA) | sem parâmetro de frame; formato NÃO VERIFICADO |
| Vimium / Surfingkeys | *hints* visuais; rótulos curtos sem prefixo comum | — | heurística de «clicável» (onclick, role, jsaction, tabindex, `cursor:pointer`) e filtro por `elementFromPoint` no centro e 4 cantos |

Duas lições para o Jarvis: (1) o par `url`/`titulo` precisa estar **em toda resposta** (o mcp-chrome falha nisso) e
**separado** (o browser-use junta em uma linha, e o DevTools MCP põe a URL no lugar do título);
(2) `backendNodeId` como base do id é o consenso dos projetos CDP.

### 2.4 Abas, iframes, shadow DOM, esperas, diálogos, downloads, upload

- **Abas:** BrowserMCP abre aba própria em segundo plano e só fecha as que abriu; browser-use 1.0 tem
  dono de aba (`"you"`/`None`/`"taken"`) e `release_tabs()`; mcp-chrome age na aba ativa com `background`
  para não roubar o foco.
- **Iframes:** Playwright/BrowserMCP prefixam o ref (`f2e12`); Stagehand percorre todos os frames,
  inclusive OOPIF (limitação: se `DOM.getFrameOwner` falha num OOPIF o filho herda o prefixo do pai);
  browser-use 0.x faz mesma origem por `contentDocument` e **cross-origin só com
  `cross_origin_iframes=True`** (padrão falso, `max_iframes=100`, profundidade 5, ≥10×10 px); browser-use
  1.0 lê só frames do mesmo processo e clica **por coordenada** (o evento de mouse do CDP atravessa
  iframe/shadow/cross-origin); mcp-chrome não desce em iframe no `read_page` e usa `postMessage` com
  seletor composto `"frame |> interno"`.
- **Shadow DOM:** *open* — todos varrem; *closed* — só o CDP alcança (browser-use marca `|SHADOW(closed)|`,
  Stagehand diz suportar; **provado aqui**: `getFullAXTree`, `DOM.getDocument{pierce}` e o DevTools MCP
  veem o botão do shadow fechado, o Playwright MCP não, e o content script só com
  `chrome.dom.openOrClosedShadowRoot`). O BrowserMCP usa `chrome.dom` para alcançar shadow fechado de
  outras extensões ([frames.ts](https://raw.githubusercontent.com/BrowserMCP/mcp/main/packages/extension-core/src/frames.ts)).
- **Esperas:** Playwright `wait_for {time≤30 s,text,textGone}` (ação 5 s, navegação 60 s, *settle* 500 ms);
  BrowserMCP `wait --text|--gone|--url|<alvo> --timeout` (10 s) e, depois de cada ação, até 500 ms por
  início de navegação e 10 s pelo load; browser-use 1.0 espera a página «assentar» (teto 3 000 ms,
  ignora pedidos >1 500 ms); mcp-chrome `wait` com `appear` e `timeout` até 120 s. **Nenhum** MCP tem
  `esperar_rede_quieta` como ferramenta nomeada (só o browser-use por dentro e o `inactivityTimeout` da
  captura do mcp-chrome) — a proposta (4.3) o inclui.
- **Diálogos:** BrowserMCP guarda o **estado do diálogo aberto por aba** e limpa com
  `Page.javascriptDialogClosed` quando o usuário responde à mão; Playwright, DevTools e mcp-chrome têm
  `handle_dialog`; Claude in Chrome trava.
- **Downloads:** BrowserMCP `download` busca o arquivo pela rede **com os cookies da página** (não usa o
  gerenciador do Chrome); mcp-chrome espera pelo `chrome.downloads`.
- **Upload:** todos aceitam caminho(s); o browser-use em nuvem precisa de helper porque
  `DOM.setFileInputFiles` rejeita caminhos fora de downloads.

### 2.5 Limites artificiais deles e como contornam

| projeto | limites | contorno |
|---|---|---|
| BrowserMCP | leitura 10 000 car. (`--max all` → 75 000); resposta 80 000; 3 imagens; ação 15 s; load 10 s | a mensagem diz o que foi cortado e como pedir mais: `cut at N of M characters: --max all reads all of it, or narrow with find/target/--depth/-i`; logs mantêm o **fim** |
| Playwright MCP | espera 30 s; ação 5 s; navegação 60 s | `filename` grava a saída em arquivo; `depth`, `target`, `maxResults` |
| browser-use 1.0 | `state(max=3000)`: 80 % do começo e 20 % do fim + aviso `N lines cut here (bu.state(max=30000) or js(...))` | `max=`, `js(...)`; o fim fica porque o botão Done/Submit costuma ser a última linha |
| browser-use 0.13 | 100 iframes, profundidade 5, atributo 100, `find_elements` 50, `search_page` 25 | `start_from_char`, busca sem custo de LLM |
| Stagehand | `ariaTree` ~70 000 tokens com `[CONTENT TRUNCATED…]` | `selector`, `ignoreSelectors` |
| mcp-chrome | `MAX_NODES=4000`, profundidade 30, rótulo 100, `chrome_javascript` 51 200 bytes, console 100 | `depth`/`refId`; **o nó 4000 corta em silêncio** |
| Claude in Chrome | `read_page` 50 000 car., `find` 20 elementos, `read_console_messages`/`read_network_requests` 100, upload 10 MB, `computer wait` 10 s | `depth`, `ref_id`, `max_chars`, `limit`, `pattern`, `urlPattern` |

Regra que sai disso: **todo corte é anunciado e dá o caminho para ler o resto** (BrowserMCP,
browser-use, Stagehand acertam; mcp-chrome erra). A proposta (4.1, item 2) adota isso e vai além: por
padrão **nada** é cortado.

### 2.6 Detecção de automação, banner e content script × debugger

- O **banner «começou a depurar este navegador»** aparece sempre que `chrome.debugger` está anexado, em
  todas as janelas do perfil; «Cancel» encerra a sessão ([doc](https://developer.chrome.com/docs/extensions/reference/api/debugger)).
  O mcp-chrome o reduz a um piscar anexando só durante a ação; BrowserMCP/Playwriter/Playwright-ext.
  aceitam o banner fixo em troca de iframe cross-origin, shadow fechado e eventos confiáveis.
- **Stealth/`navigator.webdriver`:** nenhum dos projetos lidos documenta stealth. A afirmação de que
  `chrome.debugger` **não** liga `navigator.webdriver` (ao contrário de `--remote-debugging-port`) é NÃO
  VERIFICADA aqui.
- **Padrão que emerge:** content script para leitura barata e resolução de ref/seletor, `chrome.debugger`
  para entrada confiável (`Input.dispatchMouseEvent`/`insertText`), `Runtime.evaluate`, rede com corpo e
  OOPIF; os projetos novos foram a debugger puro.
- **Conflito:** `chrome.debugger` só aceita um cliente por aba (provado: «Another debugger is already
  attached»). mcp-chrome devolve `debugger_conflict`; BrowserMCP nomeia a extensão culpada (gerenciadores
  de senha seguram o anexo).
- **O que o Claude in Chrome faz diferente de todos:** relé em nuvem + native messaging, grupo de abas
  por sessão, permissão por site (manual / automático por classificador / sem aprovação) e **proibição
  de compras, criar conta e dados de cartão** mesmo com «sempre permitir». O nosso harness já tem
  política equivalente (ADR-0027).

## 3. Auditoria da nossa `extensao/` (leitura; versão da ponte 7, manifesto 0.3.0)

Arquivos: `background.js` (1 665 linhas), `content.js` (669), `indicador.js` (172), `social.js` e
`social-seletores.js` (redes sociais, fora deste estudo), `manifest.json`. Nada foi alterado.

### 3.1 Onde ela confunde título com endereço, e por quê

| # | arquivo:linha | o que faz | causa (provada na seção 1.6) |
|---|---|---|---|
| 1 | `background.js:107-117` `resumoDaAba` (`url: tab.url ?? ""`, `titulo: tab.title ?? ""`) | alimenta `tabs.list`, `tabs.current`, `tabs.navigate`, `tabs.open`, `tabs.show` | o navegador devolve `tab.title = "host/caminho"` (sem esquema) para página **sem `<title>`**, para a navegação **ainda carregando** e para a **página de erro** (`"127.0.0.1"`). O código só troca `undefined` por `""`; um título que **é** um endereço passa como título. O Jarvis recebe `titulo: "127.0.0.1:18765/semtitulo.html"` e não tem como saber que isso é preenchimento do navegador |
| 2 | `background.js:107-117` | `tab.url ?? ""` e **nenhum** `pendingUrl`/`status` | durante o carregamento `tab.url` pode ser a URL antiga ou vazia e a nova está em `pendingUrl` ([chrome.tabs](https://developer.chrome.com/docs/extensions/reference/api/tabs)). O resumo não diz se a aba está carregando, então o par `url`/`titulo` pode ser de momentos diferentes |
| 3 | `background.js:486-502` `conferido` | `aba: resumoDaAba(await tabs.get(tabId))` **e** `pagina: {url, titulo}` do content script, ao mesmo tempo | são **duas fontes** do mesmo par: `aba.url/titulo` (preenchimento do navegador) e `pagina.url/titulo` (`location.href`/`document.title`, `content.js:438-439,467-468,633`). Divergem sempre que a página não tem título ou o título muda depois (SPA: provado `url` antes do `title`). O consumidor escolhe uma ao acaso |
| 4 | `background.js:416-427` `vigiarNavegacao.ouvir` | só olha `mudanca.status` e `mudanca.url` (e só `https?:`) | **ignora `mudanca.title`**: o instante em que o título real chega nem é observado, então não há "espere o título" nem como saber se ele já assentou |
| 5 | `background.js:457-468` `estadoDaPagina` | tenta 8 × 250 ms pedir `estado` ao content script; se não responde, `pagina: null` | página de erro, `about:`, PDF, aba `file:` e qualquer página onde o content script não roda dão `pagina: null` — e só sobra `aba.titulo` (o preenchimento). Não há `document.title` obtido por `scripting`/CDP como segunda via |
| 6 | `content.js:633` `estado` e `content.js:467-468` `leitura` | `document.title` é lido **a cada chamada**, no instante dela (`content.js:468` em `leitura`, `:633` em `estado`); não há observação de mudança | num SPA a URL muda antes do título (provado, 1.6): uma leitura nesse intervalo devolve URL nova com título antigo; e o `estado` pós-navegação é pedido logo após o `complete` |
| 7 | `background.js:1076-1079` `tabs.active` | devolve `aba` (resumo) **e** `pagina` (`ler`) juntos | idem 3 |

Não há, no `extensao/`, nenhum ponto que **concatene** título e URL; o defeito é de **semântica**: os
dois campos têm o mesmo nome do que o navegador chama de título, e o navegador usa o endereço quando
não tem título. Falta o campo "de onde veio o título" e o contrato de "nulo quando não há".

### 3.2 Comandos e parâmetros que existem (`executarSemControle`, `background.js:1047-1141`)

| método | parâmetros que o código lê | devolve |
|---|---|---|
| `ponte.versao` | — | versão da ponte (7), manifesto, `permissoes.{debugger,scripting}` |
| `windows.focused` | — | janela em foco e contagem de janelas |
| `tabs.list` | — | `abas[]` = `{id, janelaId, ativa, url, titulo, janelaDoJarvis, ultimoAcesso}` |
| `tabs.current` | `tabId?` | `{aba}` (a ativa da janela do dono se sem `tabId`) |
| `tabs.open` | `url` (http/https), `fundo`, `modo`, `controle` | `{aba, comecou, carregou, pagina, janela, visivel, reutilizada}` |
| `tabs.navigate` | `url` (http/https), `tabId?`, `controle` | idem |
| `tabs.show`, `tabs.close` | `tabId` | `{aba, janela, visivel}` / ok |
| `page.read` | `tabId?` | `{url, titulo, textoVisivel, links[], datas[]}` |
| `page.map` | `tabId?` | `{instantaneo, url, titulo, dpr, viewport, rolagem, total, elementos[], scripts[]}`; cada elemento: `ref, papel, rotulo, tag, tipo, nome, href, seletor, caixa, naTela, desabilitado, marcado, expandido, campo, campoDeBusca, manipuladores, chama, scripts` |
| `page.inspect` | `alvo` (texto/rótulo) ou `ref` | tag, texto, campo/sensível, formulário, destino do link, `centro` |
| `page.click` | `alvo` ou `ref` | dados do elemento |
| `page.type` | `alvo`/`ref`, `texto` (≤10 000), `limpar` | `{digitado, …}` |
| `page.act` | `alvo`/`ref`, `acao` ∈ {clicar, focar, passar_o_mouse, tecla, enviar, selecionar}, `tecla` ∈ {Enter, Escape, Tab, ArrowDown, ArrowUp} | — |
| `page.scroll` | `pixels` (±2 000) | `{deslocamento, y}` |
| `page.capture` | `tabId?` | `{imagem (JPEG q60 do viewport), mapa}` |
| `page.readUrl` | `url`, `modo` | abre aba de fundo, lê, fecha |
| `page.console`, `page.network` | `tabId?` | últimos ≤200 logs / ≤200 pedidos (só `metodo, url, status, tipo`), anexando o `chrome.debugger` **na primeira chamada** |
| `page.eval` | `codigo`, `mundo` ∈ {isolado, principal} | `{valor (≤10 000 car.), mundo, cdp, recuo?, erro?}`; sem CDP cai em `chrome.scripting` |
| `page.gesture` | `gesto` ∈ {clicar, digitar, arrastar, rolar}, `alvo`/`ref`, `texto`, `pixels` | gesto físico por CDP (`Input.*`, `isTrusted:true`) |
| `controle.soltar/manter/parar/estado`, `social.*` | concessão do objetivo etc. | fora deste estudo |

### 3.3 Limites impostos (todos medidos no código)

| limite | valor | onde | efeito |
|---|---|---|---|
| alvos resolvíveis por texto/rótulo/ref | **80** | `content.js:6,476,526,577,593` (`.slice(0, LIMITE_ALVOS)`) | em página com >80 botões/links/campos, `alvo:"Comprar"` devolve `alvo_ausente` para quem está depois do 80º **mesmo estando visível**; é um defeito, não uma política |
| elementos no mapa | 120 (na tela primeiro) | `content.js:8,400` | o resto fica invisível ao modelo (`total` diz quantos eram, mas não dá para paginar) |
| links na leitura | 300; datas 300 | `content.js:5,453,464` | idem |
| texto visível | 12 000 caracteres | `content.js:4,469` | artigo longo é cortado sem aviso (não há `truncado`) |
| texto de elemento / rótulo / href | 500 / 120 / 300–2 048 | `content.js:109,198,406,125` | — |
| scripts da página no mapa | 30 (160 car. de resumo, 200 000 lidos) | `content.js:9,359-374` | — |
| digitação | 10 000 caracteres | `content.js:7,590` | — |
| rolagem | ±2 000 px por chamada | `content.js:620` | lista virtual/infinita exige muitas chamadas |
| mapas guardados | 3 instantâneos | `content.js:10` | ref de 4 mapas atrás → `ref_expirada` |
| console / rede | 200 / 200, só do anexo em diante | `background.js:734-735,815-830` | o anexo é **preguiçoso** (primeira chamada de `page.console`): tudo o que a página logou/pediu **antes** se perdeu; um erro de carga nunca é visto |
| rede: campos | só `metodo, url, status, tipo` | `background.js:786-800` | sem cabeçalhos, sem corpo, sem falha (`loadingFailed`), sem tempo, sem `requestId` devolvido, sem redirecionamento |
| console: campos | `nivel, texto (≤2 000), origem, hora` | `background.js:757-783` | sem pilha, sem URL/linha, objetos só como `description` |
| `eval` | prazo 5 s; valor 10 000 car.; só `JSON.stringify` | `background.js:736,864-877,930-937` | objeto grande é cortado no meio do JSON |
| carregar página | `ESPERA_DA_PAGINA_MS` 15 s; navegação 12 s (começo 4 s); `estado` 8×250 ms; conteúdo 10×300 ms | `background.js:21-31` | página lenta devolve `pagina_lenta`/`carregou:false` |
| captura | JPEG q60, **só o viewport**, ≤6 MB, só aba ativa (Chromium) | `background.js:20,24,585-628` | não há página inteira, recorte, elemento, nem aba de fundo no Chromium (`aba_escondida`) |
| URLs navegáveis | só `http:`/`https:`, ≤2 048, sem credencial | `background.js:88-105` | `about:blank`, `file:`, `data:`, `chrome:` recusados; ok como política, mas sem `back/forward/reload` |
| controle | solta sozinho em 30 s sem `controle.manter` (`OCIOSO_DO_CONTROLE_MS`) | `background.js:58` | — |
| envio no WhatsApp (redes sociais) | o depurador anexado só durante o envio, **sem ligar domínio**, e solto em 120 s (`PRAZO_DO_ENVIO_MS`) | `background.js:1308-1314` | não é limite das ferramentas de depuração; é a regra do ADR-0060 (ver E1/E17) |
| memória do fundo | `cdpPorAba` é um `Map` em memória do service worker | `background.js:738` | o MV3 encerra o service worker ocioso (30 s sem evento; mantido vivo enquanto o `connectNative` está aberto, [doc](https://developer.chrome.com/docs/extensions/develop/concepts/service-workers/lifecycle)); ao reiniciar, os buffers de console/rede somem e a aba continua anexada |

### 3.4 O que falta frente ao Claude in Chrome, ao DevTools e ao Playwright

| capacidade | Claude in Chrome | DevTools MCP | Playwright MCP | nossa extensão |
|---|---|---|---|---|
| URL e título como campos separados e confiáveis | parcial (NÃO VERIFICADO) | sim, mas título=URL sem `<title>` | sim; omite o título ausente | **não** (3.1) |
| iframes (mesma origem, outra origem, OOPIF) | sem parâmetro de frame | sim | sim (OOPIF não testado) | **não**: `all_frames:false` e `querySelectorAll` só no topo |
| shadow DOM aberto | NÃO VERIFICADO | sim | sim | **não** (`querySelectorAll` não atravessa) |
| shadow DOM **fechado** | NÃO VERIFICADO | **sim** | **não** | **não**; seria possível com `chrome.dom.openOrClosedShadowRoot` ou CDP |
| árvore de acessibilidade real do navegador | sim (`read_page`) | sim | sim (aria snapshot) | **não**: heurística própria (`papelDe`, `rotuloDe`, `INTERATIVOS`) |
| ids de elemento estáveis entre chamadas | ref por snapshot | uid reaproveitado | ref do último snapshot | ref `<mapa>.<n>`, 3 mapas |
| seletor CSS/role+nome | por `find` em linguagem natural | `selector` no snapshot | `target` aceita seletor | **não existe** (a ADR-0027, regra 1, proibia; o dono a revogou, ver abaixo) |
| esperar texto/condição | `computer wait ≤10 s` | `wait_for` | `browser_wait_for` | **não existe** |
| diálogos JS | trava | `handle_dialog` | `browser_handle_dialog` | **não** (um `alert` congela a aba; o `Page.javascriptDialogOpening` nem é ouvido) |
| console | `read_console_messages` | com pilha, `msgid`, persistência de 3 navegações | nível, arquivo, `all` | 200 msgs, anexo tardio, sem pilha |
| rede com corpo e cabeçalhos | NÃO VERIFICADO (o esquema só filtra por `urlPattern`) | sim | sim | **não** |
| captura de página inteira / de elemento | viewport + `zoom` | `fullPage`, `uid` | `fullPage`, `target` | só viewport |
| back / forward / reload | `navigate` | `navigate_page` | `browser_navigate_back` | **não** |
| popups / abas novas abertas pela página | grupo de abas | `## Opened pages` | `### Open tabs` | **não avisa** |
| hover, arrastar, teclas, upload, select | sim | sim | sim | hover e tecla por evento sintético; arrastar fixo (+60 px); **sem upload** |
| emulação (rede offline, viewport, UA, tema) | `resize_window` | `emulate` | `browser_emulate_media`, `resize` | **não** |
| downloads | sim (permissão) | — | — | **não** (`downloads` não está no manifesto) |
| cookies/armazenamento | — | — | `storage-state` | **não** |
| tabelas/virtual list/rolar até achar | — | — | — | rolagem ±2 000 px, sem "rolar até o texto" |
| agrupar/identificar as abas do agente | `tabGroups` | — | `isolatedContext` | só a faixa e o selo «IA» |

**Honestidade sobre o que é desenho e o que é defeito.** A ausência de seletor CSS/coordenada vinha da
regra 1 da ADR-0027 (`alvo` = referência ao mapa, «nunca seletor CSS nem coordenada inventada»).
**Decisão do dono para o novo harness (2026-12-09, repassada pelo orquestrador): essa proibição NÃO
continua** — sem limites, o modelo escolhe como usar as ferramentas. A proposta (4.3) trata
`seletor_css`, `xpath` e `x`+`y` como parâmetros normais; o `ref` continua o caminho **preferido**
porque é o mais estável. O que continua valendo é a confirmação por risco de senha/cartão/envio, que é
do harness e não deste estudo. Os limites de 80/120/300/12 000, o anexo preguiçoso do CDP, o título
cru, a ausência de `wait`/diálogo e de iframe/shadow são **defeitos de implementação** que a queixa
do dono descreve («limites, depuração incompleta, falta parâmetros»).

## 4. Proposta: as ferramentas MCP de navegador do novo Jarvis e o que a extensão muda

### 4.1 Princípios (cada um nasce de um defeito provado)

1. **`url` e `titulo` são campos distintos, sempre juntos, sempre de fonte conhecida.** Todo retorno
   de ferramenta que toca uma página traz o mesmo objeto `pagina` (4.2). `titulo` vem de
   `document.title` (via CDP `Runtime.evaluate` ou `chrome.scripting`) — **nunca** de `tab.title`
   nem de `Target.title` — e é **`null`** quando a página não tem `<title>`; a URL nunca ocupa o
   lugar dele. `url` vem de `location.href` do frame (ou `Page.frameNavigated`/`navigatedWithinDocument`).
   Quando a aba está navegando, `url` é a atual **e** `url_pendente` é a destino.
   Playwright MCP já separa as linhas; o DevTools MCP erra ao pôr a URL no lugar do título; o `tab.title`
   do Chrome erra do mesmo jeito (provado, 1.6).
2. **Sem limite artificial de conteúdo.** Nenhuma ferramenta corta texto, lista ou árvore sem dizer:
   todo retorno que pode crescer aceita `limite`/`cursor` **opcionais** e devolve `total`,
   `devolvidos`, `proximo_cursor`. O padrão é **tudo**. Se o transporte tiver teto (o Native Messaging
   aceita só **1 MB** do host para a extensão, e relatos recentes falam em 64 MB no sentido contrário —
   [doc](https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging) e
   [thread](https://groups.google.com/a/chromium.org/g/chromium-extensions/c/K2sP5eoMdBk); NÃO
   VERIFICADO qual vale hoje), a extensão **fatia em quadros** e o host remonta; o que for grande demais
   para o contexto do modelo vai para **arquivo** (`salvar_em`) e a resposta devolve o caminho e o
   tamanho. Quem decide cortar é o harness e fica visível (`truncado:true` + o porquê).
3. **Refs estáveis e únicos.** `ref` = `<documento>.<backendNodeId>` do CDP (por frame). O mesmo nó
   mantém o mesmo ref entre snapshots (como o `uid` do DevTools); ref de nó que saiu do DOM volta
   `ref_obsoleta` **com o texto/papel do que era**, para o agente refazer a busca. Snapshot parcial
   **não** invalida os outros (falha provada do Playwright).
4. **Frames, shadow DOM e OOPIF são normais.** O snapshot cobre todos por padrão e cada nó diz de que
   `frame` é; `frame` também é parâmetro de leitura/ação.
5. **Anexo e gravação desde o início.** Ao conceder o controle de uma aba, a extensão anexa o CDP e
   liga `Runtime`, `Log`, `Network`, `Page`, `Target.setAutoAttach` **de imediato**; console e rede são
   gravados desde ali (anel por aba com tamanho configurável, padrão ilimitado no processo do host, que
   é quem guarda — o service worker MV3 não pode ser o dono dos buffers). **Exceção, opção do dono:
   abas de redes sociais** (as do `manifest.json`: WhatsApp, Instagram, Facebook, TikTok, Discord) —
   ver E1 e E17 e o risco de detecção/banimento.
6. **Esperas e diálogos são parte do contrato, não improviso do modelo.** Toda ação devolve o que
   aconteceu por causa dela (navegou? abriu aba? abriu diálogo?) e existe `esperar`.
7. **Sem proibição de forma.** Seletor CSS, XPath e coordenada são parâmetros normais (decisão do
   dono, 2026-12-09; revoga a regra 1 da ADR-0027); `ref` é o caminho preferido por ser estável. A
   confirmação por risco (senha, cartão, banco, envio de formulário) e o «Jarvis no controle»/PARAR
   continuam do harness e da faixa.

### 4.2 O objeto que toda resposta de página carrega

```json
{
  "pagina": {
    "aba": 123,
    "janela": 4,
    "frame": "principal",
    "documento": "A1B2…",
    "url": "http://127.0.0.1:18765/rota-spa",
    "url_pendente": null,
    "titulo": "SPA mudou o título",
    "titulo_origem": "document.title",
    "status": "complete",
    "http_status": 200,
    "erro_de_rede": null,
    "navegacao": 17,
    "indice_no_historico": 4,
    "dialogo_aberto": null,
    "abas_novas": []
  }
}
```

- `titulo` é `null` (com `titulo_origem: "ausente"`) quando `document.title === ""`.
- Página de erro do navegador: `url` = a pedida, `erro_de_rede: "net::ERR_CONNECTION_REFUSED"`,
  `titulo: null`; **não** `chrome-error://`.
- `navegacao` é um contador que sobe a cada documento novo ou a cada mudança de URL no mesmo
  documento; é o que `esperar` e o ref usam para saber se a página trocou.
- `abas_novas` lista `{aba, url, titulo, aberta_por}` das abas que esta ação abriu (popup, `_blank`).
- `dialogo_aberto` lista `{tipo, mensagem, padrao}` — se não for `null`, as ações recusam até
  `dialogo`.

### 4.3 O conjunto de ferramentas (nome → parâmetros → retorno)

Convenções: `aba` omitido = a aba de trabalho do objetivo; `*` obrigatório; todo retorno de ferramenta
"de página" inclui `pagina` (4.2). Nomes em português, sem prefixo de produto; o servidor MCP os expõe
como `navegador_*`.

**Abas e janelas**

| ferramenta | parâmetros | retorno |
|---|---|---|
| `abas` | `janela`, `incluir_frames` (bool) | `abas[]`: `{aba, janela, indice, ativa, controlada, grupo, status, url, url_pendente, titulo, titulo_origem, descartada, audivel, aberta_por, ultimo_acesso}` e, com `incluir_frames`, `frames[]` |
| `abrir_aba` | `url*`, `fundo` (padrão `true`), `janela`, `esperar` (`"commit"`\|`"dom"`\|`"load"`\|`"quieta"`; padrão `"load"`), `prazo_ms` | `pagina`, `reutilizada`, `visivel` |
| `fechar_aba` | `aba*` | ok |
| `trazer_aba` | `aba*`, `focar` (bool) | `pagina`, `visivel` |
| `navegar` | `aba`, `destino*`: URL \| `"voltar"` \| `"avancar"` \| `"recarregar"`, `ignorar_cache`, `esperar`, `prazo_ms` | `pagina`, `cadeia_de_redirecionamento[]`, `http_status`, `erro_de_rede` |
| `historico` | `aba` | `entradas[]`: `{indice, url, titulo, tipo_de_transicao}` (de `Page.getNavigationHistory`) |
| `frames` | `aba` | árvore `{frame, pai, url, titulo, origem, nome, outro_site (bool)}` — fecha o buraco do `Page.getFrameTree` que não lista OOPIF |

**Ler a página**

| ferramenta | parâmetros | retorno |
|---|---|---|
| `snapshot` | `aba`, `frame` (`"todos"` padrão \| id), `a_partir_de` (ref), `incluir`: [`caixas`,`ocultos`,`valores`,`estilo`], `profundidade`, `formato` (`"arvore"` padrão \| `"json"`), `salvar_em` | `pagina`, `frames[]` (cada um com seu `url`/`titulo`), `arvore` (papel, nome, valor, estados, `ref`, `frame`, `caixa`), `total_de_nos`, `id_do_snapshot`. Fonte: `Accessibility.getFullAXTree` por sessão (topo + OOPIF) + `DOM.getDocument{pierce:true}` para o que a árvore ignora; shadow **fechado** incluído |
| `achar` | `aba`, `texto` \| `regex` \| `papel`+`nome` \| `seletor_css` \| `xpath`, `frame`, `so_visiveis`, `limite` (opcional), `cursor` | `achados[]`: `{ref, papel, nome, texto, frame, caixa, no_viewport}`, `total` |
| `ler_texto` | `aba`, `ref`, `frame`, `formato`: `"texto"`\|`"markdown"`\|`"html"`, `so_visivel`, `salvar_em` | `pagina`, `texto`, `total_de_caracteres` (sem corte; arquivo se grande) |
| `ler_links` / `ler_tabelas` | `aba`, `ref`, `frame`, `cursor` | linhas completas, com `href` resolvido e `data` de `<time>` |
| `captura` | `aba`, `ref`, `frame`, `pagina_inteira`, `recorte`:{x,y,largura,altura}, `formato`, `qualidade`, `escala`, `salvar_em` | imagem ou caminho; **página inteira** com `Page.captureScreenshot{captureBeyondViewport}`, funciona em aba de fundo |
| `avaliar` | `aba`, `expressao*`, `frame`, `mundo`: `"isolado"`\|`"principal"`, `argumentos_ref[]`, `esperar_promessa` (padrão `true`), `prazo_ms` (padrão 30 000), `salvar_em` | `valor` (estrutura, não texto; `valor_serializado` se não houver), `tipo`, `excecao`:{texto, pilha}. Resultado grande → arquivo |

**Agir**

| ferramenta | parâmetros | retorno |
|---|---|---|
| `clicar` | `aba`, `ref` (preferido: estável) \| `texto` \| `papel`+`nome` \| `seletor_css` \| `xpath` \| `x`+`y`, `frame`, `botao`, `cliques`, `modificadores[]`, `confiavel` (padrão `true`: `Input.dispatchMouseEvent`), `rolar_ate_ver` (padrão `true`), `esperar_depois` (condição de `esperar`) | `pagina`, `efeitos`:{navegou, abas_novas[], dialogo, download, mudou_o_dom (bool)}, `alvo`:{ref, papel, nome, centro} |
| `digitar` | `aba`, `ref*`, `texto*`, `limpar`, `enviar` (Enter), `modo`: `"inserir"` (`Input.insertText`) \| `"teclas"` (`dispatchKeyEvent` com `atraso_ms`) | `pagina`, `valor_final` (exceto campo sensível) |
| `tecla` | `aba`, `teclas*` (`"Control+A"`, `"Enter"`…), `ref`, `repetir` | `pagina`, `efeitos` |
| `preencher` | `aba`, `campos*`: `[{ref, valor \| marcado \| opcao}]` | por campo `{ref, ok, valor_final}`; `select` por valor **ou** rótulo |
| `selecionar` | `aba`, `ref*`, `valores[]` | idem |
| `passar_mouse` | `aba`, `ref` \| `x`+`y` | `pagina`, `efeitos` |
| `arrastar` | `aba`, `de`:{ref\|x,y}, `para`:{ref\|x,y}, `passos` | `pagina`, `efeitos` |
| `rolar` | `aba`, `ref` (o contêiner), `para`: `"topo"`\|`"fim"`\|ref, `dx`, `dy`, `ate_aparecer`:{`texto`\|`regex`\|`ref`, `passo_px`, `max_passos`} | `pagina`, `posicao`, `achou` — **resolve lista virtual** rolando o contêiner até o texto surgir |
| `enviar_arquivo` | `aba`, `ref*`, `caminhos*[]` | ok (a política de arquivo é do harness) |
| `dialogo` | `aba`, `acao*`: `"aceitar"`\|`"recusar"`\|`"estado"`, `texto` (prompt), `politica` (`"perguntar"` padrão \| `"aceitar_sempre"` \| `"recusar_sempre"` — aplica a diálogos futuros da aba) | o diálogo tratado; vem de `Page.javascriptDialogOpening`/`handleJavaScriptDialog` |

**Esperar**

| ferramenta | parâmetros | retorno |
|---|---|---|
| `esperar` | `aba`, `ate*`: lista de condições (basta uma): `{texto}`, `{texto_some}`, `{ref_visivel}`, `{ref_some}`, `{url_casa: regex}`, `{titulo_casa: regex}`, `{navegacao_maior_que: n}`, `{carregado: "dom"\|"load"\|"quieta"}`, `{rede_quieta_ms}`, `{dialogo}`, `{download}`, `{aba_nova}`, `{expressao}`; `prazo_ms` (padrão 30 000, **sem máximo fixo**), `frame` | `quem_ganhou` (qual condição), `esperou_ms`, `pagina`. Em vez de ficar sondando de fora, a extensão assina os eventos (`Page.*`, `Network.*`, `webNavigation`, `MutationObserver`) e responde no instante |

**Depurar**

| ferramenta | parâmetros | retorno |
|---|---|---|
| `console` | `aba`, `desde` (cursor), `niveis[]`, `padrao` (regex), `frame`, `incluir_pilha` (padrão `true`), `limite` (opcional), `limpar` | `mensagens[]`: `{id, nivel, texto, argumentos (estrutura), url, linha, coluna, pilha[], frame, hora}`, `proximo_cursor`. Inclui `Runtime.exceptionThrown`, `Log.entryAdded` (erros de carga, CSP, rede) e `issue` |
| `rede` | `aba`, `desde`, `filtro`:{url (regex), metodos[], status[], tipos[], frame}, `incluir_estaticos`, `limite` (opcional) | `pedidos[]`: `{id, metodo, url, status, tipo, iniciador, frame, ms, tamanho, de_cache, falha (loadingFailed.errorText/bloqueio/CORS), redirecionado_de}`, `proximo_cursor` |
| `pedido` | `aba`, `id*`, `parte`: `"cabecalhos_do_pedido"`\|`"corpo_do_pedido"`\|`"cabecalhos_da_resposta"`\|`"corpo_da_resposta"`\|`"tudo"`, `salvar_em` | partes pedidas; corpo por `Network.getResponseBody`, **pedido na hora** (o corpo se perde após navegação cross-process: a extensão o guarda em `loadingFinished` quando o chamador marcou `guardar_corpos:true` em `rede`) |
| `emular` | `aba`, `offline`, `rede` (`"3g"`…), `viewport`:{largura,altura,escala,movel}, `user_agent`, `tema`, `geolocalizacao`, `fuso`, `idioma`, `cpu` | estado atual da emulação (`Emulation.*`) |
| `estado_do_navegador` | `aba` | o que a extensão **sabe**: anexada?, sessões filhas (OOPIF), quem está anexado, eventos perdidos, tamanho dos buffers, `controle` — é a "depuração da depuração" |
| `eventos` | `desde` (cursor), `tipos[]` | fluxo de eventos do navegador: `aba_criada`, `aba_fechada`, `navegou`, `titulo_mudou`, `dialogo`, `download`, `anexo_perdido (motivo: "canceled_by_user")`, `parado_pelo_dono` |

**Controle** (já existe): `controle.soltar`, `controle.manter`, `controle.parar` e o evento `parar` ficam
como no README; entram como ferramentas só as que o harness expõe (`parar`).

### 4.4 O que a extensão precisa mudar

| # | mudança | por quê / referência |
|---|---|---|
| E1 | **Anexar o CDP ao conceder o controle** (e desanexar ao soltar), não na primeira chamada de console. `Target.setAutoAttach{autoAttach:true, flatten:true}` e repetir em cada filho (o auto-attach não é recursivo, [doc](https://developer.chrome.com/docs/extensions/reference/api/debugger)) | console/rede completos; OOPIF; diálogo. **Exceção: abas de redes sociais (E17)** |
| E2 | **Buffers no host nativo, não no service worker**: a extensão só repassa eventos CDP ao host por `connectNative` (que mantém o SW vivo); o host guarda anel por aba, com cursor | o SW é encerrado e perderia tudo (3.3) |
| E3 | **Trocar `tab.title` por `document.title`** (`Runtime.evaluate` no frame, ou `scripting.executeScript`), com `titulo:null` quando `""`; devolver `url_pendente` (`tab.pendingUrl`) e `status`; assinar `tabs.onUpdated{title}`, `webNavigation.onHistoryStateUpdated` e `Page.frameNavigated`/`navigatedWithinDocument` para atualizar o par `url`/`titulo` junto e subir `navegacao` | 3.1 e 1.6 |
| E4 | **Snapshot pelo CDP** (`Accessibility.getFullAXTree` + `DOM.getDocument{pierce:true}`), refs por `backendNodeId`, uma árvore por sessão (topo e cada OOPIF); manter o `content.js` só para a faixa «Jarvis no controle» e para os dados de risco que o harness já usa (`formularioSensivel`, `metodoDoFormulario`, `destinoDoLink`), agora calculados também por CDP (`DOM.describeNode`) | 3.4 (iframe/shadow) |
| E5 | **Apagar os `LIMITE_*`** (`content.js:4-9`, `background.js:734-735`, 12 000/300/80/120/200) e a `.slice(0, LIMITE_ALVOS)` que faz alvo sumir; paginação com cursor e `salvar_em` | 3.3 |
| E6 | **Ouvir `Page.javascriptDialogOpening`** e expor `dialogo`; **política padrão**: recusar (`beforeunload` aceitar) com aviso, para a aba não congelar | 3.4 |
| E7 | **Rede completa**: `Network.enable{maxPostDataSize, maxResourceBufferSize}`, guardar `requestWillBeSentExtraInfo`, `responseReceived`, `loadingFinished`, `loadingFailed`, `redirectResponse`; corpo sob demanda e, se pedido, no `loadingFinished` | `pedido` |
| E8 | **Esperas por evento** (`esperar`): `Page.lifecycleEvent`, `Network` (quieta por N ms), `Page.frameNavigated`, `MutationObserver` num mundo isolado, `Target.targetCreated` | 4.3 |
| E9 | **Aba nova/popup visível**: `webNavigation.onCreatedNavigationTarget` + `Target.attachedToTarget` do `window.open` → `abas_novas` na ação que a causou; o controle (faixa, PARAR) vale para elas | provado: popup abre sem trocar a atual |
| E10 | **`navegar` com voltar/avançar/recarregar**, `about:blank` e `file:` só mediante a política do harness; `Page.getNavigationHistory` | 3.2 |
| E11 | **Captura**: `Page.captureScreenshot` com `clip`/`captureBeyondViewport`, em aba de fundo, no Chromium (hoje `aba_escondida`) | 3.3 |
| E12 | **Permissões**: `webNavigation` (frames e SPA), `downloads` se houver `download`; `tabGroups` para agrupar as abas do agente como o Claude in Chrome faz. Manter `debugger`, `scripting`, `tabs`, `nativeMessaging` | manifesto atual só tem 5 |
| E13 | **`all_frames:true`, `match_about_blank`, `match_origin_as_fallback`** no `indicador.js` (a faixa) para que o PARAR também apareça em iframe de tela cheia; o `content.js` de leitura deixa de existir | [doc](https://developer.chrome.com/docs/extensions/develop/concepts/content-scripts) |
| E14 | **Firefox**: não tem `chrome.debugger`. Decidir se o novo Jarvis suporta só Chromium/Brave (o dono usa Brave). Se sim, remover o recuo `avaliarPorScripting` e o ramo Firefox | `background.js:741-745` |
| E15 | **Detecção**: `chrome.debugger` mostra a faixa «começou a depurar este navegador» e não dá para suprimi-la em extensão comum ([doc](https://developer.chrome.com/docs/extensions/reference/api/debugger)); o `navigator.webdriver` **não** é ligado por `chrome.debugger` (diferente de `--remote-debugging-port`; NÃO VERIFICADO aqui). Se a faixa for inaceitável, a alternativa é `chrome.scripting` + `captureVisibleTab` (sem banner), sem clique confiável, sem diálogo, sem rede/console retroativos | 5 |
| E16 | **Contrato versionado**: `ponte.versao` sobe para 8 e devolve a lista de ferramentas e capacidades (`cdp`, `oopif`, `shadow_fechado`, `dialogo`) em vez de o harness adivinhar | `background.js:1016-1027` |
| E17 | **Abas de redes sociais: opção do dono, padrão conservador.** Hoje (ADR-0060 e `docs/redes-sociais-riscos.md` §2 e §4; `background.js:1308-1314`) o depurador só anexa **durante o envio** e **sem ligar domínio nenhum**, porque `Runtime.enable`/`Network.enable`/`Log.enable` são sinais que a página consegue perceber, e a página também percebe o próprio anexo. Proposta: uma chave por rede (ou global) `depuracao_em_rede_social`: **`conservador` (padrão)** — nas abas de WhatsApp/Instagram/Facebook/TikTok/Discord a extensão anexa **sem `Runtime`/`Network`/`Log`**, usa só `Input.*`, `DOM.*` e `Accessibility.*` e **só durante a ação** (anexa, age, solta); `console`, `rede`, `avaliar` e `pedido` respondem `indisponivel_em_rede_social` nessas abas; **`completo` (decisão do dono)** — trata a rede como qualquer outra aba (E1). **Risco honesto do `completo`:** ligar o `Runtime`/`Network` e manter o anexo (com o banner) é detectável pela página e aumenta a chance de limitação ou banimento da conta; os termos de uso das cinco redes proíbem automatizar conta pessoal e o dono já aceitou o risco do uso atual (2026-11-12), **não** o de um modo mais detectável. A escolha fica registrada e o estado aparece em `estado_do_navegador` | ADR-0060; `redes-sociais-riscos.md` |

### 4.5 Ordem sugerida de implementação

1. **Contrato `pagina`** (E3) + `navegar`/`abas`/`historico` + testes com as páginas de `docs/estudos/extensao-navegador-referencias-sondas/site/` —
   resolve a queixa do título × endereço sozinho.
2. **Anexo desde o início + buffers no host** (E1, E2, E7) + `console`/`rede`/`pedido`/`dialogo`.
3. **Snapshot por CDP com frames/shadow** (E4, E5) + `achar`/`clicar`/`digitar`/`preencher`.
4. **`esperar`, `rolar ate_aparecer`, `captura` completa, `emular`** (E8, E11).
5. Remover o `content.js` de leitura (E13) quando o snapshot por CDP cobrir tudo.

Cada passo pode ser provado com o mesmo harness desta pesquisa: a extensão de sonda e as seis
páginas (`título ≠ URL`, sem título, SPA, iframes, shadow, lista virtual) viram os testes de
aceitação.

## 5. O que NÃO foi verificado

1. **Qualquer chamada ao Claude in Chrome (`mcp__claude-in-chrome__*`).** Ele age no Chrome real do
   dono, com os logins dele; a regra do dono proíbe. Logo: formato exato de `read_page`/`find`/
   `tabs_context_mcp`, como os `ref_N` são gerados e se são estáveis, se `title` e `url` vêm separados,
   como lida com shadow fechado e iframe — tudo **NÃO VERIFICADO**. Para fechar, o dono precisaria
   autorizar um Chrome **separado** (perfil novo, sem login) com a extensão, ou rodar as seis páginas de
   `docs/estudos/extensao-navegador-referencias-sondas/site/` nele.
2. **O banner do `chrome.debugger`** (Chromium headless não o desenha) e se o `chrome.debugger` liga
   `navigator.webdriver`.
3. **Brave real** (o navegador do dono): tudo foi no Chromium 158 do Playwright. Brave é Chromium, mas
   atalhos (Shields), política e o botão do banner podem diferir.
4. **Firefox**: não há `chrome.debugger`; só lido na nossa extensão (`background.js:741`).
5. **Playwright MCP `--extension`, BrowserMCP, browser-use, Stagehand, mcp-chrome, Playwriter,
   agent-browser, Vimium, Surfingkeys**: **lidos, não rodados** (seção 2). Pontos que os subagentes
   marcaram como não confirmados: parâmetros de `type/keys/wait/goto` do Stagehand; assinaturas dos
   helpers do browser-use 1.0; parâmetros do agent-browser; relé WebSocket do Playwright MCP
   `--extension` (só em DeepWiki); formato de `tab list` do BrowserMCP; iframes do Surfingkeys.
6. **Playwright MCP com iframe de outro site (OOPIF)**: o teste usou `127.0.0.1:18766` (mesmo site que
   `127.0.0.1:18765`, processo único). OOPIF só foi provado pelo CDP direto (`localhost:18766`).
7. **Limite atual de mensagem do Native Messaging** (extensão → host): a doc diz 4 GB, uma thread de
   2025 relata 64 MB, e o sentido host → extensão é 1 MB ([doc](https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging),
   [thread](https://groups.google.com/a/chromium.org/g/chromium-extensions/c/K2sP5eoMdBk)). A
   proposta assume fatiar.
8. **Quando exatamente o Chrome mantém o service worker vivo com `connectNative`**: a doc diz a partir do
   Chrome 105, mas as páginas de versão divergem (110/114/118).
9. **Portabilidade do que foi provado**: o comportamento de `tab.title`, `Target.title` e
   `webNavigation` foi medido no Chromium 158; Chrome/Brave de outra versão podem variar.
10. **Teste de carga**: não foi medido o custo de `getFullAXTree` em página grande (10 000+ nós) nem o
    tamanho do snapshot; é o primeiro risco da proposta E4 e deve ser medido antes de apagar o
    `content.js`.
11. A página `example.com` não foi usada (as páginas locais bastaram).
12. **Que o CDP só com DOM/Accessibility passe despercebido numa aba de rede social — NÃO VERIFICADO.**
    O modo conservador do §4 (só `Input`/`DOM`/`Accessibility`, e só durante a ação) é uma
    suposição: não medimos se a rede detecta o depurador anexado com esses domínios, e
    [redes-sociais-riscos.md](../redes-sociais-riscos.md) §2 manda ler a página por content script.
    Hoje, na nossa extensão, `consoleDaAba` (`background.js:845`), `redeDaAba` (`:854`),
    `avaliarNaAba` (`:908`) e `gestoNaAba` (`:959`) chamam `anexarCdp` (`:815-830`), que anexa o
    depurador e liga `Runtime.enable`, `Log.enable`, `Network.enable` e `Page.enable` **sem nenhuma
    guarda de aba social** (o modo `automacao_social` só decide a janela, `:669-706`). Ou seja: o
    caminho mais detectável é o que roda hoje em qualquer aba.

## 6. Como reproduzir (tudo está em `docs/estudos/extensao-navegador-referencias-sondas/`)

Pré-requisitos: Node ≥ 22 (o `WebSocket` e o `fetch` nativos), Python 3, e um Chromium para
automação (o do Playwright serve; este estudo usou o `chromium-1254` do cache do Playwright). **Todos os
comandos rodam a partir da pasta das sondas** (`cd docs/estudos/extensao-navegador-referencias-sondas`):
os `import` de `mcp/client.mjs` são resolvidos pelo lugar do arquivo e acham o `node_modules/` desta
pasta (ignorado pelo git), e `cdp/*.mjs` acham a extensão de sonda por `import.meta.url`, de onde quer
que sejam chamados.

```bash
cd docs/estudos/extensao-navegador-referencias-sondas
npm install                                  # package.json fixa as 3 versões; cria node_modules/ (no .gitignore)
export CHROMIUM=<caminho do executável do Chromium>   # ex.: ~/.cache/ms-playwright/chromium-1254/chrome-linux64/chrome
SAIDA=$(mktemp -d)                           # onde caem as saídas (fora do repositório)

# 1) páginas de teste (portas 18765 e 18766; 127.0.0.1 e localhost)
python3 site/serve.py 18765 site &  python3 site/serve.py 18766 site &

# 2) ferramentas MCP (esquemas + roteiros); --output-dir tira os .playwright-mcp/ da árvore
node mcp/client.mjs "$SAIDA/pw1" mcp/pw1.json node_modules/.bin/playwright-mcp --headless --isolated \
     --browser chromium --executable-path "$CHROMIUM" --no-sandbox --output-dir "$SAIDA/pw-arquivos"
node mcp/client.mjs "$SAIDA/dt1" mcp/dt1.json node_modules/.bin/chrome-devtools-mcp --headless --isolated \
     --executablePath "$CHROMIUM" --no-usage-statistics --chromeArg=--no-sandbox

# 3) extensão de sonda + CDP (a porta é livre e o perfil é um mkdtemp em $TMPDIR, apagado no fim)
node cdp/t1.mjs   # tab.title × document.title × Target.title, SPA, página de erro, frames, shadow fechado
node cdp/t2.mjs   # chrome.debugger: attach, AX, pierce, diálogo, captura, chrome://, 2º cliente
node cdp/t3.mjs   # OOPIF por Target.setAutoAttach + sessionId
```

Para repetir **sem rede** (prova de que nada sai da máquina), rode os passos 1–3 dentro de
`unshare -rn bash -c 'ip link set lo up; …'` (namespace só com o loopback).
`node mcp/client.mjs <prefixo> <roteiro.json> <comando…>` grava `<prefixo>.tools.json` (o
`tools/list`) e `<prefixo>.log.txt` (a resposta de cada chamada do roteiro).

`saidas/` guarda a saída real de cada passo (caminhos do PC trocados por `~`; em `cdp-t2.txt` uma linha
com o nome de um campo de senha da página de teste foi omitida), os esquemas JSON completos
(`pw.schema.md`, `pwextra.schema.md`, `dt.schema.md`) e as respostas das ferramentas. As saídas de
`saidas/` vêm das rodadas originais; a reprodução acima foi feita depois e confere 267/293/80 linhas
nos três `cdp-t*.txt` (sem linha `ERRO`), 25 ferramentas no Playwright MCP e 37 no DevTools MCP.

## 7. Fontes

- Claude in Chrome: [Use Claude Code with Chrome](https://code.claude.com/docs/en/chrome) ·
  [Get started](https://support.claude.com/en/articles/12012173-get-started-with-claude-in-chrome) ·
  [Permissions guide](https://support.claude.com/en/articles/12902446-claude-in-chrome-permissions-guide)
- Chrome: [chrome.debugger](https://developer.chrome.com/docs/extensions/reference/api/debugger) ·
  [chrome.tabs](https://developer.chrome.com/docs/extensions/reference/api/tabs) ·
  [chrome.webNavigation](https://developer.chrome.com/docs/extensions/reference/api/webNavigation) ·
  [chrome.scripting](https://developer.chrome.com/docs/extensions/reference/api/scripting) ·
  [chrome.dom](https://developer.chrome.com/docs/extensions/reference/api/dom) ·
  [content scripts](https://developer.chrome.com/docs/extensions/develop/concepts/content-scripts) ·
  [native messaging](https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging) ·
  [service worker lifecycle](https://developer.chrome.com/docs/extensions/develop/concepts/service-workers/lifecycle) ·
  [thread do limite de mensagem](https://groups.google.com/a/chromium.org/g/chromium-extensions/c/K2sP5eoMdBk)
- CDP (arquivos `.pdl` oficiais): [Accessibility](https://raw.githubusercontent.com/ChromeDevTools/devtools-protocol/master/pdl/domains/Accessibility.pdl) ·
  [DOM](https://raw.githubusercontent.com/ChromeDevTools/devtools-protocol/master/pdl/domains/DOM.pdl) ·
  [DOMSnapshot](https://raw.githubusercontent.com/ChromeDevTools/devtools-protocol/master/pdl/domains/DOMSnapshot.pdl) ·
  [Page](https://raw.githubusercontent.com/ChromeDevTools/devtools-protocol/master/pdl/domains/Page.pdl) ·
  [Target](https://raw.githubusercontent.com/ChromeDevTools/devtools-protocol/master/pdl/domains/Target.pdl) ·
  [Network](https://raw.githubusercontent.com/ChromeDevTools/devtools-protocol/master/pdl/domains/Network.pdl) ·
  [Input](https://raw.githubusercontent.com/ChromeDevTools/devtools-protocol/master/pdl/domains/Input.pdl) ·
  [Runtime](https://raw.githubusercontent.com/ChromeDevTools/devtools-protocol/master/pdl/js_protocol.pdl)
- Projetos: [Playwright MCP](https://github.com/microsoft/playwright-mcp) ·
  [chrome-devtools-mcp](https://github.com/ChromeDevTools/chrome-devtools-mcp) ·
  [BrowserMCP](https://github.com/BrowserMCP/mcp) · [browser-use](https://github.com/browser-use/browser-use) ·
  [Stagehand](https://github.com/browserbase/stagehand) · [mcp-chrome](https://github.com/hangwin/mcp-chrome) ·
  [Playwriter](https://github.com/remorses/playwriter) · [agent-browser](https://github.com/vercel-labs/agent-browser) ·
  [Vimium](https://github.com/philc/vimium) · [Surfingkeys](https://github.com/brookhong/Surfingkeys)
- Versões **rodadas**: `@playwright/mcp` 0.0.86, `chrome-devtools-mcp` 1.16.0, `@modelcontextprotocol/sdk`
  1.x, Chromium 158.0.8127.18, Node 22.
