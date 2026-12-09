
#### `browser_close`
Close the browser and all open tabs.

Parâmetros: nenhum.

#### `browser_resize`
Resize the browser window

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `width` | number | sim | Width of the browser window |
| `height` | number | sim | Height of the browser window |

#### `browser_console_messages`
Returns all console messages

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `level` | "error"|"warning"|"info"|"debug" (padrão "info") | não | Level of the console messages to return. Each level includes the messages of more severe levels. Defaults to "info". |
| `all` | boolean | não | Return all console messages since the beginning of the session, not just since the last navigation. Defaults to false. |
| `filename` | string | não | File name to save the console messages to. Relative file names are resolved against the workspace root. If not provided, messages are returned as text. |

#### `browser_handle_dialog`
Handle a dialog

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `accept` | boolean | sim | Whether to accept the dialog. |
| `promptText` | string | não | The text of the prompt in case of a prompt dialog. |

#### `browser_emulate_media`
Emulate CSS media features for the page, for example switch between the light and dark color scheme. Omitted parameters are left unchanged; null clears an override.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `colorScheme` | "light"|"dark" | null | não | Emulates the prefers-color-scheme media feature |
| `reducedMotion` | "reduce"|"no-preference" | null | não | Emulates the prefers-reduced-motion media feature |
| `forcedColors` | "active"|"none" | null | não | Emulates the forced-colors media feature |
| `contrast` | "more"|"no-preference" | null | não | Emulates the prefers-contrast media feature |
| `media` | "screen"|"print" | null | não | Changes the CSS media type of the page |

#### `browser_evaluate`
Evaluate JavaScript expression on page or element

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `element` | string | não | Human-readable element description used to obtain permission to interact with the element |
| `target` | string | não | Exact target element reference from the page snapshot, or a unique element selector |
| `function` | string | sim | () => { /* code */ } or (element) => { /* code */ } when element is provided |
| `filename` | string | não | File name to save the result to. Relative file names are resolved against the workspace root. If not provided, result is returned as text. |

#### `browser_file_upload`
Upload one or multiple files

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `paths` | array<string> | não | The absolute paths to the files to upload. Can be single file or multiple files. If omitted, file chooser is cancelled. |

#### `browser_drop`
Drop files or MIME-typed data onto an element, as if dragged from outside the page. At least one of "paths" or "data" must be provided.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `element` | string | não | Human-readable element description used to obtain permission to interact with the element |
| `target` | string | sim | Exact target element reference from the page snapshot, or a unique element selector |
| `paths` | array<string> | não | Absolute paths to files to drop onto the element. |
| `data` | object | não | Data to drop, as a map of MIME type to string value (e.g. {"text/plain": "hello", "text/uri-list": "https://example.com"}). |

#### `browser_find`
Search the accessibility snapshot of the current page for text or a regular expression. Returns matching snapshot nodes with a few lines of surrounding context (like search snippets), each shown under its path from the root of the tree, which is cheaper than capturing the whole snapshot when you only need to locate an element and its ref.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `text` | string | não | Plain text to search for in the page snapshot (case-insensitive substring match). Provide either text or regex, not both. |
| `regex` | string | não | Regular expression to search for in the page snapshot. Matching is case-sensitive by default; wrap the pattern in slashes to add flags, e.g. "/error/i" for case-insensitive. Provide either text or regex, not both. |
| `maxResults` | number | não | Maximum number of matching items to return. Defaults to returning all matches. |
| `filename` | string | não | Save results to a file instead of returning them in the response. Relative file names are resolved against the workspace root. |

#### `browser_fill_form`
Fill multiple form fields

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `fields` | array<{element: string, target: string, name: string, type: "textbox"|"checkbox"|"radio"|"combobox"|"slider", value: string}> | sim | Fields to fill in |

#### `browser_press_key`
Press a key on the keyboard

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `key` | string | sim | Name of the key to press or a character to generate, such as `ArrowLeft` or `a` |

#### `browser_type`
Type text into editable element

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `element` | string | não | Human-readable element description used to obtain permission to interact with the element |
| `target` | string | sim | Exact target element reference from the page snapshot, or a unique element selector |
| `text` | string | sim | Text to type into the element |
| `submit` | boolean | não | Whether to submit entered text (press Enter after) |
| `slowly` | boolean | não | Whether to type one character at a time. Useful for triggering key handlers in the page. By default entire text is filled in at once. |

#### `browser_navigate`
Navigate to a URL

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `url` | string | sim | The URL to navigate to |

#### `browser_navigate_back`
Go back to the previous page in the history

Parâmetros: nenhum.

#### `browser_network_requests`
Returns a numbered list of network requests since loading the page. Use browser_network_request with the number to get full details.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `static` | boolean (padrão false) | não | Whether to include successful static resources like images, fonts, scripts, etc. Defaults to false. |
| `filter` | string | não | Only return requests whose URL matches this regexp (e.g. "/api/.*user"). |
| `all` | boolean | não | Return all network requests since the beginning of the session, not just since the last navigation. Defaults to false. |
| `filename` | string | não | File name to save the network requests to. Relative file names are resolved against the workspace root. If not provided, requests are returned as text. |

