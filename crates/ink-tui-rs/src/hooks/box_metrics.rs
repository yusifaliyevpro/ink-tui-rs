use crate::app::context::ROOT;
use crate::dom::{BoxMetrics, DomElement};
use crate::event_loop::queue_microtask;
use crate::runtime::{EveryRender, Ref, use_callback, use_context, use_effect, use_state};

/// The size and position of a box, relative to its parent.
///
/// The component renders again when they change, for example because the terminal was resized or
/// because other components take up more space. All values are zero until the box was laid out.
///
/// ```
/// use ink_tui::prelude::*;
///
/// #[component]
/// fn Example() -> Element {
///     let node = use_ref(None);
///     let BoxMetrics { width, height, has_measured, .. } = use_box_metrics(node);
///     jsx! {
///         <Box ref={node}>
///             if has_measured {
///                 <Text>{width} "x" {height}</Text>
///             } else {
///                 <Text>"Measuring..."</Text>
///             }
///         </Box>
///     }
/// }
/// ```
pub fn use_box_metrics(node: Ref<Option<DomElement>>) -> BoxMetrics {
    let root = use_context(&ROOT);
    let (metrics, set_metrics) = use_state(BoxMetrics::default);
    // A callback, so that the listener always measures the box from the latest render.
    let update = use_callback(move || {
        let element = node.current();
        set_metrics.set(element.map(|element| element.box_metrics()).unwrap_or_default());
    });
    use_effect(move || update.call(), EveryRender);

    let dom = root.clone();
    use_effect(
        move || {
            let dom = dom.and_then(|root| root.dom())?;
            // Refs are attached after the layout, within the same commit.
            let listener = dom
                .borrow_mut()
                .add_layout_listener(std::rc::Rc::new(move || queue_microtask(move || update.call())));
            Some(move || dom.borrow_mut().remove_layout_listener(listener))
        },
        root,
    );
    metrics
}
