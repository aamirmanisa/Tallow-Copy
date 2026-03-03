//! Interaction types for browser element and page operations.
//!
//! Provides types and constants for click operations, dropdown selection,
//! keyboard modifiers, and special key code mapping.

/// Options for click operations.
#[derive(Debug, Clone)]
pub struct ClickOptions {
    /// Which mouse button to use.
    pub button: MouseButton,
    /// Number of clicks: 1=single, 2=double, 3=triple.
    pub click_count: u32,
    /// Bitfield of active modifiers: Alt=1, Ctrl=2, Meta=4, Shift=8.
    pub modifiers: u32,
}

impl Default for ClickOptions {
    fn default() -> Self {
        ClickOptions {
            button: MouseButton::Left,
            click_count: 1,
            modifiers: 0,
        }
    }
}

/// Mouse button for click operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

impl MouseButton {
    /// Returns the CDP string representation of this button.
    pub fn as_str(&self) -> &'static str {
        match self {
            MouseButton::Left => "left",
            MouseButton::Right => "right",
            MouseButton::Middle => "middle",
        }
    }
}

/// How to select a dropdown option.
#[derive(Debug, Clone)]
pub enum SelectBy {
    /// Select by the `value` attribute of the option.
    Value(String),
    /// Select by numeric index (0-based).
    Index(usize),
    /// Select by visible text label.
    Label(String),
}

/// Keyboard modifier: Alt key.
pub const MODIFIER_ALT: u32 = 1;
/// Keyboard modifier: Ctrl key.
pub const MODIFIER_CTRL: u32 = 2;
/// Keyboard modifier: Meta key (Cmd on macOS, Win on Windows).
pub const MODIFIER_META: u32 = 4;
/// Keyboard modifier: Shift key.
pub const MODIFIER_SHIFT: u32 = 8;

/// Map special key names to their Windows virtual key codes.
///
/// Returns `None` for regular character keys.
pub fn special_key_code(key: &str) -> Option<u32> {
    match key {
        "Backspace" => Some(8),
        "Tab" => Some(9),
        "Enter" => Some(13),
        "Shift" => Some(16),
        "Control" => Some(17),
        "Alt" => Some(18),
        "Escape" => Some(27),
        "Space" | " " => Some(32),
        "PageUp" => Some(33),
        "PageDown" => Some(34),
        "End" => Some(35),
        "Home" => Some(36),
        "ArrowLeft" => Some(37),
        "ArrowUp" => Some(38),
        "ArrowRight" => Some(39),
        "ArrowDown" => Some(40),
        "Delete" => Some(46),
        "F1" => Some(112),
        "F2" => Some(113),
        "F3" => Some(114),
        "F4" => Some(115),
        "F5" => Some(116),
        "F6" => Some(117),
        "F7" => Some(118),
        "F8" => Some(119),
        "F9" => Some(120),
        "F10" => Some(121),
        "F11" => Some(122),
        "F12" => Some(123),
        _ => None,
    }
}

