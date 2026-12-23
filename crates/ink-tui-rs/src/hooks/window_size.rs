use crate::app::use_app;
use crate::runtime::{use_effect, use_state};
use crate::terminal::{WindowSize, system};

/// The size of the terminal. The component renders again when it changes.
///
/// ```
/// use ink_tui::prelude::*;
///
/// #[component]
/// fn FullScreen() -> Element {
///     let WindowSize { columns, rows } = use_window_size();
///     jsx! { <Box width={columns} height={rows}><Text>"Hello"</Text></Box> }
/// }
/// ```
pub fn use_window_size() -> WindowSize {
    let app = use_app();
    let (size, set_size) = use_state(|| match app.ink() {
        Some(ink) => ink.window_size(),
        None => {
            let (columns, rows) = system::size().unwrap_or((80, 24));
            WindowSize { columns, rows }
        }
    });
    use_effect(
        move || {
            let ink = app.ink()?;
            let listener = ink.resize_listeners.add(move |size| set_size.set(*size));
            // It may have changed since the component rendered.
            set_size.set(ink.window_size());
            Some(move || ink.resize_listeners.remove(listener))
        },
        app,
    );
    size
}
