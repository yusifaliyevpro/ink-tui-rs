//! What happens between a change to the tree and a new frame.

use std::cell::RefCell;

use super::Dom;

/// Reacts to changes of a tree. Implemented by apps and by `render_to_string`.
pub(crate) trait Host {
    fn columns(&self) -> usize;
    /// `<Static>` was added, removed or replaced.
    fn on_static_change(&self);
    /// There are new static items, which have to be printed before the next change removes them.
    fn on_static_render(&self);
    fn on_render(&self);
}

/// Lay out the tree and tell the host what to do. Port of the reconciler's `resetAfterCommit`.
pub(crate) fn after_commit(dom: &RefCell<Dom>, host: &impl Host) {
    let columns = host.columns();
    let (is_static_changed, listeners) = {
        let mut dom = dom.borrow_mut();
        dom.static_node = dom.find_static_node();
        let is_static_changed = dom.static_node != dom.previous_static_node;
        dom.previous_static_node = dom.static_node;
        dom.is_static_dirty |= is_static_changed;
        dom.calculate_layout(columns);
        (is_static_changed, dom.layout_listeners())
    };
    for listener in listeners {
        listener();
    }
    if is_static_changed {
        host.on_static_change();
    }
    if std::mem::take(&mut dom.borrow_mut().is_static_dirty) {
        host.on_static_render();
    } else {
        host.on_render();
    }
}
