//! Renders one fiber at a time: down into the children with [`Runtime::begin`], and back up with
//! [`Runtime::complete`] once everything below is done.

use std::rc::{Rc, Weak};

use super::element::{Element, Kind, Str, TextContent};
use super::fiber::{Fiber, FiberId, SharedList, Tag, flags};
use super::hooks::{Hook, Rendering};
use super::lanes::Lanes;
use super::resource::{Suspended, Suspender};
use super::schedule::Status;
use super::{Root, Runtime, constant, handle, runtime};
use crate::components::TextProps;
use crate::dom::{self, NodeId, TextKind};
use crate::error::Error;
use crate::text::color::Color;

/// A component that keeps updating its own state while rendering is stuck.
const MAX_RENDER_PASSES: usize = 25;

impl Runtime {
    pub(super) fn perform_unit(&self, unit: FiberId) {
        match self.begin(unit) {
            Ok(Some(child)) => self.set_next_unit(Some(child)),
            Ok(None) => self.complete_upwards(unit),
            Err(error) => self.handle_error(unit, error),
        }
    }

    fn work_root(&self) -> Rc<Root> {
        Rc::clone(&self.work.borrow().as_ref().expect("a render is in progress").root)
    }

    // ── Down ─────────────────────────────────────────────────────────

    /// Render a fiber and return its first child.
    fn begin(&self, id: FiberId) -> Result<Option<FiberId>, Error> {
        let lanes = self.render_lanes();
        let (current, element, tag, can_skip) = {
            let fibers = self.fibers.borrow();
            let fiber = &fibers[id];
            let current = fiber.alternate;
            let is_same = current.is_some_and(|current| fiber.element.ptr_eq(&fibers[current].memoized));
            let has_work = fiber.lanes.intersects(lanes)
                || fiber.context_changed
                || fiber.flags & flags::DID_CAPTURE != 0;
            (current, fiber.element.clone(), fiber.tag, is_same && !has_work)
        };
        if can_skip {
            return Ok(self.skip(id, lanes));
        }

        let Some(node) = element.node() else {
            return Ok(self.begin_children(id, current, &Element::EMPTY));
        };
        let child = match &node.kind {
            Kind::Root => self.begin_root(id, current, lanes)?,
            Kind::Component(_) => return self.begin_component(id, current, &element, lanes),
            Kind::Box { .. } | Kind::StyledText { .. } | Kind::Transform { .. } => {
                self.begin_host(id, current, &node.kind, tag)?
            }
            Kind::Text(text) => {
                self.memoize(id);
                if !self.is_inside_text(id) {
                    return Err(dom::text_outside_text(text));
                }
                None
            }
            Kind::List(_) => self.begin_children(id, current, &element),
            Kind::Fragment(children) | Kind::StrictMode(children) => {
                self.begin_children(id, current, children)
            }
            Kind::Offscreen { is_hidden, children } => {
                let mut fibers = self.fibers.borrow_mut();
                if current.is_some() && fibers[id].is_suspended != *is_hidden {
                    fibers[id].flags |= flags::VISIBILITY;
                }
                fibers[id].is_suspended = *is_hidden;
                drop(fibers);
                self.begin_children(id, current, children)
            }
            Kind::Provider(provider) => {
                self.fibers.borrow_mut()[id].lanes = Lanes::NONE;
                let did_change = current.is_some_and(|current| {
                    let old = self.fibers.borrow()[current].memoized.clone();
                    match old.node().map(|node| &node.kind) {
                        Some(Kind::Provider(old)) => !(provider.are_equal)(&*old.value, &*provider.value),
                        _ => true,
                    }
                });
                if did_change {
                    self.propagate(id, lanes, &|fiber| {
                        if fiber.tag == Tag::Provider(provider.context) {
                            Reach::Stop
                        } else if fiber.contexts.contains(&provider.context) {
                            Reach::Affected
                        } else {
                            Reach::Continue
                        }
                    });
                }
                self.begin_children(id, current, &provider.children)
            }
            Kind::Suspense { fallback, children } => {
                self.begin_suspense(id, current, fallback, children, lanes)
            }
            Kind::ErrorBoundary { boundary, children } => {
                let (error, is_new) = {
                    let mut fibers = self.fibers.borrow_mut();
                    let fiber = &mut fibers[id];
                    let boundary = fiber.boundary_mut();
                    let is_new = boundary.error.is_some() && !boundary.has_reported_error;
                    let error = boundary.error.clone();
                    if is_new {
                        fiber.flags |= flags::CALLBACK;
                    }
                    (error, is_new)
                };
                let children = match error {
                    Some(error) => self.guard(|| (boundary.fallback)(error))?,
                    None => children.clone(),
                };
                if is_new {
                    // The failed children are never reused for the fallback.
                    self.remount_children(id, current, &children)
                } else {
                    self.begin_children(id, current, &children)
                }
            }
        };
        Ok(child)
    }

