# Phase 2: Browser Core Interaction - Research

**Researched:** 2026-03-03
**Domain:** CDP Input/DOM/CSS/Page domains for element interaction, structured extraction, iframe/Shadow DOM traversal, and headless/headful mode switching
**Confidence:** HIGH

## Summary

Phase 2 builds on the CDP client, Page, and ElementHandle infrastructure from Phase 1 to add three capabilities: (1) page interaction (click, type, keyboard, mouse, scroll, dropdown, file upload, hover, drag-and-drop), (2) structured extraction (CSS selectors, XPath selectors, element text/attributes/HTML, selector chaining, element visibility/bounding box/computed styles), and (3) advanced DOM traversal (iframe enter/exit, Shadow DOM piercing) plus headless/headful mode switching.

The existing codebase already has `ElementHandle` with `call_function_on` (Runtime.callFunctionOn), `text()`, `inner_html()`, `attribute()`, `bounding_box()`, `is_visible()`, `is_enabled()`, and `wait_for_actionable()`. The existing `Page` has `query_selector()`, `query_selector_all()`, and `wait_for_selector()`. All interactions use the `CdpClient.send_command_with_session()` pattern with session-scoped commands. Phase 2 extends these types with new methods -- no new crates are needed.

All interaction operations use the CDP **Input domain** (`Input.dispatchMouseEvent`, `Input.dispatchKeyEvent`, `Input.insertText`, `Input.dispatchDragEvent`). Element targeting uses the existing `ElementHandle.bounding_box()` to get coordinates for Input dispatch. File upload uses `DOM.setFileInputFiles`. Dropdown selection uses `Runtime.callFunctionOn` to set `<select>` element value and dispatch a `change` event. XPath uses `Runtime.evaluate` with `document.evaluate()`. Shadow DOM uses `DOM.describeNode(pierce: true)` to access `shadowRoots[0].nodeId`, then `DOM.querySelector` within that shadow root. Iframe traversal uses `Page.getFrameTree` + `Target.attachToTarget` for out-of-process iframes, or `Runtime.evaluate` with `contextId` for same-process iframes. Headless/headful is a launch-time flag (`--headless=new` vs omitted) on the existing `BrowserConfig`.

