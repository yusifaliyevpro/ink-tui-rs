//! Port of Ink's `render-to-string`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::app::context::{ROOT, RootNode};
use crate::dom::render::Renderer;
use crate::dom::{Dom, Host, after_commit};
use crate::error::{Error, Result};
use crate::runtime::{IntoElement, RootEvents, runtime};

struct StringHost {
    dom: Rc<RefCell<Dom>>,
    renderer: RefCell<Renderer>,
    columns: usize,
    static_output: RefCell<String>,
}

impl Host for StringHost {
    fn columns(&self) -> usize {
        self.columns
    }

    fn on_static_change(&self) {
        self.static_output.borrow_mut().clear();
    }

    fn on_static_render(&self) {
        let frame = self.renderer.borrow_mut().render(&self.dom.borrow(), false);
        self.static_output.borrow_mut().push_str(&frame.static_output);
    }

    fn on_render(&self) {}
}

/// Render an element to a string that is `columns` wide, without a terminal.
///
/// Useful for tests, documentation and writing output to files.
///
/// ```
/// use ink_tui::prelude::*;
///
/// let output = render_to_string(
///     jsx! {
///         <Box padding={1}>
///             <Text>"Hello World"</Text>
///         </Box>
///     },
///     40,
/// )?;
/// assert_eq!(output, "\n Hello World\n");
/// # Ok::<(), Error>(())
/// ```
///
/// - Hooks that need a terminal, such as [`use_input`](crate::use_input), do nothing.
/// - State set in [`use_layout_effect`](crate::use_layout_effect) shows up in the output, state set
///   in [`use_effect`](crate::use_effect) does not.
/// - `<Static>` items come before everything else.
///
/// # Errors
///
/// When a component fails and no `<ErrorBoundary>` handles it.
pub fn render_to_string(element: impl IntoElement, columns: usize) -> Result<String> {
    let dom = Rc::new(RefCell::new(Dom::new()));
    let host = Rc::new(StringHost {
        dom: Rc::clone(&dom),
        renderer: RefCell::default(),
        columns,
        static_output: RefCell::default(),
    });
    let error: Rc<Cell<Option<Error>>> = Rc::default();
    let events = RootEvents {
        on_commit: {
            let host = Rc::clone(&host);
            std::boxed::Box::new(move || after_commit(&host.dom, &*host))
        },
        on_uncaught: {
            let first = Rc::clone(&error);
            std::boxed::Box::new(move |error| first.set(first.take().or(Some(error))))
        },
    };

    let rt = runtime();
    let root = rt.create_root(Rc::clone(&dom), false, events);
    rt.update_root_sync(&root, ROOT.provider(Some(RootNode::new(&dom)), element));
    let frame = host.renderer.borrow_mut().render(&dom.borrow(), false);
    let mut output = host.static_output.take();
    rt.remove_root(&root);

    if let Some(error) = error.take() {
        return Err(error);
    }
    if frame.height > 0 {
        output.push_str(&frame.output);
    } else if output.ends_with('\n') {
        // Separates static items from what would follow.
        output.pop();
    }
    Ok(output)
}