    /// Mark a fiber as rendered with its current element.
    fn memoize(&self, id: FiberId) {
        let mut fibers = self.fibers.borrow_mut();
        let fiber = &mut fibers[id];
        fiber.lanes = Lanes::NONE;
        fiber.context_changed = false;
        let old = std::mem::replace(&mut fiber.memoized, fiber.element.clone());
        drop(fibers);
        drop(old);
    }

    fn begin_children(&self, id: FiberId, current: Option<FiberId>, children: &Element) -> Option<FiberId> {
        self.memoize(id);
        let first = current.and_then(|current| self.fibers.borrow()[current].child);
        self.reconcile_children(id, first, children, current.is_some(), self.render_lanes())
    }

    /// Delete all children and start over with new ones.
    fn remount_children(&self, id: FiberId, current: Option<FiberId>, children: &Element) -> Option<FiberId> {
        self.memoize(id);
        let first = current.and_then(|current| self.fibers.borrow()[current].child);
        let lanes = self.render_lanes();
        self.reconcile_children(id, first, &Element::EMPTY, current.is_some(), lanes);
        self.reconcile_children(id, None, children, current.is_some(), lanes)
    }

    /// Nothing to do for this fiber. Go on with its children if there is work further down.
    fn skip(&self, id: FiberId, lanes: Lanes) -> Option<FiberId> {
        let (tag, child, child_lanes, is_suspended) = {
            let fibers = self.fibers.borrow();
            let fiber = &fibers[id];
            (fiber.tag, fiber.child, fiber.child_lanes, fiber.is_suspended)
        };
        if tag == Tag::Suspense && is_suspended {
            let primary_lanes = child.map_or(Lanes::NONE, |child| {
                let fibers = self.fibers.borrow();
                fibers[child].lanes | fibers[child].child_lanes
            });
            if primary_lanes.intersects(lanes) {
                // Something changed in the hidden content, so see if it can be shown now.
                let element = self.fibers.borrow()[id].element.clone();
                let current = self.fibers.borrow()[id].alternate;
                if let Some(Kind::Suspense { fallback, children }) = element.node().map(|node| &node.kind) {
                    return self.begin_suspense(id, current, fallback, children, lanes);
                }
            }
            if !child_lanes.intersects(lanes) {
                return None;
            }
            self.clone_children(id);
            // The hidden content stays as it is.
            let fibers = self.fibers.borrow();
            return fibers[id].child.and_then(|primary| fibers[primary].sibling);
        }
        if !child_lanes.intersects(lanes) {
            return None;
        }
        self.clone_children(id);
        self.fibers.borrow()[id].child
    }

    fn begin_root(
        &self,
        id: FiberId,
        current: Option<FiberId>,
        lanes: Lanes,
    ) -> Result<Option<FiberId>, Error> {
        let hook = match self.fibers.borrow()[id].hooks.first() {
            Some(Hook::State(hook)) => Rc::clone(hook),
            _ => unreachable!("the root has a state hook"),
        };
        let (next, skipped) = hook.process(lanes);
        let is_unchanged = Rc::ptr_eq(&next.state, &hook.state);
        let element = next.state.downcast_ref::<Element>().cloned().unwrap_or_default();
        {
            let mut fibers = self.fibers.borrow_mut();
            fibers[id].hooks = vec![Hook::State(next)].into();
            fibers[id].lanes = Lanes::NONE;
        }
        if is_unchanged {
            self.fibers.borrow_mut()[id].lanes = skipped;
            return Ok(self.skip(id, lanes));
        }
        let child = self.begin_children(id, current, &element);
        self.fibers.borrow_mut()[id].lanes = skipped;
        Ok(child)
    }