**Primary recommendation:** Extend `ElementHandle` and `Page` with new methods using existing CDP client infrastructure. No new dependencies needed. Group work into three plans: (1) interaction methods (click/type/keyboard/select/file/scroll), (2) extraction + XPath + computed styles, (3) hover/drag-drop/iframe/Shadow DOM/headful mode.

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| BRPI-01 | Click (left, right, double) with coordinate and selector targeting | `Input.dispatchMouseEvent` with types `mousePressed`/`mouseReleased`, `button` param for left/right/middle, `clickCount` for double-click. Target via `ElementHandle.bounding_box().center()` for coordinates. Auto-wait via existing `wait_for_actionable()`. |
| BRPI-02 | Type text with configurable keystroke delay | `Input.dispatchKeyEvent` with `keyDown`/`char`/`keyUp` sequence per character. `Input.insertText` for fast bulk insert. Configurable delay via `tokio::time::sleep` between keystrokes. Focus element first via `DOM.focus`. |
| BRPI-03 | Select dropdown options by value, label, or index | `Runtime.callFunctionOn` on the `<select>` ElementHandle: set `.value`, `.selectedIndex`, or match by label text. Dispatch `input` and `change` events via JS to trigger frameworks. |
| BRPI-04 | File upload via input element | `DOM.setFileInputFiles` with `objectId` from ElementHandle. Requires array of file path strings. For file chooser dialogs: `Page.setInterceptFileChooserDialog(enabled: true)` + listen for `Page.fileChooserOpened` event. |
| BRPI-05 | Keyboard shortcuts and key combinations | `Input.dispatchKeyEvent` with `modifiers` bitfield (Alt=1, Ctrl=2, Meta=4, Shift=8). Send `keyDown` for modifier, `keyDown`/`keyUp` for key, then `keyUp` for modifier. `windowsVirtualKeyCode` needed for special keys. |
| BRPI-06 | Mouse hover, drag-and-drop | Hover: `Input.dispatchMouseEvent(type: "mouseMoved", x, y)`. Drag-and-drop: `Input.setInterceptDrags(enabled: true)` then `Input.dispatchDragEvent` with `dragEnter`/`dragOver`/`drop` types. Both experimental but stable in Chrome 132+. |
| BRPI-07 | Scroll (to element, by pixels, to bottom) | Three approaches: (1) `DOM.scrollIntoViewIfNeeded(objectId)` for scroll-to-element, (2) `Input.dispatchMouseEvent(type: "mouseWheel", deltaX, deltaY)` for pixel scroll, (3) `Runtime.callFunctionOn("function() { window.scrollTo(0, document.body.scrollHeight) }")` for scroll-to-bottom. |
| BRPI-08 | Full iframe traversal (enter iframe, interact, exit) | Two approaches based on iframe type: (a) Same-process: use `Runtime.executionContextCreated` events to track iframe contexts, evaluate with `contextId`. (b) Out-of-process (OOPIF): `Page.getFrameTree` to discover frames, `DOM.getFrameOwner(frameId)` to get owner node, `Target.attachToTarget(targetId, flatten: true)` to get iframe session. Create child `Page` with iframe's `session_id`. |
| BRPI-09 | Shadow DOM element access | `DOM.getDocument(depth: -1, pierce: true)` to get full DOM including shadow roots. `DOM.describeNode(nodeId, depth: 0, pierce: true)` returns `node.shadowRoots[]`. Query within shadow root via `DOM.querySelector(nodeId: shadowRoot.nodeId, selector)`. Alternative: `Runtime.callFunctionOn("function() { return this.shadowRoot.querySelector('...') }")` for open shadow roots. |
| BREX-01 | CSS selector queries return typed element handles | Already implemented: `Page.query_selector()` returns `Option<ElementHandle>` via `Runtime.evaluate("document.querySelector('...')")` with `returnByValue: false` to get `objectId`. |
| BREX-02 | XPath selector queries return typed element handles | `Runtime.evaluate` with `document.evaluate(xpath, document, null, XPathResult.FIRST_ORDERED_NODE_TYPE, null).singleNodeValue` for single, `XPathResult.ORDERED_NODE_ITERATOR_TYPE` for multiple. Return `objectId` to create `ElementHandle`. |
| BREX-03 | Element text content, attributes, inner HTML extractable without JS eval | Already implemented: `ElementHandle.text()`, `attribute(name)`, `inner_html()` all use `Runtime.callFunctionOn` with `returnByValue: true`. Note: these use Runtime.callFunctionOn (executing JS on a specific object), NOT raw `Runtime.evaluate` -- this is structured, scoped, and does not expose arbitrary JS eval to the Tallow user. |
| BREX-04 | Selector chaining (nested selectors within element scope) | `Runtime.callFunctionOn(objectId, "function() { return this.querySelector('nested-selector') }", returnByValue: false)` returns new `objectId` for nested element. Chain: parent `ElementHandle` produces child `ElementHandle`. |
| BREX-05 | `select_all` returns typed array of element handles | Already implemented: `Page.query_selector_all()` returns `Vec<ElementHandle>` via `Runtime.evaluate("document.querySelectorAll('...')")` then `Runtime.getProperties` to iterate NodeList. |
| BREX-06 | Element visibility, bounding box, and computed styles accessible | Visibility + bounding box already implemented in `ElementHandle`. Computed styles: `CSS.enable()` then `CSS.getComputedStyleForNode(nodeId)` returns `Vec<CSSComputedStyleProperty { name, value }>`. Need `DOM.resolveNode(objectId)` to get `nodeId` from `objectId` for CSS domain calls. Alternative: `Runtime.callFunctionOn("function() { return window.getComputedStyle(this).getPropertyValue('color') }")`. |
| BRTD-01 | Headless mode (default) and headful mode switching | `BrowserConfig.headless` field already exists (default: `true`). When `true`, launches with `--headless=new`. When `false`, omits the flag. No runtime switching needed (Chrome cannot switch headless/headful after launch). Expose in Tallow syntax as `Browser { headless: false }`. |
</phase_requirements>

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| (none new) | - | All Phase 2 work uses existing deps | CDP Input/DOM/CSS/Page domains are all accessed via existing `CdpClient.send_command_with_session()` over the WebSocket already established in Phase 1. No new Rust crates needed. |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| serde_json | 1.x (existing) | Construct CDP command params | Every CDP call uses `json!({...})` for params |
| tokio | 1.x (existing) | Async sleep for keystroke delays, timeouts | Type delay between keystrokes, scroll animation delays |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Runtime.callFunctionOn for dropdown select | DOM.querySelector + custom node manipulation | callFunctionOn is simpler -- single call sets value and dispatches events. DOM-level approach needs multiple round-trips. |
| Runtime.evaluate for XPath | DOM.performSearch | DOM.performSearch is experimental, cannot scope to a context node (no relative XPath like `.//div`), requires separate getSearchResults call. Runtime.evaluate with document.evaluate() is more flexible. |
| DOM.describeNode(pierce:true) for Shadow DOM | Runtime.callFunctionOn with `this.shadowRoot` | Both work for open shadow roots. `describeNode(pierce:true)` also works for closed shadow roots (CDP sees everything). Use describeNode for closed, callFunctionOn for open. |

**Installation:**
```toml
# No new dependencies needed -- Phase 2 uses only existing crates from Phase 1
```

## Architecture Patterns

### Recommended Project Structure
```
src/browser/
├── mod.rs           # Add new re-exports
├── cdp.rs           # Unchanged (existing CDP client)
├── process.rs       # Minor: expose headful launch config
├── page.rs          # Extended: XPath queries, iframe traversal, scroll, frame tree
├── element.rs       # Extended: click, type, select, file upload, hover, drag, computed styles
├── interaction.rs   # NEW: Input domain helpers (mouse event builder, key event builder, drag builder)
├── frame.rs         # NEW: Frame/FrameTree types, iframe session management, frame context tracking
├── error.rs         # Extended: new error variants (FileNotFound, IframeAccessDenied, ShadowRootNotFound)
├── download.rs      # Unchanged
├── robots.rs        # Unchanged
└── retry.rs         # Unchanged
```

