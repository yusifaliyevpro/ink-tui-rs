use crate::app::use_app;
use crate::runtime::{EveryRender, Ref, use_insertion_effect, use_ref};
use crate::terminal::CursorPosition;

/// Places the terminal's cursor. Returned by [`use_cursor`].
#[derive(Clone, Copy, PartialEq)]
pub struct Cursor(Ref<Option<CursorPosition>>);

impl Cursor {
    /// Show the cursor at a position, or hide it with `None`. Call it while rendering.
    pub fn set_cursor_position(self, position: impl Into<Option<CursorPosition>>) {
        self.0.set(position.into());
    }
}

/// Show the terminal's cursor in the app, relative to its top left corner.
///
/// Text inputs need this for input methods, which show their suggestions next to the cursor.
///
/// ```
/// use ink_tui::prelude::*;
/// use ink_tui::ansi::string_width;
///
/// #[component]
/// fn Prompt(text: String) -> Element {
///     let cursor = use_cursor();
///     cursor.set_cursor_position(CursorPosition { x: 2 + string_width(&text), y: 0 });
///     jsx! { <Text>"> " {text}</Text> }
/// }
/// ```
pub fn use_cursor() -> Cursor {
    let app = use_app();
    let position = use_ref(None);
    // Takes effect together with the render it belongs to, and never for one that is thrown away.
    use_insertion_effect(
        move || {
            let ink = app.ink()?;
            ink.set_cursor_position(position.current());
            Some(move || ink.set_cursor_position(None))
        },
        EveryRender,
    );
    Cursor(position)
}