    fn begin_component(
        &self,
        id: FiberId,
        current: Option<FiberId>,
        element: &Element,
        lanes: Lanes,
    ) -> Result<Option<FiberId>, Error> {
        let Some(Kind::Component(component)) = element.node().map(|node| &node.kind) else {
            return Ok(None);
        };

        let mut must_render = true;
        if let Some(current) = current {
            let (old, is_same, has_work) = {
                let fibers = self.fibers.borrow();
                let fiber = &fibers[id];
                (
                    fibers[current].memoized.clone(),
                    fiber.element.ptr_eq(&fibers[current].memoized),
                    fiber.lanes.intersects(lanes) || fiber.context_changed,
                )
            };
            let is_unchanged = is_same
                || match old.node().map(|node| &node.kind) {
                    Some(Kind::Component(old)) => old.is_unchanged(&**component),
                    _ => false,
                };
            if is_unchanged && !has_work {
                self.fibers.borrow_mut()[id].memoized = element.clone();
                return Ok(self.skip(id, lanes));
            }
            must_render = !is_unchanged || self.fibers.borrow()[id].context_changed;
        }

        self.memoize(id);
        let (previous, is_strict) = {
            let fibers = self.fibers.borrow();
            (current.map(|current| fibers[current].hooks.clone()), fibers[id].is_strict)
        };
        let had_constants = constant::take_was_used();
        let rendered = self.render_component(id, previous, is_strict, &|| component.render())?;
        if current.is_some() && !must_render && !rendered.did_change {
            // The updates cancelled out, so the children are still right.
            constant::set_was_used(had_constants);
            let mut fibers = self.fibers.borrow_mut();
            fibers[id].lanes = rendered.lanes;
            let old = std::mem::replace(&mut fibers[id].hooks, rendered.hooks.into());
            drop(fibers);
            drop(old);
            return Ok(self.skip(id, lanes));
        }
        constant::set_was_used(had_constants | constant::take_was_used());
        {
            let mut fibers = self.fibers.borrow_mut();
            let fiber = &mut fibers[id];
            fiber.lanes = rendered.lanes;
            fiber.flags |= rendered.flags;
            if is_strict && current.is_none() && cfg!(debug_assertions) {
                fiber.flags |= flags::STRICT;
            }
            fiber.contexts = rendered.contexts.into();
            let old = std::mem::replace(&mut fiber.hooks, rendered.hooks.into());
            drop(fibers);
            drop(old);
        }
        let first = current.and_then(|current| self.fibers.borrow()[current].child);
        Ok(self.reconcile_children(id, first, &rendered.element, current.is_some(), lanes))
    }

    fn render_component(
        &self,
        id: FiberId,
        previous: Option<SharedList<Hook>>,
        is_strict: bool,
        render: &dyn Fn() -> Result<Element, Error>,
    ) -> Result<Rendered, Error> {
        let hook_count = previous.as_ref().map(|hooks| hooks.len());
        self.rendering.borrow_mut().push(Rendering {
            fiber: id,
            index: 0,
            hooks: Vec::new(),
            previous,
            contexts: Vec::new(),
            is_rerender: false,
            is_strict_rerender: false,
            has_render_update: false,
            flags: 0,
            lanes: Lanes::NONE,
            did_change: false,
        });

        let mut passes = 0;
        // In debug builds, strict mode renders twice to bring out side effects.
        let mut needs_strict_pass = is_strict && cfg!(debug_assertions);
        let result = loop {
            let result = self.guard(render).and_then(|result| result);
            passes += 1;
            let mut rendering = self.rendering.borrow_mut();
            let rendering = rendering.last_mut().expect("the component was just rendered");
            let has_update = std::mem::take(&mut rendering.has_render_update);
            let is_strict_pass = !has_update && std::mem::take(&mut needs_strict_pass);
            if result.is_err() || !(has_update || is_strict_pass) {
                break result;
            }
            if passes >= MAX_RENDER_PASSES {
                break Err(Error::new(
                    "Too many re-renders. The number of renders is limited to prevent an infinite loop.",
                ));
            }
            rendering.index = 0;
            rendering.is_rerender = true;
            rendering.is_strict_rerender = is_strict_pass;
        };

        let rendering = self.rendering.borrow_mut().pop().expect("the component was just rendered");
        let element = match result {
            Ok(element) => element,
            Err(error) => {
                if rendering.previous.is_none() {
                    release_hooks(&rendering.hooks);
                }
                return Err(error);
            }
        };
        if hook_count.is_some_and(|count| rendering.index < count) {
            return Err(Error::new(
                "Rendered fewer hooks than expected. This may be caused by an early return before a hook.",
            ));
        }
        Ok(Rendered {
            element,
            hooks: rendering.hooks,
            contexts: rendering.contexts,
            flags: rendering.flags,
            lanes: rendering.lanes,
            did_change: rendering.did_change,
        })
    }