#### `browser_network_request`
Returns full details (headers and body) of a single network request, or a single part if `part` is set. Use the number from browser_network_requests.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `index` | integer | sim | 1-based index of the request, as printed by browser_network_requests. |
| `part` | "request-headers"|"request-body"|"response-headers"|"response-body" | não | Return only this part of the request. Omit to return full details. |
| `filename` | string | não | File name to save the result to. Relative file names are resolved against the workspace root. If not provided, output is returned as text. |

#### `browser_run_code_unsafe`
Run a Playwright code snippet. Unsafe: executes arbitrary JavaScript in the Playwright server process and is RCE-equivalent.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `code` | string | não | A JavaScript function containing Playwright code to execute. It will be invoked with a single argument, page, which you can use for any page interaction. For example: `async (page) => { await page.getByRole('button', { name: 'Submit' }).click(); return await p |
| `filename` | string | não | Load code from the specified file. Relative file names are resolved against the workspace root. If both code and filename are provided, code will be ignored. |

#### `browser_take_screenshot`
Take a screenshot of the current page. Use browser_snapshot for actions by default. With the vision capability enabled, use screenshot coordinates with the coordinate-based mouse tools for elements not exposed in the accessibility snapshot.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `element` | string | não | Human-readable element description used to obtain permission to interact with the element |
| `target` | string | não | Exact target element reference from the page snapshot, or a unique element selector |
| `type` | "png"|"jpeg"|"webp" | não | Image format for the screenshot. If unset, inferred from the filename extension, otherwise png. |
| `filename` | string | não | File name to save the screenshot to. Relative file names are resolved against the workspace root. If not specified, the screenshot is saved into the output directory as `page-{timestamp}.{png/jpeg/webp}`. |
| `fullPage` | boolean | não | When true, takes a screenshot of the full scrollable page, instead of the currently visible viewport. Cannot be used with element screenshots. |
| `scale` | "css"|"device" (padrão "css") | não | Image resolution scale. "css" produces a screenshot sized in CSS pixels (smaller, consistent across devices). "device" produces a high-resolution screenshot using device pixels (larger, accounts for the device pixel ratio). Default is css. |

#### `browser_snapshot`
Capture accessibility snapshot of the current page, this is better than screenshot

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `target` | string | não | Exact target element reference from the page snapshot, or a unique element selector |
| `filename` | string | não | Save snapshot to a file instead of returning it in the response. Relative file names are resolved against the workspace root. |
| `depth` | number | não | Limit the depth of the snapshot tree |
| `boxes` | boolean | não | Include each element's bounding box as [box=x,y,width,height] in the snapshot. Coordinates are viewport-relative, in CSS pixels (Element.getBoundingClientRect) |

#### `browser_click`
Perform click on a web page

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `element` | string | não | Human-readable element description used to obtain permission to interact with the element |
| `target` | string | sim | Exact target element reference from the page snapshot, or a unique element selector |
| `doubleClick` | boolean | não | Whether to perform a double click instead of a single click |
| `button` | "left"|"right"|"middle" | não | Button to click, defaults to left |
| `modifiers` | array<"Alt"|"Control"|"ControlOrMeta"|"Meta"|"Shift"> | não | Modifier keys to press |

#### `browser_drag`
Perform drag and drop between two elements

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `startElement` | string | não | Human-readable source element description used to obtain the permission to interact with the element |
| `startTarget` | string | sim | Exact target element reference from the page snapshot, or a unique element selector |
| `endElement` | string | não | Human-readable target element description used to obtain the permission to interact with the element |
| `endTarget` | string | sim | Exact target element reference from the page snapshot, or a unique element selector |

#### `browser_hover`
Hover over element on page

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `element` | string | não | Human-readable element description used to obtain permission to interact with the element |
| `target` | string | sim | Exact target element reference from the page snapshot, or a unique element selector |

#### `browser_select_option`
Select an option in a dropdown

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `element` | string | não | Human-readable element description used to obtain permission to interact with the element |
| `target` | string | sim | Exact target element reference from the page snapshot, or a unique element selector |
| `values` | array<string> | sim | Array of values to select in the dropdown. This can be a single value or multiple values. |

#### `browser_tabs`
List, create, close, or select a browser tab.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `action` | "list"|"new"|"close"|"select" | sim | Operation to perform |
| `index` | number | não | Tab index, used for close/select. If omitted for close, current tab is closed. |
| `url` | string | não | URL to navigate to in the new tab, used for new. |
| `isolatedContext` | string | não | Name of an isolated browser context to create the new tab in, used for new. Tabs in the same isolated context share cookies and storage, tabs in different contexts are fully isolated. If omitted or "default", the tab is created in the default context. |

#### `browser_wait_for`
Wait for text to appear or disappear or a specified time to pass. When both text and textGone are provided, waits for the first one to happen

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `time` | number | não | The time to wait in seconds, at most 30. When combined with text or textGone, serves as a timeout for them instead of the default action timeout |
| `text` | string | não | The text to wait for |
| `textGone` | string | não | The text to wait for to disappear |
