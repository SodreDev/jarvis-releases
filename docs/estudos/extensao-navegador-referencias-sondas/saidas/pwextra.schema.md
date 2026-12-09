
#### `browser_resume`
Resume script execution after it was paused. When called with step set to true, execution will pause again before the next action.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `step` | boolean | não | When true, execution will pause again before the next action, allowing step-by-step debugging. |
| `location` | string | não | Pause execution at a specific <file>:<line>, e.g. "example.spec.ts:42". |

#### `browser_highlight`
Show a persistent highlight overlay around the element on the page.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `element` | string | não | Human-readable element description used to obtain permission to interact with the element |
| `target` | string | sim | Exact target element reference from the page snapshot, or a unique element selector |
| `style` | string | não | Additional inline CSS applied to the highlight overlay, e.g. "outline: 2px dashed red". |

#### `browser_hide_highlight`
Remove a highlight overlay previously added for the element.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `element` | string | não | Human-readable element description used when adding the highlight; must match the value passed to browser_highlight. |
| `target` | string | não | Exact target element reference from the page snapshot, or a unique element selector |

#### `browser_annotate`
Open the Playwright Dashboard in annotation mode for the current page and wait for the user to draw annotations. Returns the annotated screenshot, ARIA snapshot, and the list of annotations.

Parâmetros: nenhum.

#### `browser_mouse_move_xy`
Move mouse to a given position

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `x` | number | sim | X coordinate |
| `y` | number | sim | Y coordinate |

#### `browser_mouse_click_xy`
Click mouse button at a given position

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `x` | number | sim | X coordinate |
| `y` | number | sim | Y coordinate |
| `button` | "left"|"right"|"middle" | não | Button to click, defaults to left |
| `clickCount` | number | não | Number of clicks, defaults to 1 |
| `delay` | number | não | Time to wait between mouse down and mouse up in milliseconds, defaults to 0 |

#### `browser_mouse_drag_xy`
Drag left mouse button to a given position

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `startX` | number | sim | Start X coordinate |
| `startY` | number | sim | Start Y coordinate |
| `endX` | number | sim | End X coordinate |
| `endY` | number | sim | End Y coordinate |

#### `browser_mouse_down`
Press mouse down

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `button` | "left"|"right"|"middle" | não | Button to press, defaults to left |

#### `browser_mouse_up`
Press mouse up

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `button` | "left"|"right"|"middle" | não | Button to press, defaults to left |

#### `browser_mouse_wheel`
Scroll mouse wheel

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `deltaX` | number (padrão 0) | não | X delta |
| `deltaY` | number (padrão 0) | não | Y delta |

#### `browser_pdf_save`
Save page as PDF

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `filename` | string | não | File name to save the pdf to. Relative file names are resolved against the workspace root. If not specified, the pdf is saved into the output directory as `page-{timestamp}.pdf`. |

#### `browser_start_recording`
Start recording actions that the user performs in the browser as Playwright code. Use it when the user wants to demonstrate a flow manually. Call browser_stop_recording when the user says they are done to retrieve the recorded actions.

Parâmetros: nenhum.

#### `browser_stop_recording`
Stop the recording started with browser_start_recording and return the recorded actions as Playwright code.

Parâmetros: nenhum.

#### `browser_start_tracing`
Start trace recording

Parâmetros: nenhum.

#### `browser_stop_tracing`
Stop trace recording

Parâmetros: nenhum.

#### `browser_start_video`
Start video recording

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `filename` | string | não | File name to save the video to. Relative file names are resolved against the workspace root. If not specified, the video is saved into the output directory as `video-{timestamp}.webm`. |
| `size` | {width: number, height: number} | não | Video size |
| `fps` | number | não | Video frame rate in frames per second, defaults to 25 |
| `cursor` | boolean | não | Render an animated mouse cursor that travels to each action point. Paces actions by 800ms so that the cursor has time to travel. |

#### `browser_stop_video`
Stop video recording

Parâmetros: nenhum.

#### `browser_video_chapter`
Add a chapter marker to the video recording. Shows a full-screen chapter card with blurred backdrop.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `title` | string | sim | Chapter title |
| `description` | string | não | Chapter description |
| `duration` | number | não | Duration in milliseconds to show the chapter card |

#### `browser_video_show_actions`
Annotate subsequent actions performed on the page with a callout that names the action and, when styled, marks the action point and highlights the target element. Useful while video recording or screencasting.

| parâmetro | tipo | obrig. | descrição |
|---|---|---|---|
| `duration` | number | não | How long each action annotation stays on screen, in milliseconds. Defaults to 500. |
| `position` | "top-left"|"top"|"top-right"|"bottom-left"|"bottom"|"bottom-right" | não | Where to place the action title relative to the page. Defaults to top-right. |
| `cursor` | "none"|"pointer" | não | Cursor decoration for pointer actions. "pointer" (default) animates a mouse pointer from the previous action point to the next one; "none" disables the cursor decoration. |
| `style` | {point: string, highlight: string, title: string} | não | Styles of the action decorations. |

#### `browser_video_hide_actions`
Stop annotating actions performed on the page.

Parâmetros: nenhum.