    // ── Boxes and text ───────────────────────────────────────────────

    fn is_inside_text(&self, id: FiberId) -> bool {
        self.fibers.borrow().host_parent(id).is_some_and(|parent| parent.tag.is_text_container())
    }

    fn begin_host(
        &self,
        id: FiberId,
        current: Option<FiberId>,
        kind: &Kind,
        tag: Tag,
    ) -> Result<Option<FiberId>, Error> {
        let (inherited, is_inside_text) = {
            let fibers = self.fibers.borrow();
            let parent = fibers.host_parent(id);
            parent.map_or((Color::Unset, false), |parent| (parent.background, parent.tag.is_text_container()))
        };
        if tag == Tag::Box && is_inside_text {
            return Err(dom::box_inside_text());
        }

        let is_screen_reader = self.is_screen_reader.get();
        let (own, children) = match kind {
            Kind::Box { props, children } => {
                let own = props.style.background_color.filter(|color| *color != Color::Unset);
                // A label takes the place of the content, as text of its own.
                let children = match aria_label(&props.aria.label, is_screen_reader) {
                    Some(label) => Element::new(Kind::StyledText {
                        props: TextProps::default(),
                        content: TextContent::Plain(Str::Shared(label)),
                    }),
                    None => children.clone(),
                };
                (own, children)
            }
            Kind::StyledText { props, .. } => (props.background_color, text_children(kind, is_screen_reader)),
            _ => (None, text_children(kind, is_screen_reader)),
        };
        let background = own.unwrap_or(inherited);
        let old_background = {
            let mut fibers = self.fibers.borrow_mut();
            fibers[id].background = background;
            current.map(|current| fibers[current].background)
        };
        if old_background.is_some_and(|old| old != background) {
            // Children that didn't change otherwise still have to pick up the new color.
            self.propagate(id, self.render_lanes(), &|fiber| {
                if fiber.tag.is_host() { Reach::Affected } else { Reach::Continue }
            });
        }
        Ok(self.begin_children(id, current, &children))
    }

    /// Schedule everything below `id` that depends on a value that changed.
    fn propagate(&self, id: FiberId, lanes: Lanes, reach: &dyn Fn(&Fiber) -> Reach) {
        let mut stack: Vec<FiberId> = Vec::new();
        let mut next = self.fibers.borrow()[id].child;
        while let Some(fiber) = next.or_else(|| stack.pop()) {
            let mut fibers = self.fibers.borrow_mut();
            let result = reach(&fibers[fiber]);
            if let Reach::Affected = result {
                let alternate = fibers[fiber].alternate;
                for id in std::iter::once(fiber).chain(alternate) {
                    fibers[id].lanes |= lanes;
                    fibers[id].context_changed = true;
                }
                // Every fiber on the way has to be visited to get here.
                let mut ancestor = fibers[fiber].parent;
                while let Some(parent) = ancestor {
                    fibers[parent].child_lanes |= lanes;
                    if let Some(alternate) = fibers[parent].alternate {
                        fibers[alternate].child_lanes |= lanes;
                    }
                    if parent == id || fibers[parent].alternate == Some(id) {
                        break;
                    }
                    ancestor = fibers[parent].parent;
                }
            }
            stack.extend(fibers[fiber].sibling);
            next = if let Reach::Stop = result { None } else { fibers[fiber].child };
        }
    }

