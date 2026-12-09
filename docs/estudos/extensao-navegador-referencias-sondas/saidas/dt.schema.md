
#### `click`
Clicks on the provided element

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | Targets a specific page by ID. |
| `uid` | string | sim | The uid of an element on the page from the page content snapshot |
| `dblClick` | boolean | não | Set to true for double clicks. Default is false. |
| `includeSnapshot` | boolean | não | Whether to include a snapshot in the response. Default is false. |

#### `close_page`
Closes the page by its index. The last open page cannot be closed.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | The ID of the page to close. Call list_pages to list pages. |

#### `drag`
Drag an element onto another element

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | Targets a specific page by ID. |
| `from_uid` | string | sim | The uid of the element to drag |
| `to_uid` | string | sim | The uid of the element to drop into |
| `includeSnapshot` | boolean | não | Whether to include a snapshot in the response. Default is false. |

#### `emulate`
Emulates various features on the target page. Each call replaces all emulation settings (except extraHttpHeaders), so pass all desired settings in a single call.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | Targets a specific page by ID. |
| `networkConditions` | "Offline"|"Slow 3G"|"Fast 3G"|"Slow 4G"|"Fast 4G" | não | Throttle network. Omit to disable throttling. |
| `cpuThrottlingRate` | number | não | Represents the CPU slowdown factor. Omit or set the rate to 1 to disable throttling |
| `geolocation` | string | não | Geolocation (`<latitude>,<longitude>`) to emulate. Latitude between -90 and 90. Longitude between -180 and 180. Omit to clear the geolocation override. |
| `userAgent` | string | não | User agent to emulate. Omit or set to empty string to clear the user agent override. |
| `colorScheme` | "dark"|"light"|"auto" | não | Emulate the dark or the light mode. Omit or set to "auto" to reset to the default. |
| `forcedColors` | "active"|"none"|"auto" | não | Emulate the `forced-colors` CSS media feature. Omit or set to "auto" to reset to the default. |
| `prefersContrast` | "more"|"less"|"custom"|"no-preference"|"auto" | não | Emulate the `prefers-contrast` CSS media feature. Omit or set to "auto" to reset to the default. |
| `prefersReducedMotion` | "reduce"|"no-preference"|"auto" | não | Emulate the `prefers-reduced-motion` CSS media feature. Omit or set to "auto" to reset to the default. |
| `viewport` | string | não | Emulate device viewports '<width>x<height>x<devicePixelRatio>[,mobile][,touch][,landscape]'. 'touch' and 'mobile' to emulate mobile devices. 'landscape' to emulate landscape mode. Omit to clear the viewport override. |
| `extraHttpHeaders` | string | não | Extra HTTP headers as a JSON string object, e.g. {"X-Custom": "value", "Authorization": "Bearer token"}. Headers are included into every HTTP request originating from the page and persist across navigations until cleared. Pass an empty string to clear all extr |

#### `evaluate_script`
Evaluate JavaScript inside the target page. The source can be provided inline or loaded from a local file. Returns the response as JSON, so returned values have to be JSON-serializable.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | Targets a specific page by ID. |
| `function` | string | não | JavaScript source to execute in the target page. Provide either this or sourcePath, but not both. The source is interpreted according to format. Example without arguments: `() => document.title` or `async () => await fetch("example.com")`. Example with argumen |
| `sourcePath` | string | não | The absolute or relative path to a JavaScript file on the MCP server's local filesystem. Provide either this or function, but not both. |
| `format` | "function"|"script" | não | How to interpret the source. "function" treats it as a function declaration and supports args. "script" evaluates it as classic JavaScript and does not support args. Defaults to "function". ECMAScript modules are not supported. |
| `args` | array<string> | não | An optional list of arguments (element uids from the page content snapshot) to pass to the function. |
| `filePath` | string | não | The absolute or relative path to a file to save the script output to. If omitted, the output is returned inline. |
| `dialogAction` | string | não | Handle dialogs while execution. "accept", "dismiss", or string for response of window.prompt. Defaults to accept. |
| `waitForStableDom` | boolean | não | Whether to wait for the DOM to settle. Pass false if the script only reads data. Defaults to true. |