### Pattern 1: Input Event Dispatch via Element Center
**What:** All interaction methods on ElementHandle (click, hover, type) first resolve the element's center coordinates via bounding_box(), then dispatch CDP Input events at those coordinates. Auto-wait for actionability is called before every interaction.
**When to use:** Every click, type, hover operation.
**Example:**
```rust
// In element.rs
impl ElementHandle {
    pub async fn click(&self, options: ClickOptions) -> Result<(), BrowserError> {
        // 1. Auto-wait for actionability
        self.wait_for_actionable(Duration::from_secs(30)).await?;

        // 2. Scroll into view
        self.scroll_into_view().await?;

        // 3. Get center coordinates
        let bbox = self.bounding_box().await?
            .ok_or(BrowserError::ElementNotFound { selector: "(element has no bounding box)".into() })?;
        let (x, y) = bbox.center();

        // 4. Move mouse to element
        self.dispatch_mouse_event("mouseMoved", x, y, "none", 0, options.modifiers).await?;

        // 5. Press
        self.dispatch_mouse_event("mousePressed", x, y, &options.button, options.click_count, options.modifiers).await?;

        // 6. Release
        self.dispatch_mouse_event("mouseReleased", x, y, &options.button, options.click_count, options.modifiers).await?;

        Ok(())
    }

    async fn dispatch_mouse_event(
        &self, event_type: &str, x: f64, y: f64,
        button: &str, click_count: u32, modifiers: u32
    ) -> Result<(), BrowserError> {
        self.client.send_command_with_session(
            "Input.dispatchMouseEvent",
            Some(json!({
                "type": event_type,
                "x": x, "y": y,
                "button": button,
                "clickCount": click_count,
                "modifiers": modifiers
            })),
            &self.session_id,
        ).await?;
        Ok(())
    }
}
```

### Pattern 2: Keystroke Sequence with Delay
**What:** Typing text involves focusing the element, then sending keyDown/char/keyUp triplets per character with configurable delay between each.
**When to use:** `ElementHandle.type_text()` and keyboard shortcut dispatch.
**Example:**
```rust
impl ElementHandle {
    pub async fn type_text(&self, text: &str, delay_ms: Option<u64>) -> Result<(), BrowserError> {
        // Focus the element first
        self.focus().await?;

        let delay = delay_ms.unwrap_or(0);
        for ch in text.chars() {
            let text_str = ch.to_string();

            // keyDown
            self.client.send_command_with_session(
                "Input.dispatchKeyEvent",
                Some(json!({
                    "type": "keyDown",
                    "text": text_str,
                    "key": text_str,
                })),
                &self.session_id,
            ).await?;

            // char (generates text input)
            self.client.send_command_with_session(
                "Input.dispatchKeyEvent",
                Some(json!({
                    "type": "char",
                    "text": text_str,
                })),
                &self.session_id,
            ).await?;

            // keyUp
            self.client.send_command_with_session(
                "Input.dispatchKeyEvent",
                Some(json!({
                    "type": "keyUp",
                    "key": text_str,
                })),
                &self.session_id,
            ).await?;

            if delay > 0 {
                tokio::time::sleep(Duration::from_millis(delay)).await;
            }
        }
        Ok(())
    }

    async fn focus(&self) -> Result<(), BrowserError> {
        self.call_function_on("function() { this.focus(); }").await?;
        Ok(())
    }
}
```

### Pattern 3: XPath via Runtime.evaluate
**What:** XPath queries use `document.evaluate()` via Runtime.evaluate, returning remote object references that become ElementHandles.
**When to use:** `Page.query_xpath()` and `Page.query_xpath_all()`.
**Example:**
```rust
impl Page {
    pub async fn query_xpath(&self, expression: &str) -> Result<Option<ElementHandle>, BrowserError> {
        let escaped = escape_js_string(expression);
        let js = format!(
            "document.evaluate('{escaped}', document, null, \
             XPathResult.FIRST_ORDERED_NODE_TYPE, null).singleNodeValue"
        );
        let result = self.client.send_command_with_session(
            "Runtime.evaluate",
            Some(json!({"expression": js, "returnByValue": false})),
            &self.session_id,
        ).await?;

        // Same objectId extraction pattern as query_selector
        let obj = result.get("result").unwrap_or(&Value::Null);
        let obj_type = obj.get("type").and_then(|v| v.as_str()).unwrap_or("");
        let subtype = obj.get("subtype").and_then(|v| v.as_str()).unwrap_or("");

        if obj_type == "object" && subtype != "null" {
            if let Some(object_id) = obj.get("objectId").and_then(|v| v.as_str()) {
                return Ok(Some(ElementHandle {
                    client: self.client.clone(),
                    session_id: self.session_id.clone(),
                    remote_object_id: object_id.to_string(),
                }));
            }
        }
        Ok(None)
    }
}
```