    // ── Suspense ─────────────────────────────────────────────────────

    /// A boundary has its content as first child, and the fallback after it while suspended.
    fn begin_suspense(
        &self,
        id: FiberId,
        current: Option<FiberId>,
        fallback: &Element,
        children: &Element,
        lanes: Lanes,
    ) -> Option<FiberId> {
        let shows_fallback = {
            let mut fibers = self.fibers.borrow_mut();
            let fiber = &mut fibers[id];
            let did_capture = fiber.flags & flags::DID_CAPTURE != 0;
            fiber.flags &= !flags::DID_CAPTURE;
            did_capture
        };
        self.memoize(id);
        let offscreen = |is_hidden| Element::new(Kind::Offscreen { is_hidden, children: children.clone() });
        let old_children = current.and_then(|current| {
            let fibers = self.fibers.borrow();
            let primary = fibers[current].child?;
            Some((primary, fibers[primary].sibling))
        });

        if !shows_fallback {
            let primary = match old_children {
                Some((primary, old_fallback)) => {
                    if let Some(old_fallback) = old_fallback {
                        self.delete_child(id, old_fallback);
                    }
                    self.create_work_in_progress(primary, offscreen(false))
                }
                None => self.new_child(id, offscreen(false), lanes),
            };
            let mut fibers = self.fibers.borrow_mut();
            fibers[primary].parent = Some(id);
            fibers[primary].sibling = None;
            fibers[id].child = Some(primary);
            fibers[id].is_suspended = false;
            return Some(primary);
        }

        let (primary, fallback) = match old_children {
            Some((primary, old_fallback)) => {
                let remaining = {
                    let fibers = self.fibers.borrow();
                    (fibers[primary].lanes | fibers[primary].child_lanes) & !lanes
                };
                let primary = self.create_work_in_progress(primary, offscreen(true));
                {
                    let mut fibers = self.fibers.borrow_mut();
                    fibers[primary].lanes = Lanes::NONE;
                    fibers[primary].child_lanes = remaining;
                    if !fibers[primary].is_suspended {
                        fibers[primary].flags |= flags::VISIBILITY;
                    }
                }
                let fallback = Element::fragment(fallback.clone());
                let fallback = match old_fallback {
                    Some(old) => self.create_work_in_progress(old, fallback),
                    None => {
                        let fiber = self.new_child(id, fallback, lanes);
                        self.fibers.borrow_mut()[fiber].flags |= flags::PLACEMENT;
                        fiber
                    }
                };
                (primary, fallback)
            }
            None => (
                self.new_child(id, offscreen(true), Lanes::NONE),
                self.new_child(id, Element::fragment(fallback.clone()), lanes),
            ),
        };
        let mut fibers = self.fibers.borrow_mut();
        fibers[primary].is_suspended = true;
        fibers[primary].memoized = fibers[primary].element.clone();
        fibers[primary].parent = Some(id);
        fibers[primary].sibling = Some(fallback);
        fibers[fallback].parent = Some(id);
        fibers[fallback].sibling = None;
        fibers[id].child = Some(primary);
        fibers[id].is_suspended = true;
        Some(fallback)
    }

    fn new_child(&self, parent: FiberId, element: Element, lanes: Lanes) -> FiberId {
        let mut fiber = Fiber::new(element, lanes);
        let mut fibers = self.fibers.borrow_mut();
        fiber.parent = Some(parent);
        fiber.is_strict = fibers[parent].is_strict;
        fibers.insert(fiber)
    }

    // ── Up ───────────────────────────────────────────────────────────

    /// Complete a fiber and then its parents, until there is a sibling to go on with.
    fn complete_upwards(&self, unit: FiberId) {
        let mut next = Some(unit);
        while let Some(id) = next {
            let (sibling, parent) = self.complete(id);
            if sibling.is_some() {
                self.set_next_unit(sibling);
                return;
            }
            next = parent;
        }
        self.set_next_unit(None);
    }