#### `fill`
Type text into an input, text area or select an option from a <select> element.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | Targets a specific page by ID. |
| `uid` | string | sim | The uid of an element on the page from the page content snapshot |
| `value` | string | sim | The value to fill in. "true" or "false" for checkboxes and toggles, "true" for radio buttons. |
| `includeSnapshot` | boolean | não | Whether to include a snapshot in the response. Default is false. |

#### `fill_form`
Fill out multiple form elements (inputs, selects, checkboxes, radios) at once. ALWAYS prefer this tool over multiple individual 'fill' or 'click' calls when interacting with forms. It is significantly faster, more reliable, and reduces turn count. Example: Fill username, password, and check "Remember Me" in one call.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | Targets a specific page by ID. |
| `elements` | array<{uid: string, value: string}> | sim | Elements from snapshot to fill out. |
| `includeSnapshot` | boolean | não | Whether to include a snapshot in the response. Default is false. |

#### `get_console_message`
Gets a console message by its ID. You can get all messages by calling list_console_messages.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | Targets a specific page by ID. |
| `msgid` | number | sim | The msgid of a console message on the page from the listed console messages |

#### `get_css_styles`
Retrieve computed styles, matched CSS rules, inline styles (element.style), inherited styles, custom properties, and cascade wrappers (@layer, @media, @container, @scope) for an element identified by its UID. Computed styles for the target element itself (not its pseudo-elements) appears as the first entry, showing display, width, height, and properties from matched or inherited rules; pass comput

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | Targets a specific page by ID. |
| `uid` | string | sim | The uid of the element on the page from the page content snapshot to inspect CSS styles for |
| `pageSize` | integer (padrão 10) | não | Maximum number of CSS rules to return per page. Defaults to 10. |
| `pageIdx` | integer (padrão 0) | não | Page number to return (0-based). Defaults to 0 (the first page). |
| `computedProperties` | array<string> | não | Additional CSS property names (in kebab-case, e.g. "position", "z-index", "overflow") to include in Computed styles even when not matched by any CSS rule. |

#### `get_devtools_comments`
Retrieve user comments from the DevTools window for the page. If no comment is pending, waits up to `timeout` ms for the user to send one, then returns. Call it again to keep waiting.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | Targets a specific page by ID. |
| `timeout` | integer | não | Maximum time in milliseconds to wait for a new comment when none is pending. Defaults to 10000, maximum 30000. Set to 0 to return immediately without waiting. |
| `includeTransmitted` | boolean | não | Also return open comment threads that an earlier call already returned. Threads returned again have "Previously delivered: true". Resolved threads are never returned. When such threads exist, the call returns immediately without waiting. Do not set it while po |

#### `get_network_request`
Gets a network request by an optional reqid, if omitted returns the currently selected request in the DevTools Network panel. Useful for inspecting request headers (including 'Cookie') and response headers (including 'Set-Cookie' and directives).

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | Targets a specific page by ID. |
| `reqid` | number | não | The reqid of the network request. If omitted returns the currently selected request in the DevTools Network panel. |
| `requestFilePath` | string | não | The absolute or relative path to a .network-request file to save the request body to. If omitted, the body is returned inline. |
| `responseFilePath` | string | não | The absolute or relative path to a .network-response file to save the response body to. If omitted, the body is returned inline. |

#### `handle_dialog`
If a browser dialog was opened, use this command to handle it

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | Targets a specific page by ID. |
| `action` | "accept"|"dismiss" | sim | Whether to dismiss or accept the dialog |
| `promptText` | string | não | Optional prompt text to enter into the dialog. |

#### `hover`
Hover over the provided element

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | Targets a specific page by ID. |
| `uid` | string | sim | The uid of an element on the page from the page content snapshot |
| `includeSnapshot` | boolean | não | Whether to include a snapshot in the response. Default is false. |

