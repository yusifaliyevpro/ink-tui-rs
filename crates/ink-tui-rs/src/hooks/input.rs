use crate::app::use_app;
use crate::error::Result;
use crate::input::{Key, describe};
use crate::runtime::{runtime, use_callback, use_effect};

/// Options for [`use_input_with`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct InputOptions {
    /// Whether the handler gets input. Useful with several handlers, to have only one react.
    pub is_active: bool,
}

impl Default for InputOptions {
    fn default() -> Self {
        Self { is_active: true }
    }
}

/// Options for [`use_paste_with`].
pub type PasteOptions = InputOptions;

/// Handle key presses.
///
/// The handler gets the text that was typed and the [`Key`]. The text is empty for keys such as the
/// arrows. Text that arrives in one piece, like a paste, is passed on in one call.
///
/// ```
/// use ink_tui::prelude::*;
///
/// #[component]
/// fn Player() -> Element {
///     let (x, set_x) = use_state(|| 0);
///     use_input(move |input, key| {
///         if input == "h" || key.left_arrow {
///             set_x.update(|x| x - 1);
///         }
///         if input == "l" || key.right_arrow {
///             set_x.update(|x| x + 1);
///         }
///     });
///     jsx! { <Text>{x}</Text> }
/// }
/// ```
///
/// The app fails if its input is not a terminal. Check [`Stdin::is_raw_mode_supported`] first to
/// support that too.
///
/// [`Stdin::is_raw_mode_supported`]: crate::Stdin::is_raw_mode_supported
pub fn use_input(handler: impl Fn(&str, Key) + 'static) {
    use_input_with(handler, InputOptions::default());
}

/// Like [`use_input`], with options.
///
/// ```
/// # use ink_tui::prelude::*;
/// # #[component]
/// # fn Example(is_open: bool) -> Element {
/// use_input_with(|input, _| { /* ... */ }, InputOptions { is_active: is_open });
/// # jsx! {}
/// # }
/// ```
pub fn use_input_with(handler: impl Fn(&str, Key) + 'static, options: InputOptions) {
    let InputOptions { is_active } = options;
    let app = use_app();
    use_effect(
        move || -> Result<_> {
            let Some(ink) = app.ink().filter(|_| is_active) else { return Ok(None) };
            ink.set_raw_mode(true)?;
            Ok(Some(move || {
                let _ = ink.set_raw_mode(false);
            }))
        },
        (is_active, app),
    );

    let handler = use_callback(move |input: String, key: Key| handler(&input, key));
    use_effect(
        move || {
            let ink = app.ink().filter(|_| is_active)?;
            let exits_on_ctrl_c = ink.options.exit_on_ctrl_c;
            let listener = ink.input.key_listeners.add(move |keypress| {
                if exits_on_ctrl_c && keypress.ctrl && keypress.name == "c" && !keypress.is_release() {
                    return;
                }
                let (input, key) = describe(keypress);
                // Shown before the next key press is handled.
                runtime().with_discrete_priority(|| handler.call(input, key));
            });
            Some(move || ink.input.key_listeners.remove(listener))
        },
        (is_active, app),
    );
}

/// Handle pasted text.
///
/// While it is used, pastes arrive in one piece, with all line breaks, and [`use_input`] doesn't get
/// them.
///
/// ```
/// use ink_tui::prelude::*;
///
/// #[component]
/// fn Editor() -> Element {
///     let (text, set_text) = use_state(String::new);
///     use_paste(move |pasted| {
///         let pasted = pasted.to_owned();
///         set_text.update(move |text| text + &pasted);
///     });
///     jsx! { <Text>{text}</Text> }
/// }
/// ```
pub fn use_paste(handler: impl Fn(&str) + 'static) {
    use_paste_with(handler, PasteOptions::default());
}

/// Like [`use_paste`], with options.
pub fn use_paste_with(handler: impl Fn(&str) + 'static, options: PasteOptions) {
    let PasteOptions { is_active } = options;
    let app = use_app();
    use_effect(
        move || -> Result<_> {
            let Some(ink) = app.ink().filter(|_| is_active) else { return Ok(None) };
            ink.set_raw_mode(true)?;
            ink.set_bracketed_paste_mode(true);
            Ok(Some(move || {
                let _ = ink.set_raw_mode(false);
                ink.set_bracketed_paste_mode(false);
            }))
        },
        (is_active, app),
    );

    let handler = use_callback(move |text: String| handler(&text));
    use_effect(
        move || {
            let ink = app.ink().filter(|_| is_active)?;
            let listener = ink.input.paste_listeners.add(move |text| {
                runtime().with_discrete_priority(|| handler.call(text.to_owned()));
            });
            Some(move || ink.input.paste_listeners.remove(listener))
        },
        (is_active, app),
    );
}