    /// Returns the sibling and the parent.
    fn complete(&self, id: FiberId) -> (Option<FiberId>, Option<FiberId>) {
        let mut fibers = self.fibers.borrow_mut();
        let (tag, node, current) = (fibers[id].tag, fibers[id].node, fibers[id].alternate);
        if tag.has_node() {
            if let (Some(current), Some(_)) = (current, node) {
                fibers[id].flags |= host_update_flags(&fibers[id], &fibers[current]);
            } else {
                drop(fibers);
                self.create_node(id, tag);
                fibers = self.fibers.borrow_mut();
            }
        }

        // Collect what is left to do below, for the parent.
        let (mut child_lanes, mut subtree_flags) = (Lanes::NONE, 0);
        // Untouched children are still the ones on screen, and their flags were handled long ago.
        let is_untouched = current.is_some_and(|current| fibers[current].child == fibers[id].child);
        let mut next = fibers[id].child;
        while let Some(child) = next {
            let fiber = &mut fibers[child];
            child_lanes |= fiber.lanes | fiber.child_lanes;
            if !is_untouched {
                subtree_flags |= fiber.flags | fiber.subtree_flags;
            }
            next = fiber.sibling;
        }
        let fiber = &mut fibers[id];
        fiber.child_lanes = child_lanes;
        fiber.subtree_flags = subtree_flags;
        if tag == Tag::Suspense
            && fiber.boundary.as_ref().is_some_and(|boundary| !boundary.suspenders.is_empty())
        {
            fiber.flags |= flags::UPDATE;
        }
        (fiber.sibling, fiber.parent)
    }

    fn create_node(&self, id: FiberId, tag: Tag) {
        let is_nested = tag.is_text_container() && self.is_inside_text(id);
        let (element, background) = {
            let fibers = self.fibers.borrow();
            (fibers[id].element.clone(), fibers[id].background)
        };
        let root = self.work_root();
        let mut dom = root.dom.borrow_mut();
        let node = match element.node().map(|node| &node.kind) {
            Some(Kind::Text(text)) => dom.create_raw_text(text.clone()),
            Some(Kind::Box { props, .. }) => {
                if props.node_ref.is_some() {
                    self.fibers.borrow_mut()[id].flags |= flags::REF;
                }
                dom.create_box(Rc::clone(props))
            }
            Some(kind) => {
                let Some(props) = text_kind(kind, background, root.is_screen_reader_enabled) else { return };
                dom.create_text(props, plain_text(kind, root.is_screen_reader_enabled), is_nested)
            }
            None => return,
        };
        let children = self.top_nodes(id);
        if !children.is_empty() {
            dom.set_children(node, children);
        }
        self.fibers.borrow_mut()[id].node = Some(node);
    }

    /// The outermost DOM nodes below a fiber.
    pub(super) fn top_nodes(&self, id: FiberId) -> Vec<NodeId> {
        fn collect(fibers: &super::fiber::Fibers, first: Option<FiberId>, nodes: &mut Vec<NodeId>) {
            let mut next = first;
            while let Some(id) = next {
                match fibers[id].node {
                    Some(node) => nodes.push(node),
                    None => collect(fibers, fibers[id].child, nodes),
                }
                next = fibers[id].sibling;
            }
        }
        let fibers = self.fibers.borrow();
        let mut nodes = Vec::new();
        collect(&fibers, fibers[id].child, &mut nodes);
        nodes
    }

    // ── Errors and suspending ────────────────────────────────────────

    /// Find the boundary that takes care of an error, and render its fallback next.
    fn handle_error(&self, source: FiberId, error: Error) {
        let boundary = match error.downcast_ref::<Suspended>() {
            Some(Suspended(suspender)) => self.capture_suspended(source, suspender),
            None => self.capture_error(source, error),
        };
        if let Some(boundary) = boundary {
            // Whatever was rendered below so far is replaced by the fallback.
            self.discard_children(boundary);
            let mut fibers = self.fibers.borrow_mut();
            let fiber = &mut fibers[boundary];
            fiber.flags = flags::DID_CAPTURE | (fiber.flags & flags::PLACEMENT);
            fiber.deletions = None;
        }
        self.set_next_unit(boundary);
    }