### Pattern 4: Shadow DOM Piercing via describeNode
**What:** Access elements inside shadow DOMs (open or closed) by using DOM.describeNode with `pierce: true` to get shadow root node IDs, then query within them.
**When to use:** `ElementHandle.shadow_root()` and `Page.query_piercing()`.
**Example:**
```rust
impl ElementHandle {
    /// Access the shadow root of this element, if it has one.
    pub async fn shadow_root(&self) -> Result<Option<ShadowRoot>, BrowserError> {
        // Need nodeId for DOM domain calls -- resolve from objectId
        let resolve_result = self.client.send_command_with_session(
            "DOM.resolveNode",
            // Actually we go the other direction: objectId -> describe
            None, // We use describeNode with objectId instead
            &self.session_id,
        ).await;

        // Use DOM.describeNode with objectId
        let desc = self.client.send_command_with_session(
            "DOM.describeNode",
            Some(json!({
                "objectId": self.remote_object_id,
                "depth": 0,
                "pierce": true,
            })),
            &self.session_id,
        ).await?;

        let shadow_roots = desc.get("node")
            .and_then(|n| n.get("shadowRoots"))
            .and_then(|s| s.as_array());

        if let Some(roots) = shadow_roots {
            if let Some(root) = roots.first() {
                let node_id = root.get("nodeId").and_then(|v| v.as_i64()).unwrap_or(0);
                if node_id > 0 {
                    // Resolve nodeId to objectId for ElementHandle
                    let resolved = self.client.send_command_with_session(
                        "DOM.resolveNode",
                        Some(json!({"nodeId": node_id})),
                        &self.session_id,
                    ).await?;
                    let object_id = resolved.get("object")
                        .and_then(|o| o.get("objectId"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    return Ok(Some(ShadowRoot {
                        handle: ElementHandle {
                            client: self.client.clone(),
                            session_id: self.session_id.clone(),
                            remote_object_id: object_id.to_string(),
                        },
                        node_id: node_id as i64,
                    }));
                }
            }
        }
        Ok(None)
    }
}
```

### Pattern 5: Iframe Traversal via Frame Tree
**What:** Navigate the frame tree to find iframes, attach to their targets to get sessions, and create child Page objects scoped to the iframe.
**When to use:** `Page.frames()`, `Page.frame(name_or_url)`, `Page.enter_iframe(selector)`.
**Example:**
```rust
impl Page {
    pub async fn enter_iframe(&self, selector: &str) -> Result<Page, BrowserError> {
        // 1. Find the iframe element
        let iframe = self.query_selector(selector).await?
            .ok_or(BrowserError::ElementNotFound { selector: selector.to_string() })?;

        // 2. Get the frame tree to find matching frameId
        let tree = self.client.send_command_with_session(
            "Page.getFrameTree", None, &self.session_id
        ).await?;

        // 3. Get the iframe's contentDocument frame info
        // Use DOM.describeNode to get the frame owner info
        let desc = self.client.send_command_with_session(
            "DOM.describeNode",
            Some(json!({"objectId": iframe.remote_object_id, "depth": 0})),
            &self.session_id,
        ).await?;

        let frame_id = desc.get("node")
            .and_then(|n| n.get("frameId"))
            .and_then(|v| v.as_str());

        if let Some(fid) = frame_id {
            // Same-process iframe: use execution context
            // Try to find a matching child frame target
            // For OOPIFs, need to attach to the target
            return Ok(Page {
                client: self.client.clone(),
                session_id: self.session_id.clone(), // same session for same-process
                frame_id: fid.to_string(),
                timeout: self.timeout,
            });
        }

        Err(BrowserError::CdpError {
            code: -1,
            message: format!("iframe not found for selector: {selector}"),
        })
    }
}
```

### Pattern 6: Dropdown Selection via JS
**What:** Select dropdown options by setting the value/selectedIndex on the `<select>` element and dispatching change events.
**When to use:** `ElementHandle.select_option()`.
**Example:**
```rust
impl ElementHandle {
    pub async fn select_option(&self, by: SelectBy) -> Result<(), BrowserError> {
        let js = match by {
            SelectBy::Value(val) => {
                let escaped = val.replace('\\', "\\\\").replace('\'', "\\'");
                format!(
                    "function() {{ \
                        this.value = '{escaped}'; \
                        this.dispatchEvent(new Event('input', {{bubbles: true}})); \
                        this.dispatchEvent(new Event('change', {{bubbles: true}})); \
                    }}"
                )
            }
            SelectBy::Index(idx) => {
                format!(
                    "function() {{ \
                        this.selectedIndex = {idx}; \
                        this.dispatchEvent(new Event('input', {{bubbles: true}})); \
                        this.dispatchEvent(new Event('change', {{bubbles: true}})); \
                    }}"
                )
            }
            SelectBy::Label(label) => {
                let escaped = label.replace('\\', "\\\\").replace('\'', "\\'");
                format!(
                    "function() {{ \
                        var opts = this.options; \
                        for (var i = 0; i < opts.length; i++) {{ \
                            if (opts[i].text === '{escaped}') {{ \
                                this.selectedIndex = i; break; \
                            }} \
                        }} \
                        this.dispatchEvent(new Event('input', {{bubbles: true}})); \
                        this.dispatchEvent(new Event('change', {{bubbles: true}})); \
                    }}"
                )
            }
        };
        self.call_function_on(&js).await?;
        Ok(())
    }
}
```

