//! Compares what a component returned with what it returned before, and decides which fibers to
//! keep, move, create and delete.

use std::collections::HashMap;
use std::rc::Rc;

use super::Runtime;
use super::element::{Element, Key, Kind};
use super::fiber::{Fiber, FiberId, Tag, flags};
use super::lanes::Lanes;

/// How a list item is found among the old ones: by key, or by position without one.
#[derive(PartialEq, Eq, Hash)]
enum Identity {
    Key(Key),
    Index(usize),
}

impl Runtime {
    /// Set the children of `parent`. `current` is the first child it has on screen, and `tracks` is
    /// off while everything below `parent` is new and will be inserted as a whole.
    pub(super) fn reconcile_children(
        &self,
        parent: FiberId,
        current: Option<FiberId>,
        children: &Element,
        tracks: bool,
        lanes: Lanes,
    ) -> Option<FiberId> {
        let pass = Pass { rt: self, parent, tracks, lanes, is_screen_reader: self.is_screen_reader(parent) };
        let first = pass.reconcile(current, children);
        self.fibers.borrow_mut()[parent].child = first;
        first
    }

    fn is_screen_reader(&self, fiber: FiberId) -> bool {
        let root = self.work.borrow().as_ref().map(|work| Rc::clone(&work.root));
        root.or_else(|| self.root_of(fiber)).is_some_and(|root| root.is_screen_reader_enabled)
    }

    /// The fiber that will take over from `current`, ready to be worked on.
    pub(super) fn create_work_in_progress(&self, current: FiberId, element: Element) -> FiberId {
        let mut fibers = self.fibers.borrow_mut();
        let id = fibers[current].alternate.unwrap_or_else(|| {
            let id = fibers.insert(Fiber::new(Element::EMPTY, None, Lanes::NONE));
            fibers[current].alternate = Some(id);
            id
        });
        let (source, fiber) = fibers.pair(current, id);
        // User values are only dropped after the borrow ends.
        let _old = (
            std::mem::replace(&mut fiber.element, element),
            std::mem::replace(&mut fiber.memoized, source.memoized.clone()),
            std::mem::replace(&mut fiber.hooks, source.hooks.clone()),
            std::mem::replace(&mut fiber.contexts, source.contexts.clone()),
            std::mem::replace(&mut fiber.error, source.error.clone()),
            std::mem::take(&mut fiber.suspenders),
        );
        // Offscreen content keeps its tag even though it may render an empty element.
        fiber.tag = source.tag;
        fiber.key.clone_from(&source.key);
        fiber.parent = None;
        fiber.child = source.child;
        fiber.sibling = source.sibling;
        fiber.alternate = Some(current);
        fiber.index = source.index;
        fiber.flags = 0;
        fiber.subtree_flags = 0;
        fiber.deletions.clear();
        fiber.lanes = source.lanes;
        fiber.child_lanes = source.child_lanes;
        fiber.context_changed = source.context_changed;
        fiber.node = source.node;
        fiber.background = source.background;
        fiber.is_suspended = source.is_suspended;
        fiber.has_reported_error = source.has_reported_error;
        fiber.is_strict = source.is_strict;
        fiber.token.clone_from(&source.token);
        drop(fibers);
        id
    }

    /// Copy the children for a fiber that didn't change itself but has work further down.
    pub(super) fn clone_children(&self, id: FiberId) {
        let first = self.fibers.borrow()[id].child;
        let mut previous: Option<FiberId> = None;
        let mut next = first;
        while let Some(current) = next {
            let (element, sibling) = {
                let fibers = self.fibers.borrow();
                (fibers[current].element.clone(), fibers[current].sibling)
            };
            let child = self.create_work_in_progress(current, element);
            let mut fibers = self.fibers.borrow_mut();
            fibers[child].parent = Some(id);
            fibers[child].sibling = None;
            match previous {
                Some(previous) => fibers[previous].sibling = Some(child),
                None => fibers[id].child = Some(child),
            }
            previous = Some(child);
            next = sibling;
        }
    }

    pub(super) fn delete_child(&self, parent: FiberId, child: FiberId) {
        let mut fibers = self.fibers.borrow_mut();
        let parent = &mut fibers[parent];
        parent.deletions.push(child);
        parent.flags |= flags::DELETION;
    }
}

struct Pass<'a> {
    rt: &'a Runtime,
    parent: FiberId,
    tracks: bool,
    lanes: Lanes,
    is_screen_reader: bool,
}