    fn capture_error(&self, source: FiberId, error: Error) -> Option<FiberId> {
        error.set_components(self.component_names(source));
        let mut next = self.fibers.borrow()[source].parent;
        while let Some(id) = next {
            let mut fibers = self.fibers.borrow_mut();
            let fiber = &mut fibers[id];
            // A boundary can't handle errors in its own fallback.
            if fiber.tag == Tag::ErrorBoundary && fiber.error().is_none() {
                fiber.boundary_mut().error = Some(error);
                return Some(id);
            }
            next = fiber.parent;
        }
        self.set_status(Status::Failed(error));
        None
    }

    fn capture_suspended(&self, source: FiberId, suspender: &Rc<dyn Suspender>) -> Option<FiberId> {
        let lanes = self.render_lanes();
        let root = self.work_root();
        let boundary = self.suspense_handler(source);
        {
            let root = Rc::downgrade(&root);
            suspender.on_ready(std::boxed::Box::new(move || {
                if let Some(root) = Weak::upgrade(&root) {
                    runtime().ping(&root, lanes);
                }
            }));
        }
        let Some(boundary) = boundary else {
            self.set_status(Status::SuspendedAtRoot);
            return None;
        };

        // Falling back is fine as long as it doesn't hide anything the user already sees.
        let hides_content = {
            let fibers = self.fibers.borrow();
            let mut hides_content = true;
            let mut next = Some(boundary);
            while let Some(id) = next {
                let is_visible = fibers[id].alternate.is_some_and(|current| !fibers[current].is_suspended);
                if fibers[id].tag == Tag::Suspense && !is_visible {
                    hides_content = false;
                    break;
                }
                next = fibers[id].parent;
            }
            hides_content
        };
        let is_delayed =
            matches!(self.work.borrow().as_ref().map(|work| &work.status), Some(Status::SuspendedWithDelay));
        if hides_content {
            self.set_status(Status::SuspendedWithDelay);
        } else if !is_delayed {
            self.set_status(Status::Suspended);
        }
        self.fibers.borrow_mut()[boundary].boundary_mut().suspenders.push(Rc::clone(suspender));
        Some(boundary)
    }

    /// The closest suspense boundary whose content contains a fiber.
    fn suspense_handler(&self, source: FiberId) -> Option<FiberId> {
        let fibers = self.fibers.borrow();
        let mut child = source;
        while let Some(parent) = fibers[child].parent {
            // A boundary doesn't cover its own fallback, which comes after the content.
            if fibers[parent].tag == Tag::Suspense && fibers[child].tag == Tag::Offscreen {
                return Some(parent);
            }
            child = parent;
        }
        None
    }

    // ── Throwing work away ───────────────────────────────────────────

    /// Release everything that was created for a tree that will never be shown.
    pub(super) fn discard(&self, tree: FiberId) {
        self.discard_children(tree);
    }

    /// New fibers are released. Those with a counterpart on screen stay around for the next render.
    fn discard_children(&self, id: FiberId) {
        let (first, current_first) = {
            let mut fibers = self.fibers.borrow_mut();
            let current_first = fibers[id].alternate.and_then(|current| fibers[current].child);
            let first = std::mem::replace(&mut fibers[id].child, current_first);
            (first, current_first)
        };
        if first == current_first {
            return;
        }
        let mut next = first;
        while let Some(child) = next {
            let (sibling, is_new) = {
                let fibers = self.fibers.borrow();
                (fibers[child].sibling, fibers[child].alternate.is_none())
            };
            if is_new {
                self.release_new_subtree(child);
            } else {
                self.discard_children(child);
            }
            next = sibling;
        }
    }