### Anti-Patterns to Avoid
- **Using Input.insertText for everything:** `insertText` bypasses keyDown/keyUp events. Some websites listen for keyDown/keyUp specifically. Use `dispatchKeyEvent` sequence for realistic typing, `insertText` only for bulk/fast input.
- **Dispatching mouse events without scrollIntoView first:** If the element is off-screen, mouse events at its coordinates will miss. Always call `DOM.scrollIntoViewIfNeeded` before `Input.dispatchMouseEvent`.
- **Ignoring the pierce parameter on DOM commands:** Without `pierce: true`, `DOM.getDocument` and `DOM.describeNode` skip shadow roots entirely, making shadow DOM elements invisible.
- **Using DOM.performSearch for XPath:** It cannot be scoped to a context node and requires a separate getSearchResults round-trip. Use `Runtime.evaluate` with `document.evaluate()` instead.
- **Hardcoding modifier keys as numbers:** Define named constants (`MODIFIER_ALT = 1`, `MODIFIER_CTRL = 2`, etc.) to avoid bit-masking errors in key combination dispatch.
- **Creating new sessions for same-process iframes:** Same-process iframes share the parent page's CDP session. Only OOPIFs (out-of-process iframes) need `Target.attachToTarget` for a new session. Check `Page.getFrameTree` first.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Mouse event coordinate calculation | Manual position math | `ElementHandle.bounding_box().center()` + `DOM.scrollIntoViewIfNeeded` | Element may be scrolled off viewport; need viewport-relative coords after scroll |
| Key code mapping (char -> VK code) | Full keycode lookup table | `Input.dispatchKeyEvent` with `text`/`key` params (Chrome resolves codes) | Chrome handles keyIdentifier/code generation from the text+key fields. Only need explicit `windowsVirtualKeyCode` for special keys (Enter=13, Tab=9, Escape=27, arrows). |
| XPath result iteration | Manual snapshot + index walking | Single `Runtime.evaluate` returning array of nodes | `XPathResult.ORDERED_NODE_SNAPSHOT_TYPE` + `snapshotItem(i)` in one JS eval is simpler than the iterator approach |
| Shadow DOM CSS selector piercing | Custom recursive DOM walker | `DOM.describeNode(pierce: true)` | CDP's pierce flag handles all shadow root types (open + closed) in one call |
| Frame tree parsing | Manual tree walk of CDP JSON | Recursive extraction from `Page.getFrameTree` response | Frame tree has well-defined structure with `frame` + `childFrames[]` at each level |

**Key insight:** The CDP protocol already provides high-level commands for most interaction patterns. The complexity is in the correct sequencing (scroll -> wait -> move -> press -> release) and error handling, not in the protocol calls themselves.

## Common Pitfalls

### Pitfall 1: Mouse Click Missing Because Element Not in Viewport
**What goes wrong:** `Input.dispatchMouseEvent` dispatches at the element's absolute coordinates, but CDP expects viewport-relative coordinates. If the element is scrolled off-screen, the click lands on whatever is at those coordinates in the viewport, or misses entirely.
**Why it happens:** `getBoundingClientRect()` returns viewport-relative coordinates, but only if the element has been scrolled into view. An element below the fold will have a `y` value larger than the viewport height.
**How to avoid:** Always call `DOM.scrollIntoViewIfNeeded(objectId)` before getting bounding box coordinates. The scroll ensures the element is in the viewport, and subsequent `getBoundingClientRect()` returns correct viewport-relative coordinates.
**Warning signs:** Clicks "work" on elements at the top of the page but fail on elements further down. Tests pass with short pages but fail with scrollable content.

### Pitfall 2: Type Not Working Because Element Not Focused
**What goes wrong:** `Input.dispatchKeyEvent` sends key events to the currently focused element, not to a specific element. If another element has focus (or nothing does), typed text goes to the wrong place or is lost.
**Why it happens:** CDP's Input domain dispatches events at the page level, not element level. The browser routes them to the focused element.
**How to avoid:** Always call `element.focus()` (via `Runtime.callFunctionOn("function() { this.focus() }")`) before dispatching key events. For contenteditable elements, also click to place the cursor.
**Warning signs:** Typed text appears in a different input field or doesn't appear at all. Works in isolation but fails when multiple input fields exist on the page.

### Pitfall 3: Dropdown Change Event Not Firing
**What goes wrong:** Setting `<select>.value` via JavaScript doesn't trigger the `change` event. React/Vue/Angular listeners don't detect the change, so form state doesn't update.
**Why it happens:** Programmatically setting `.value` doesn't fire DOM events. Frameworks rely on the `change` event to update their internal state.
**How to avoid:** After setting the value, explicitly dispatch both `input` and `change` events with `{bubbles: true}`. Some React apps require additionally setting the native input value setter: `Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set.call(el, newValue)`.
**Warning signs:** Dropdown visually changes but form submission sends the old value. Works on vanilla HTML but fails with React/Vue apps.

### Pitfall 4: Shadow DOM querySelector Returns Null
**What goes wrong:** `DOM.querySelector` with a regular CSS selector returns nothing even though the element exists, because it's inside a shadow root.
**Why it happens:** Shadow DOM creates an encapsulated subtree. Standard `querySelector` on the document root can't see into shadow boundaries.
**How to avoid:** Use `DOM.describeNode(pierce: true)` to discover shadow roots, then `DOM.querySelector(nodeId: shadowRoot.nodeId, selector)` to query within the shadow boundary. For open shadow roots, `Runtime.callFunctionOn("function() { return this.shadowRoot.querySelector('...') }")` also works.
**Warning signs:** Element clearly visible in the browser but selector returns null. The element is inside a web component (custom element tags like `<my-component>`).