impl Pass<'_> {
    fn reconcile(&self, current: Option<FiberId>, children: &Element) -> Option<FiberId> {
        let children = self.visible(children);
        let Some(node) = children.node() else {
            self.delete_remaining(current);
            return None;
        };
        match &node.kind {
            Kind::List(items) => self.reconcile_list(current, items),
            // A fragment at the top adds nothing, unless its key says that it was replaced.
            Kind::Fragment(children) if node.key.is_none() => self.reconcile(current, children),
            _ => Some(self.reconcile_single(current, &children)),
        }
    }

    /// Elements that render nothing are treated as if they weren't there.
    fn visible(&self, element: &Element) -> Element {
        let is_visible = match element.node().map(|node| &node.kind) {
            Some(Kind::Box { props, .. }) => !(self.is_screen_reader && props.aria.is_hidden),
            Some(Kind::StyledText { props, children }) => {
                if self.is_screen_reader {
                    !props.aria_hidden && (!children.is_empty() || props.aria_label.is_some())
                } else {
                    !children.is_empty()
                }
            }
            Some(Kind::Transform { label, children, .. }) => {
                !children.is_empty() || (self.is_screen_reader && label.is_some())
            }
            _ => true,
        };
        if is_visible { element.clone() } else { Element::EMPTY }
    }

    fn reconcile_single(&self, current: Option<FiberId>, element: &Element) -> FiberId {
        let mut next = current;
        while let Some(old) = next {
            let (is_same_key, is_same_tag, sibling) = {
                let fibers = self.rt.fibers.borrow();
                let fiber = &fibers[old];
                (fiber.key.as_ref() == element.key(), fiber.tag == Tag::of(element), fiber.sibling)
            };
            if is_same_key {
                if !is_same_tag {
                    self.delete_remaining(Some(old));
                    break;
                }
                self.delete_remaining(sibling);
                let id = self.reuse(old, element);
                self.rt.fibers.borrow_mut()[id].sibling = None;
                return id;
            }
            self.delete(old);
            next = sibling;
        }
        let id = self.create(element);
        if self.tracks {
            self.rt.fibers.borrow_mut()[id].flags |= flags::PLACEMENT;
        }
        id
    }

    fn reconcile_list(&self, current: Option<FiberId>, items: &[Element]) -> Option<FiberId> {
        let mut list = List { pass: self, first: None, last: None, last_placed: 0 };
        let mut old = current;
        let mut index = 0;

        // Lists mostly keep their order, so walk both side by side for as long as they match.
        while let Some(old_id) = old {
            let Some(item) = items.get(index) else { break };
            let item = self.visible(item);
            let (old_index, old_key, old_tag, old_sibling) = {
                let fibers = self.rt.fibers.borrow();
                let fiber = &fibers[old_id];
                (fiber.index, fiber.key.clone(), fiber.tag, fiber.sibling)
            };
            // The old list had nothing at this position.
            let old_here = (old_index <= index).then_some(old_id);
            if old_here.is_some() && (item.is_empty() || old_key.as_ref() != item.key()) {
                break;
            }
            if item.is_empty() {
                index += 1;
                continue;
            }
            let Some(old_here) = old_here else {
                if item.key().is_some() {
                    break;
                }
                let id = self.create(&item);
                list.push(id, index, true);
                index += 1;
                continue;
            };
            let is_reused = old_tag == Tag::of(&item);
            let id = if is_reused {
                self.reuse(old_here, &item)
            } else {
                self.delete(old_here);
                self.create(&item)
            };
            list.push(id, index, !is_reused);
            old = old_sibling;
            index += 1;
        }

        if index == items.len() {
            self.delete_remaining(old);
            return list.first;
        }

        let mut remaining = HashMap::new();
        while let Some(id) = old {
            let fibers = self.rt.fibers.borrow();
            let fiber = &fibers[id];
            let identity = fiber.key.clone().map_or(Identity::Index(fiber.index), Identity::Key);
            remaining.insert(identity, id);
            old = fiber.sibling;
        }
        for (index, item) in items.iter().enumerate().skip(index) {
            let item = self.visible(item);
            if item.is_empty() {
                continue;
            }
            let identity = item.key().cloned().map_or(Identity::Index(index), Identity::Key);
            let matching = remaining
                .get(&identity)
                .copied()
                .filter(|&old| self.rt.fibers.borrow()[old].tag == Tag::of(&item));
            match matching {
                Some(old) => {
                    remaining.remove(&identity);
                    list.push(self.reuse(old, &item), index, false);
                }
                None => list.push(self.create(&item), index, true),
            }
        }
        // Deleted in their old order, so that cleanups run predictably.
        let mut deleted: Vec<FiberId> = remaining.into_values().collect();
        deleted.sort_by_key(|&id| self.rt.fibers.borrow()[id].index);
        for id in deleted {
            self.delete(id);
        }
        list.first
    }

    fn create(&self, element: &Element) -> FiberId {
        let mut fiber = Fiber::new(element.clone(), element.key().cloned(), self.lanes);
        let mut fibers = self.rt.fibers.borrow_mut();
        fiber.parent = Some(self.parent);
        fiber.is_strict = fibers[self.parent].is_strict || fibers[self.parent].tag == Tag::StrictMode;
        fibers.insert(fiber)
    }

    fn reuse(&self, old: FiberId, element: &Element) -> FiberId {
        let id = self.rt.create_work_in_progress(old, element.clone());
        self.rt.fibers.borrow_mut()[id].parent = Some(self.parent);
        id
    }

    fn delete(&self, child: FiberId) {
        if self.tracks {
            self.rt.delete_child(self.parent, child);
        }
    }

    fn delete_remaining(&self, first: Option<FiberId>) {
        let mut next = first;
        while let Some(id) = next {
            next = self.rt.fibers.borrow()[id].sibling;
            self.delete(id);
        }
    }
}

/// The new children, linked together as they are found.
struct List<'a> {
    pass: &'a Pass<'a>,
    first: Option<FiberId>,
    last: Option<FiberId>,
    /// Old position of the last child that stayed in place. Children from before it have to move.
    last_placed: usize,
}

impl List<'_> {
    fn push(&mut self, id: FiberId, index: usize, is_new: bool) {
        let mut fibers = self.pass.rt.fibers.borrow_mut();
        fibers[id].index = index;
        fibers[id].sibling = None;
        if self.pass.tracks {
            let old_index = (!is_new).then(|| fibers[id].alternate.map(|old| fibers[old].index)).flatten();
            match old_index {
                Some(old_index) if old_index >= self.last_placed => self.last_placed = old_index,
                _ => fibers[id].flags |= flags::PLACEMENT,
            }
        }
        match self.last {
            Some(last) => fibers[last].sibling = Some(id),
            None => self.first = Some(id),
        }
        self.last = Some(id);
    }
}