#### `lighthouse_audit`
Get Lighthouse scores, failing audits, and the DOM nodes they flag for accessibility, SEO, best practices, and agentic browsing. Full reports are saved to disk. This excludes performance. For performance audits, run performance_start_trace

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | Targets a specific page by ID. |
| `mode` | "navigation"|"snapshot" (padrão "navigation") | não | "navigation" reloads & audits. "snapshot" analyzes current state. |
| `device` | "desktop"|"mobile" (padrão "desktop") | não | Device to emulate. |
| `outputDirPath` | string | não | Directory for reports. If omitted, uses temporary files. |

#### `list_console_messages`
List all console messages for the target page since the last navigation.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | Targets a specific page by ID. |
| `pageSize` | integer | não | Maximum number of messages to return. When omitted, returns all messages. |
| `pageIdx` | integer | não | Page number to return (0-based). When omitted, returns the first page. Ignored unless pageSize is set. |
| `types` | array<"log"|"debug"|"info"|"error"|"warn"|"dir"|"dirxml"|"table"|"trace"|"clear"|"startGroup"|"startGroupCollapsed"|"endGroup"|"assert"|"profile"|"profileEnd"|"count"|"timeEnd"|"verbose"|"issue"> | não | Filter messages to only return messages of the specified resource types. When omitted or empty, returns all messages. |
| `includePreservedMessages` | boolean (padrão false) | não | Set to true to return the preserved messages over the last 3 navigations. |
| `includeStackTraces` | boolean (padrão false) | não | Set to true to include the stack trace for each message when available. Increases the response size. |

#### `list_network_requests`
Lists the most recent requests for the target page since the last navigation.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | Targets a specific page by ID. |
| `pageSize` | integer | não | Maximum number of requests to return. When omitted, returns all requests. |
| `pageIdx` | integer | não | Page number to return (0-based). When omitted, returns the first page. Ignored unless pageSize is set. |
| `resourceTypes` | array<"document"|"stylesheet"|"image"|"media"|"font"|"script"|"texttrack"|"xhr"|"fetch"|"prefetch"|"eventsource"|"manifest"|"signedexchange"|"ping"|"cspviolationreport"|"preflight"|"fedcm"|"other"> | não | Filter requests to only return requests of the specified resource types. When omitted or empty, returns all requests. |
| `includePreservedRequests` | boolean (padrão false) | não | Set to true to return the preserved requests over the last 3 navigations. |

#### `list_pages`
Get a list of pages open in the browser.

Parâmetros: nenhum.

#### `navigate_page`
Go to a URL, or back, forward, or reload. Use project URL if not specified otherwise.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | Targets a specific page by ID. |
| `type` | "url"|"back"|"forward"|"reload" | não | Navigate the page by URL, back or forward in history, or reload. |
| `url` | string | não | Target URL (only type=url) |
| `ignoreCache` | boolean | não | Whether to ignore cache on reload. |
| `handleBeforeUnload` | "accept"|"dismiss" | não | Whether to auto accept or beforeunload dialogs triggered by this navigation. Default is accept. |
| `initScript` | string | não | A JavaScript script to be executed on each new document before any other scripts for the next navigation. |
| `timeout` | integer | não | Maximum wait time in milliseconds. If set to 0, the default timeout will be used. |