### Pitfall 5: OOPIF iframe Commands Fail with Wrong Session
**What goes wrong:** CDP commands sent to a Page's session fail with "target not found" or return empty results when the target element is in a cross-origin iframe.
**Why it happens:** Cross-origin iframes (OOPIFs) run in separate renderer processes with their own CDP sessions. The parent page's session cannot directly access OOPIF content.
**How to avoid:** Use `Page.getFrameTree` to discover all frames. For OOPIFs, use `Target.attachToTarget(targetId, flatten: true)` to get the iframe's own `sessionId`. Create a child `Page` object with this session ID and send commands through it.
**Warning signs:** Works for same-origin iframes but fails for cross-origin. "Could not find node with given id" errors when targeting iframe content.

### Pitfall 6: File Upload Fails Silently
**What goes wrong:** `DOM.setFileInputFiles` succeeds (no error) but the file is not actually set on the input element.
**Why it happens:** The `<input type="file">` element must be found by nodeId/backendNodeId/objectId, and the file paths must be absolute paths accessible to the browser process. Relative paths silently fail.
**How to avoid:** Always use absolute file paths. Resolve paths before passing to `DOM.setFileInputFiles`. For file chooser dialogs (triggered by non-input-element clicks), use `Page.setInterceptFileChooserDialog` + listen for `Page.fileChooserOpened` event + `DOM.setFileInputFiles` with the backendNodeId from the event.
**Warning signs:** No error returned but file name doesn't appear in the input. Works locally but fails in CI/Docker (path differences).

### Pitfall 7: Headless/Headful Cannot Switch at Runtime
**What goes wrong:** Developer expects to toggle between headless and headful mode while the browser is running.
**Why it happens:** Headless mode is a Chrome launch flag (`--headless=new`). It determines the rendering pipeline at startup and cannot be changed after launch.
**How to avoid:** Document that headless/headful is a launch-time setting on `BrowserConfig`. To switch modes, close the current browser and launch a new one. Tallow's `Browser { headless: false }` creates a visible browser window from the start.
**Warning signs:** Attempting to call a "setHeadless" method that doesn't exist.

## Code Examples

Verified patterns from CDP protocol documentation:

### Click with Auto-Wait
```rust
// Source: CDP Input domain + existing ElementHandle
pub struct ClickOptions {
    pub button: String,       // "left", "right", "middle"
    pub click_count: u32,     // 1 for single, 2 for double
    pub modifiers: u32,       // Alt=1, Ctrl=2, Meta=4, Shift=8
}

impl Default for ClickOptions {
    fn default() -> Self {
        Self { button: "left".into(), click_count: 1, modifiers: 0 }
    }
}

impl ElementHandle {
    pub async fn click(&self, options: ClickOptions) -> Result<(), BrowserError> {
        self.wait_for_actionable(Duration::from_secs(30)).await?;
        self.scroll_into_view().await?;
        let bbox = self.bounding_box().await?
            .ok_or(BrowserError::ElementNotFound { selector: "(no bbox)".into() })?;
        let (x, y) = bbox.center();

        // mouseMoved -> mousePressed -> mouseReleased
        for (event_type, click_count) in [
            ("mouseMoved", 0),
            ("mousePressed", options.click_count),
            ("mouseReleased", options.click_count),
        ] {
            self.client.send_command_with_session(
                "Input.dispatchMouseEvent",
                Some(json!({
                    "type": event_type,
                    "x": x, "y": y,
                    "button": options.button,
                    "clickCount": click_count,
                    "modifiers": options.modifiers
                })),
                &self.session_id,
            ).await?;
        }
        Ok(())
    }

    async fn scroll_into_view(&self) -> Result<(), BrowserError> {
        self.call_function_on(
            "function() { this.scrollIntoViewIfNeeded ? this.scrollIntoViewIfNeeded(true) : this.scrollIntoView({block: 'center'}); }"
        ).await?;
        Ok(())
    }
}
```

### File Upload via DOM.setFileInputFiles
```rust
// Source: CDP DOM domain - setFileInputFiles
impl ElementHandle {
    pub async fn upload_files(&self, paths: &[&str]) -> Result<(), BrowserError> {
        // Resolve to absolute paths
        let abs_paths: Vec<String> = paths.iter().map(|p| {
            std::path::Path::new(p).canonicalize()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|_| p.to_string())
        }).collect();

        self.client.send_command_with_session(
            "DOM.setFileInputFiles",
            Some(json!({
                "files": abs_paths,
                "objectId": self.remote_object_id,
            })),
            &self.session_id,
        ).await?;
        Ok(())
    }
}
```

### Keyboard Shortcut (Ctrl+A)
```rust
// Source: CDP Input domain - dispatchKeyEvent with modifiers
const MODIFIER_CTRL: u32 = 2;

impl Page {
    pub async fn keyboard_shortcut(&self, key: &str, modifiers: u32) -> Result<(), BrowserError> {
        // Press modifier
        if modifiers & MODIFIER_CTRL != 0 {
            self.client.send_command_with_session(
                "Input.dispatchKeyEvent",
                Some(json!({"type": "keyDown", "key": "Control", "code": "ControlLeft", "windowsVirtualKeyCode": 17, "modifiers": modifiers})),
                &self.session_id,
            ).await?;
        }

        // Press key
        self.client.send_command_with_session(
            "Input.dispatchKeyEvent",
            Some(json!({"type": "keyDown", "key": key, "modifiers": modifiers})),
            &self.session_id,
        ).await?;

        // Release key
        self.client.send_command_with_session(
            "Input.dispatchKeyEvent",
            Some(json!({"type": "keyUp", "key": key, "modifiers": modifiers})),
            &self.session_id,
        ).await?;

        // Release modifier
        if modifiers & MODIFIER_CTRL != 0 {
            self.client.send_command_with_session(
                "Input.dispatchKeyEvent",
                Some(json!({"type": "keyUp", "key": "Control", "code": "ControlLeft", "windowsVirtualKeyCode": 17})),
                &self.session_id,
            ).await?;
        }
        Ok(())
    }
}
```