    fn release_new_subtree(&self, id: FiberId) {
        let Some(fiber) = self.fibers.borrow_mut().remove(id) else { return };
        let mut next = fiber.child;
        while let Some(child) = next {
            next = self.fibers.borrow()[child].sibling;
            self.release_new_subtree(child);
        }
        if let Some(node) = fiber.node {
            // Children are attached to their parent's node by now, and go away with it.
            let root = self.work.borrow().as_ref().map(|work| Rc::clone(&work.root));
            let root = root
                .or_else(|| self.roots.borrow().iter().find(|r| r.dom.borrow().get(node).is_some()).cloned());
            if let Some(root) = root {
                let mut dom = root.dom.borrow_mut();
                if dom.get(node).is_some() {
                    dom.remove(node);
                }
            }
        }
        release_hooks(&fiber.hooks);
    }
}

/// Let go of what the hooks of an unmounted component stored.
pub(super) fn release_hooks(hooks: &[Hook]) {
    for hook in hooks {
        if let Hook::State(state) = hook {
            state.queue.fiber.set(None);
        }
        if let Some(handle) = hook.handle() {
            handle::retire(handle);
        }
    }
}

/// What a commit has to do for a box or text that was there before.
fn host_update_flags(new: &Fiber, old: &Fiber) -> u16 {
    if new.element.ptr_eq(&old.memoized) && new.background == old.background {
        return 0;
    }
    let (Some(new), Some(old)) = (new.element.node(), old.memoized.node()) else { return 0 };
    match (&new.kind, &old.kind) {
        (Kind::Text(new), Kind::Text(old)) if new == old => 0,
        (Kind::Box { props: new, .. }, Kind::Box { props: old, .. }) if new.node_ref != old.node_ref => {
            flags::HOST_UPDATE | flags::REF
        }
        // As in React, rendering an element again leads to a new frame even if its props are equal.
        _ => flags::HOST_UPDATE,
    }
}

struct Rendered {
    element: Element,
    hooks: Vec<Hook>,
    contexts: Vec<usize>,
    flags: u16,
    lanes: Lanes,
    did_change: bool,
}

/// What a changed value means for a fiber on the way down.
enum Reach {
    Affected,
    Continue,
    /// Provides its own value, so nothing below it is affected.
    Stop,
}

/// What screen readers get instead of the content. An empty label counts as none.
fn aria_label(label: &Option<Rc<str>>, is_screen_reader: bool) -> Option<Rc<str>> {
    label.as_ref().filter(|label| is_screen_reader && !label.is_empty()).cloned()
}

/// What a text element shows: its content, or the label that takes its place.
fn text_content(kind: &Kind, is_screen_reader: bool) -> TextContent {
    let (content, label) = match kind {
        Kind::StyledText { props, content } => (content, aria_label(&props.aria_label, is_screen_reader)),
        // Unlike an `aria-label`, this one can be empty.
        Kind::Transform { label, content, .. } => (content, label.clone().filter(|_| is_screen_reader)),
        _ => return TextContent::Children(Element::EMPTY),
    };
    label.map_or_else(|| content.clone(), |label| TextContent::Plain(Str::Shared(label)))
}

/// Children of a text element. Plain text is none, because its node gets it directly.
fn text_children(kind: &Kind, is_screen_reader: bool) -> Element {
    match text_content(kind, is_screen_reader) {
        TextContent::Children(children) => children,
        TextContent::Plain(_) => Element::EMPTY,
    }
}

/// The text of an element with nothing but plain text.
pub(super) fn plain_text(kind: &Kind, is_screen_reader: bool) -> Str {
    match text_content(kind, is_screen_reader) {
        TextContent::Plain(text) => text,
        TextContent::Children(_) => Str::Static(""),
    }
}

/// The DOM form of a text element. Screen readers get the text without styles.
pub(super) fn text_kind(kind: &Kind, background: Color, is_screen_reader: bool) -> Option<TextKind> {
    match kind {
        Kind::StyledText { props, .. } if is_screen_reader => Some(TextKind::Styled {
            props: TextProps { wrap: props.wrap, ..TextProps::default() },
            background: Color::Unset,
        }),
        Kind::StyledText { props, .. } => Some(TextKind::Styled { props: props.clone(), background }),
        Kind::Transform { .. } if is_screen_reader => Some(TextKind::Transform(None)),
        Kind::Transform { transform, .. } => Some(TextKind::Transform(transform.clone())),
        _ => None,
    }
}