#### `new_page`
Open a new tab and load a URL. Use project URL if not specified otherwise.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `url` | string | sim | URL to load in a new page. |
| `background` | boolean | não | Whether to open the page in the background without bringing it to the front. Default is false (foreground). |
| `isolatedContext` | string | não | If specified, the page is created in an isolated browser context with the given name. Pages in the same browser context share cookies and storage. Pages in different browser contexts are fully isolated (useful for clean-slate testing of cookies and authenticat |
| `timeout` | integer | não | Maximum wait time in milliseconds. If set to 0, the default timeout will be used. |

#### `open_devtools`
Open a DevTools window for the selected page.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | Targets a specific page by ID. |

#### `performance_analyze_insight`
Provides more detailed information on a specific Performance Insight of an insight set that was highlighted in the results of a trace recording.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | Targets a specific page by ID. |
| `insightSetId` | string | sim | The id for the specific insight set. Only use the ids given in the "Available insight sets" list. |
| `insightName` | string | sim | The name of the Insight you want more information on. For example: "DocumentLatency" or "LCPBreakdown" |

#### `performance_start_trace`
Start a performance trace on the target webpage. Use to find frontend performance issues, Core Web Vitals (LCP, INP, CLS), and improve page load speed.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | Targets a specific page by ID. |
| `reload` | boolean (padrão true) | não | Determines if, once tracing has started, the target page should be automatically reloaded. Navigate the page to the right URL using the navigate_page tool BEFORE starting the trace if reload or autoStop is set to true. |
| `autoStop` | boolean (padrão true) | não | Determines if the trace recording should be automatically stopped. |
| `ignoreCache` | boolean | não | Whether to bypass the HTTP cache when reloading the page, to measure a cold page load. Only applies if reload is true. Active network mocks always disable the page HTTP cache. |
| `filePath` | string | não | The absolute file path, or a file path relative to the current working directory, to save the raw trace data. For example, trace.json.gz (compressed) or trace.json (uncompressed). |

#### `performance_stop_trace`
Stop the active performance trace recording on the target webpage.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | Targets a specific page by ID. |
| `filePath` | string | não | The absolute file path, or a file path relative to the current working directory, to save the raw trace data. For example, trace.json.gz (compressed) or trace.json (uncompressed). |

#### `press_key`
Press a key or key combination. Use this when other input methods like fill() cannot be used (e.g., keyboard shortcuts, navigation keys, or special key combinations). Note: On macOS, native <select> elements cannot be operated with ArrowDown/Enter via press_key; use fill() on the combobox or click() on the option instead.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | Targets a specific page by ID. |
| `key` | string | sim | A key or a combination (e.g., "Enter", "Control+A", "Control++", "Control+Shift+R"). Modifiers: Control, Shift, Alt, Meta |
| `includeSnapshot` | boolean | não | Whether to include a snapshot in the response. Default is false. |

#### `resize_page`
Requests the specified page dimensions. Chrome may enforce a minimum window size, so the resulting page dimensions can differ from the requested values.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | Targets a specific page by ID. |
| `width` | integer | sim | Page width |
| `height` | integer | sim | Page height |

#### `resolve_devtools_comment`
Append an agent reply to a DevTools comment thread and mark it as resolved.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | Targets a specific page by ID. |
| `threadId` | string | sim | The unique identifier of the comment thread to resolve (e.g. "comment-1"). |
| `replyText` | string | não | Optional reply explanation from the AI agent to append to the resolved comment thread. |

#### `reveal_in_devtools`
Navigate DevTools to a specified panel and highlight a target DOM node or network request. The parameters uid and reqid are mutually exclusive.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | Targets a specific page by ID. |
| `panelName` | string | não | The target DevTools panel (e.g. "elements", "network", "sources", "console"). |
| `uid` | string | não | Optional snapshot element UID to reveal in the Elements panel. |
| `reqid` | number | não | Optional network request ID to reveal in the Network panel. |

#### `screencast_start`
Starts recording a screencast (video) of the target page.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | Targets a specific page by ID. |
| `filePath` | string | não | Output file path (.mp4). Uses mkdtemp to generate a unique path if not provided. |

#### `screencast_stop`
Stops the active screencast recording on the target page.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | Targets a specific page by ID. |

#### `select_page`
Select a page as a context for future tool calls.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | The ID of the page to select. Call list_pages to get available pages. |
| `bringToFront` | boolean | não | Whether to focus the page and bring it to the top. |

#### `set_logpoints`
Set the complete set of logpoints of the selected page: logpoints not in the list are removed, new ones are added, and an empty list removes all. A logpoint logs expressions to the console every time a line executes, without pausing or changing the source, like logpoints in the DevTools Sources panel. Locations are script URLs or original source files resolved through source maps (not available wi

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | Targets a specific page by ID. |
| `logpoints` | array<string> | sim | Logpoints formatted as <url>:<lineNumber>[:<columnNumber>] <expression>. The url is a script URL or the path of an original source file from a source map, exact or as a path suffix (e.g. "src/app.ts"). Line and column numbers are 1-based in the coordinates of  |

#### `take_heapsnapshot`
Capture a heap snapshot of the target page. Use to analyze the memory distribution of JavaScript objects and debug memory leaks.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | Targets a specific page by ID. |
| `filePath` | string | sim | A path to a .heapsnapshot file to save the heapsnapshot to. |

#### `take_screenshot`
Take a screenshot of the page or element.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | Targets a specific page by ID. |
| `format` | "png"|"jpeg"|"webp" (padrão "png") | não | Type of format to save the screenshot as. Default is "png" |
| `quality` | number | não | Compression quality for JPEG and WebP formats (0-100). Higher values mean better quality but larger file sizes. Ignored for PNG format. |
| `uid` | string | não | The uid of an element on the page from the page content snapshot. If omitted, takes a page screenshot. |
| `fullPage` | boolean | não | If set to true takes a screenshot of the full page instead of the currently visible viewport. Incompatible with uid. |
| `omitBackground` | boolean | não | Hide the default white background, allowing transparent PNG and WebP screenshots. Does not remove CSS backgrounds. Ignored for JPEG. |
| `filePath` | string | não | The absolute path, or a path relative to the current working directory, to save the screenshot to instead of attaching it to the response. |

#### `take_snapshot`
Take a text snapshot of the target page based on the a11y tree. The snapshot lists page elements along with a unique identifier (uid). Always use the latest snapshot. Prefer taking a snapshot over taking a screenshot. The snapshot indicates the element selected in the DevTools Elements panel (if any).

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | Targets a specific page by ID. |
| `selector` | string | não | Return the accessibility subtree of the first main-frame element matching a Puppeteer selector (CSS, ::-p-text, ::-p-xpath, or >>>). Omit for the whole page. Returns an error if the element or its accessibility content is missing. |
| `verbose` | boolean | não | Whether to include all possible information available in the full a11y tree. Default is false. |
| `filePath` | string | não | The absolute path, or a path relative to the current working directory, to save the snapshot to instead of attaching it to the response. |

#### `type_text`
Type text using keyboard into a previously focused input

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | Targets a specific page by ID. |
| `text` | string | sim | The text to type |
| `submitKey` | string | não | Optional key to press after typing. E.g., "Enter", "Tab", "Escape" |

#### `upload_file`
Upload a file through a provided element.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | Targets a specific page by ID. |
| `uid` | string | sim | The uid of the file input element or an element that will open file chooser on the page from the page content snapshot |
| `filePaths` | array<string> | sim | One or more files paths to upload. File paths have to be local to the browser instance (not the MCP). |
| `includeSnapshot` | boolean | não | Whether to include a snapshot in the response. Default is false. |

#### `wait_for`
Wait for the specified text to appear on the selected page. By default, hidden text is also matched. Set visible to true to wait until the matched text is visible.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `pageId` | number | sim | Targets a specific page by ID. |
| `text` | array<string> | sim | Non-empty list of texts. Resolves when any value matches an accessible name exactly or is a substring of DOM text. Matching is case-sensitive. DOM text preserves spaces and newlines, unlike snapshot text which may normalize whitespace. Use the original whitesp |
| `timeout` | integer | não | Maximum wait time in milliseconds. If set to 0, the default timeout will be used. |
| `visible` | boolean (padrão false) | não | If true, wait until the matching text is visible. By default, hidden text also counts. |