### Scroll Operations
```rust
// Source: CDP DOM + Input domains
impl Page {
    /// Scroll element into view
    pub async fn scroll_to_element(&self, selector: &str) -> Result<(), BrowserError> {
        let el = self.wait_for_selector(selector, None).await?;
        el.scroll_into_view().await
    }

    /// Scroll by pixel amount
    pub async fn scroll_by(&self, delta_x: f64, delta_y: f64) -> Result<(), BrowserError> {
        self.client.send_command_with_session(
            "Input.dispatchMouseEvent",
            Some(json!({
                "type": "mouseWheel",
                "x": 0, "y": 0,
                "deltaX": delta_x,
                "deltaY": delta_y,
            })),
            &self.session_id,
        ).await?;
        Ok(())
    }

    /// Scroll to bottom of page
    pub async fn scroll_to_bottom(&self) -> Result<(), BrowserError> {
        self.client.send_command_with_session(
            "Runtime.evaluate",
            Some(json!({
                "expression": "window.scrollTo(0, document.body.scrollHeight)",
            })),
            &self.session_id,
        ).await?;
        Ok(())
    }
}
```

### Drag and Drop
```rust
// Source: CDP Input domain - experimental drag API
impl ElementHandle {
    pub async fn drag_to(&self, target: &ElementHandle) -> Result<(), BrowserError> {
        // 1. Enable drag interception
        self.client.send_command_with_session(
            "Input.setInterceptDrags",
            Some(json!({"enabled": true})),
            &self.session_id,
        ).await?;

        // 2. Get source and target centers
        self.scroll_into_view().await?;
        let src_bbox = self.bounding_box().await?
            .ok_or(BrowserError::ElementNotFound { selector: "(source no bbox)".into() })?;
        let (src_x, src_y) = src_bbox.center();

        target.scroll_into_view().await?;
        let tgt_bbox = target.bounding_box().await?
            .ok_or(BrowserError::ElementNotFound { selector: "(target no bbox)".into() })?;
        let (tgt_x, tgt_y) = tgt_bbox.center();

        // 3. Mouse down on source
        self.dispatch_mouse_event("mousePressed", src_x, src_y, "left", 1, 0).await?;

        // 4. Mouse move to target (generates drag events)
        self.dispatch_mouse_event("mouseMoved", tgt_x, tgt_y, "left", 0, 0).await?;

        // 5. Wait briefly for drag event processing
        tokio::time::sleep(Duration::from_millis(100)).await;

        // 6. Dispatch drag events
        self.client.send_command_with_session(
            "Input.dispatchDragEvent",
            Some(json!({
                "type": "dragEnter",
                "x": tgt_x, "y": tgt_y,
                "data": {"items": [], "dragOperationsMask": 1}
            })),
            &self.session_id,
        ).await?;

        self.client.send_command_with_session(
            "Input.dispatchDragEvent",
            Some(json!({
                "type": "drop",
                "x": tgt_x, "y": tgt_y,
                "data": {"items": [], "dragOperationsMask": 1}
            })),
            &self.session_id,
        ).await?;

        // 7. Release mouse
        self.dispatch_mouse_event("mouseReleased", tgt_x, tgt_y, "left", 1, 0).await?;

        // 8. Disable drag interception
        self.client.send_command_with_session(
            "Input.setInterceptDrags",
            Some(json!({"enabled": false})),
            &self.session_id,
        ).await?;

        Ok(())
    }
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| `DOM.querySelector` for all selectors | `Runtime.evaluate("document.querySelector()")` | Consistent in Playwright/Puppeteer | Runtime.evaluate returns objectId directly; DOM.querySelector returns nodeId requiring resolveNode round-trip |
| Manual mouse event sequences | `Input.dispatchMouseEvent` with clickCount | Always | Chrome handles double-click timing internally when clickCount=2 |
| `--headless` flag (old mode) | `--headless=new` (unified mode, Chrome 112+) | Chrome 112 (2023) | New headless shares full Chrome codebase; old headless removed from Chrome binary since Chrome 132 |
| Old headless via `--headless=old` | `chrome-headless-shell` standalone binary | Chrome 132 (2025) | Old headless-only shell is a separate download via CfT, not part of Chrome binary |
| Separate drag handling with mouse events only | `Input.dispatchDragEvent` + `Input.setInterceptDrags` | Experimental, stable since ~Chrome 100 | Dedicated drag API handles HTML5 drag-and-drop correctly; mouse events alone don't trigger drag events |
| `Page.handleFileChooser` (deprecated) | `Page.setInterceptFileChooserDialog` + `Page.fileChooserOpened` event | Recent Chrome versions | Event-based approach is more reliable; provides backendNodeId of the file input |

**Deprecated/outdated:**
- `DOM.performSearch` for XPath: Still works but experimental and cannot scope to context node. Use `Runtime.evaluate` with `document.evaluate()` instead.
- `Page.handleFileChooser`: Replaced by `Page.setInterceptFileChooserDialog` + event-based flow.
- `--headless=old` Chrome flag: No longer functional since Chrome 132.

## Open Questions

1. **OOPIF detection: how to reliably distinguish same-process from out-of-process iframes**
   - What we know: Same-process iframes share the parent's CDP session. OOPIFs have their own targets and need `Target.attachToTarget`.
   - What's unclear: The exact heuristic to detect which case applies for a given iframe element. `Page.getFrameTree` lists all frames but doesn't explicitly flag OOPIF status.
   - Recommendation: Use `Target.setAutoAttach(autoAttach: true, flatten: true, waitForDebuggerOnStart: false)` on the page session. CDP will automatically emit `Target.attachedToTarget` events for OOPIFs. Track a frame-to-session map. For same-process iframes, use the parent session with the iframe's `executionContextId`.

2. **React/Vue synthetic event handling for dropdown select**
   - What we know: Setting `.value` + dispatching `change` event works for vanilla HTML. React uses synthetic events and may not detect programmatic changes.
   - What's unclear: Whether the `Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set.call()` trick is needed for React 19 in 2026.
   - Recommendation: Implement the simple `.value` + `change` event first. Add the React native setter hack as a fallback if tests reveal issues. This can be a follow-up fix, not a blocker.

3. **Drag-and-drop `DragData.items` population**
   - What we know: `Input.dispatchDragEvent` requires a `data` parameter with `items` array and `dragOperationsMask`.
   - What's unclear: How to populate `DragData.items` correctly for different drag sources (text, files, custom data). The `Input.dragIntercepted` event provides this data when intercepting real drags.
   - Recommendation: For element-to-element drag, use `setInterceptDrags` + capture the `dragIntercepted` event data, then replay with `dispatchDragEvent`. For simple cases, empty items + mask=1 (copy) works.

## Sources

### Primary (HIGH confidence)
- [Chrome DevTools Protocol - Input domain](https://chromedevtools.github.io/devtools-protocol/tot/Input/) - dispatchMouseEvent, dispatchKeyEvent, insertText, dispatchDragEvent, setInterceptDrags params
- [Chrome DevTools Protocol - DOM domain](https://chromedevtools.github.io/devtools-protocol/tot/DOM/) - querySelector, querySelectorAll, describeNode (pierce), setFileInputFiles, scrollIntoViewIfNeeded, getFrameOwner, resolveNode, getDocument, performSearch
- [Chrome DevTools Protocol - Page domain](https://chromedevtools.github.io/devtools-protocol/tot/Page/) - getFrameTree, navigate (frameId), setInterceptFileChooserDialog, fileChooserOpened, createIsolatedWorld
- [Chrome DevTools Protocol - Runtime domain](https://chromedevtools.github.io/devtools-protocol/tot/Runtime/) - evaluate (contextId), callFunctionOn (objectId), getProperties, executionContextCreated event
- [Chrome DevTools Protocol - CSS domain](https://chromedevtools.github.io/devtools-protocol/tot/CSS/) - getComputedStyleForNode, CSSComputedStyleProperty structure
- [Chrome DevTools Protocol - Target domain](https://chromedevtools.github.io/devtools-protocol/tot/Target/) - setAutoAttach, attachToTarget (flatten), attachedToTarget event

### Secondary (MEDIUM confidence)
- [Piercing the Shadow Root Using CDP](https://yotam.net/posts/piercing-the-shadow-root-using-cdp/) - describeNode(pierce:true) + shadowRoots array pattern with code example
- [Chrome Headless mode docs](https://developer.chrome.com/docs/chromium/headless) - --headless=new flag, chrome-headless-shell binary, Chrome 132 changes
- [Removing --headless=old from Chrome](https://developer.chrome.com/blog/removing-headless-old-from-chrome) - Chrome 132 removed old headless from main binary
- [Playwright Actions docs](https://playwright.dev/docs/input) - selectOption, dispatchEvent, file upload patterns
- [Playwright Frames docs](https://playwright.dev/docs/frames) - frameLocator, contentFrame patterns
- [Stagehand iframe handling](https://www.browserbase.com/blog/taming-iframes-a-stagehand-update) - Frame session tracking via WeakMap, globally unique IDs for cross-frame node identification

### Tertiary (LOW confidence)
- DragData.items exact population requirements for different drag sources: not fully documented in CDP spec
- React 19 synthetic event compatibility with programmatic .value set: needs runtime testing

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - No new deps needed; all Phase 2 uses existing CDP client from Phase 1. CDP protocol is well-documented and stable.
- Architecture: HIGH - All patterns verified against CDP protocol documentation. Code examples use the exact parameter names and types from the official spec. Existing codebase patterns (send_command_with_session, call_function_on, objectId tracking) directly extend to all Phase 2 operations.
- Pitfalls: HIGH - Pitfalls sourced from CDP protocol semantics (viewport-relative coords, focus-based key dispatch, shadow DOM boundaries, OOPIF sessions), verified against Playwright documentation and real-world CDP usage patterns.

**Research date:** 2026-03-03
**Valid until:** 2026-04-03 (CDP protocol is stable; changes are additive, not breaking)