/// Build the JavaScript function string for a SelectBy variant.
///
/// The returned JS function is designed to be called via `Runtime.callFunctionOn`
/// on a `<select>` element. It sets the value and dispatches input + change events.
pub fn select_js_function(by: &SelectBy) -> String {
    match by {
        SelectBy::Value(val) => {
            let escaped = val.replace('\\', "\\\\").replace('\'', "\\'");
            format!(
                "function() {{ this.value = '{}'; this.dispatchEvent(new Event('input', {{bubbles: true}})); this.dispatchEvent(new Event('change', {{bubbles: true}})); }}",
                escaped
            )
        }
        SelectBy::Index(idx) => {
            format!(
                "function() {{ this.selectedIndex = {}; this.dispatchEvent(new Event('input', {{bubbles: true}})); this.dispatchEvent(new Event('change', {{bubbles: true}})); }}",
                idx
            )
        }
        SelectBy::Label(label) => {
            let escaped = label.replace('\\', "\\\\").replace('\'', "\\'");
            format!(
                "function() {{ for (var i = 0; i < this.options.length; i++) {{ if (this.options[i].text === '{}') {{ this.selectedIndex = i; break; }} }} this.dispatchEvent(new Event('input', {{bubbles: true}})); this.dispatchEvent(new Event('change', {{bubbles: true}})); }}",
                escaped
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_click_options_default() {
        let opts = ClickOptions::default();
        assert_eq!(opts.button, MouseButton::Left);
        assert_eq!(opts.click_count, 1);
        assert_eq!(opts.modifiers, 0);
    }

    #[test]
    fn test_mouse_button_as_str_left() {
        assert_eq!(MouseButton::Left.as_str(), "left");
    }

    #[test]
    fn test_mouse_button_as_str_right() {
        assert_eq!(MouseButton::Right.as_str(), "right");
    }

    #[test]
    fn test_mouse_button_as_str_middle() {
        assert_eq!(MouseButton::Middle.as_str(), "middle");
    }

    #[test]
    fn test_modifier_constants() {
        assert_eq!(MODIFIER_ALT, 1);
        assert_eq!(MODIFIER_CTRL, 2);
        assert_eq!(MODIFIER_META, 4);
        assert_eq!(MODIFIER_SHIFT, 8);
    }

    #[test]
    fn test_modifier_combinations() {
        // Ctrl+Shift
        let mods = MODIFIER_CTRL | MODIFIER_SHIFT;
        assert_eq!(mods, 10);
        assert!(mods & MODIFIER_CTRL != 0);
        assert!(mods & MODIFIER_SHIFT != 0);
        assert!(mods & MODIFIER_ALT == 0);
        assert!(mods & MODIFIER_META == 0);
    }

    #[test]
    fn test_special_key_code_enter() {
        assert_eq!(special_key_code("Enter"), Some(13));
    }

    #[test]
    fn test_special_key_code_tab() {
        assert_eq!(special_key_code("Tab"), Some(9));
    }

    #[test]
    fn test_special_key_code_escape() {
        assert_eq!(special_key_code("Escape"), Some(27));
    }

    #[test]
    fn test_special_key_code_backspace() {
        assert_eq!(special_key_code("Backspace"), Some(8));
    }

    #[test]
    fn test_special_key_code_delete() {
        assert_eq!(special_key_code("Delete"), Some(46));
    }

    #[test]
    fn test_special_key_code_arrows() {
        assert_eq!(special_key_code("ArrowUp"), Some(38));
        assert_eq!(special_key_code("ArrowDown"), Some(40));
        assert_eq!(special_key_code("ArrowLeft"), Some(37));
        assert_eq!(special_key_code("ArrowRight"), Some(39));
    }

    #[test]
    fn test_special_key_code_f_keys() {
        assert_eq!(special_key_code("F1"), Some(112));
        assert_eq!(special_key_code("F5"), Some(116));
        assert_eq!(special_key_code("F12"), Some(123));
    }

    #[test]
    fn test_special_key_code_navigation() {
        assert_eq!(special_key_code("Home"), Some(36));
        assert_eq!(special_key_code("End"), Some(35));
        assert_eq!(special_key_code("PageUp"), Some(33));
        assert_eq!(special_key_code("PageDown"), Some(34));
    }

    #[test]
    fn test_special_key_code_regular_char() {
        assert_eq!(special_key_code("a"), None);
        assert_eq!(special_key_code("z"), None);
        assert_eq!(special_key_code("1"), None);
    }

    #[test]
    fn test_select_js_function_by_value() {
        let js = select_js_function(&SelectBy::Value("option1".to_string()));
        assert!(js.contains("this.value = 'option1'"));
        assert!(js.contains("dispatchEvent"));
        assert!(js.contains("'input'"));
        assert!(js.contains("'change'"));
    }

    #[test]
    fn test_select_js_function_by_value_escapes_quotes() {
        let js = select_js_function(&SelectBy::Value("it's".to_string()));
        assert!(js.contains("it\\'s"));
    }

    #[test]
    fn test_select_js_function_by_index() {
        let js = select_js_function(&SelectBy::Index(3));
        assert!(js.contains("this.selectedIndex = 3"));
        assert!(js.contains("dispatchEvent"));
    }

    #[test]
    fn test_select_js_function_by_label() {
        let js = select_js_function(&SelectBy::Label("United States".to_string()));
        assert!(js.contains("this.options[i].text === 'United States'"));
        assert!(js.contains("this.selectedIndex = i"));
        assert!(js.contains("dispatchEvent"));
    }

    #[test]
    fn test_select_js_function_by_label_escapes_quotes() {
        let js = select_js_function(&SelectBy::Label("it's a label".to_string()));
        assert!(js.contains("it\\'s a label"));
    }
}
