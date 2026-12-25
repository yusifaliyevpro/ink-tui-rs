//! Puts a finished tree on screen.
//!
//! A commit runs in phases, each of which goes over the tree once: DOM changes with insertion
//! effects and cleanups, then layout, then layout effects and refs. Passive effects follow in a
//! later turn of the event loop, or right away after an urgent update.

use std::rc::Rc;

use super::element::{Kind, Str};
use super::fiber::{FiberId, Tag, flags};
use super::hooks::{Effect, Hook, Phase};
use super::lanes::Lanes;
use super::work::{plain_text, release_hooks, text_kind};
use super::{Root, Runtime, constant, defer, runtime};
use crate::dom::{DomElement, NodeId};
use crate::error::{Error, Result};

/// Effects that still have to run for the last commit.
pub(super) struct PendingPassive {
    tree: FiberId,
    deleted: Vec<FiberId>,
    strict: StrictComponents,
}

/// New components in strict mode, whose effects run twice.
#[derive(Default)]
struct StrictComponents {
    parents_first: Vec<FiberId>,
    children_first: Vec<FiberId>,
}

struct Commit<'a> {
    root: &'a Rc<Root>,
    deleted: Vec<FiberId>,
    strict: StrictComponents,
}

impl Runtime {
    pub(super) fn commit(&self, root: &Rc<Root>, lanes: Lanes) {
        let Some(work) = self.take_work() else { return };
        let tree = work.tree;
        let (remaining, all_flags) = {
            let fibers = self.fibers.borrow();
            let fiber = &fibers[tree];
            (fiber.lanes | fiber.child_lanes, fiber.flags | fiber.subtree_flags)
        };
        root.pending.set(remaining);
        root.suspended.set(Lanes::NONE);
        root.pinged.set(Lanes::NONE);
        root.task.set(None);
        for (index, _) in (!remaining).iter() {
            root.pending_since[index].set(None);
        }

        self.is_committing.set(true);
        let mut commit = Commit { root, deleted: Vec::new(), strict: StrictComponents::default() };
        // Updates made by effects are rendered before anything else gets to run.
        self.with_priority(Lanes::SYNC, || {
            if all_flags & flags::EVENT != 0 {
                self.commit_events(tree);
            }
            if constant::take_was_used() || all_flags & flags::MUTATION != 0 {
                self.commit_mutation(&mut commit, tree);
                root.current.set(tree);
                (root.events.on_commit)();
            }
            root.current.set(tree);
            if all_flags & flags::LAYOUT != 0 {
                self.commit_layout(&mut commit, tree);
            }
        });
        self.is_committing.set(false);

        let Commit { deleted, strict, .. } = commit;
        if all_flags & flags::PASSIVE != 0 || !deleted.is_empty() || !strict.parents_first.is_empty() {
            *self.pending_passive.borrow_mut() = Some(PendingPassive { tree, deleted, strict });
            if lanes.intersects(Lanes::SYNC) {
                self.flush_passive_effects();
            } else {
                defer(|| {
                    runtime().flush_passive_effects();
                });
            }
        }

        let is_nested = root.pending.get().intersects(Lanes::SYNC);
        self.nested_updates.set(if is_nested { self.nested_updates.get() + 1 } else { 0 });
        self.report_uncaught_errors();
        self.flush_sync_work();
    }

    fn for_children(&self, id: FiberId, mut visit: impl FnMut(FiberId)) {
        let mut next = self.fibers.borrow()[id].child;
        while let Some(child) = next {
            // Read first, because the visit may release the child.
            next = self.fibers.borrow()[child].sibling;
            visit(child);
        }
    }

    /// Visit the children, if there is any work of this kind below.
    fn for_children_with(&self, id: FiberId, mask: u16, visit: impl FnMut(FiberId)) {
        if self.fibers.borrow()[id].subtree_flags & mask != 0 {
            self.for_children(id, visit);
        }
    }

    fn commit_events(&self, id: FiberId) {
        self.for_children_with(id, flags::EVENT, |child| self.commit_events(child));
        let (fiber_flags, hooks) = {
            let fibers = self.fibers.borrow();
            (fibers[id].flags, fibers[id].hooks.clone())
        };
        if fiber_flags & flags::EVENT != 0 {
            for hook in hooks.iter() {
                if let Hook::Callback(callback) = hook {
                    callback.commit();
                }
            }
        }
    }

    // ── DOM changes ──────────────────────────────────────────────────

    fn commit_mutation(&self, commit: &mut Commit<'_>, id: FiberId) {
        let (deletions, has_work_below) = {
            let mut fibers = self.fibers.borrow_mut();
            let fiber = &mut fibers[id];
            (fiber.deletions.take(), fiber.subtree_flags & flags::MUTATION != 0)
        };
        for child in deletions.into_iter().flat_map(|deletions| *deletions) {
            self.commit_deletion(commit, child);
        }
        if has_work_below {
            self.for_children(id, |child| self.commit_mutation(commit, child));
        }

        let (fiber_flags, tag, node, current) = {
            let fibers = self.fibers.borrow();
            let fiber = &fibers[id];
            (fiber.flags, fiber.tag, fiber.node, fiber.alternate)
        };
        if fiber_flags & flags::MUTATION == 0 {
            return;
        }
        if fiber_flags & flags::PLACEMENT != 0 {
            self.commit_placement(commit, id);
        }
        match tag {
            Tag::Component(_) if fiber_flags & flags::UPDATE != 0 => {
                self.unmount_effects(id, Phase::Insertion, true);
                self.mount_effects(id, Phase::Insertion, true);
                self.unmount_effects(id, Phase::Layout, true);
            }
            Tag::Box | Tag::StyledText | Tag::Transform | Tag::Text => {
                if fiber_flags & flags::REF != 0
                    && let Some(current) = current
                {
                    self.detach_ref(current);
                }
                if let (true, Some(node)) = (fiber_flags & flags::HOST_UPDATE != 0, node) {
                    self.commit_node_update(commit, id, node);
                }
            }
            Tag::Offscreen if fiber_flags & flags::VISIBILITY != 0 => {
                let is_hidden = self.fibers.borrow()[id].is_suspended;
                if is_hidden {
                    self.for_visible_below(id, &|fiber| {
                        self.unmount_effects(fiber, Phase::Layout, false);
                        self.detach_ref(fiber);
                    });
                }
                self.set_hidden(commit, id, is_hidden);
            }
            Tag::Suspense if fiber_flags & flags::UPDATE != 0 => self.attach_retry(id),
            _ => {}
        }
    }

    fn commit_node_update(&self, commit: &Commit<'_>, id: FiberId, node: NodeId) {
        let (element, background) = {
            let fibers = self.fibers.borrow();
            (fibers[id].element.clone(), fibers[id].background)
        };
        let mut dom = commit.root.dom.borrow_mut();
        match element.node().map(|node| &node.kind) {
            Some(Kind::Text(text)) => dom.set_text(node, text.clone()),
            Some(Kind::Box { props, .. }) => dom.update_box(node, Rc::clone(props)),
            Some(kind) => {
                let is_screen_reader = commit.root.is_screen_reader_enabled;
                if let Some(props) = text_kind(kind, background, is_screen_reader) {
                    dom.update_text(node, props, plain_text(kind, is_screen_reader));
                }
            }
            None => {}
        }
    }

    /// Insert the DOM nodes of a new or moved fiber at the right place.
    fn commit_placement(&self, commit: &Commit<'_>, id: FiberId) {
        let (parent, before) = {
            let fibers = self.fibers.borrow();
            let mut ancestor = fibers[id].parent;
            let parent = loop {
                let Some(id) = ancestor else { return };
                if fibers[id].tag.is_host() || fibers[id].tag == Tag::Root {
                    break fibers[id].node;
                }
                ancestor = fibers[id].parent;
            };
            (parent, self.next_placed_node(id))
        };
        let Some(parent) = parent else { return };
        let own = self.fibers.borrow()[id].node;
        let nodes = own.map_or_else(|| self.top_nodes(id), |node| vec![node]);
        let mut dom = commit.root.dom.borrow_mut();
        for node in nodes {
            dom.insert_before(parent, node, before);
        }
        drop(dom);
        self.fibers.borrow_mut()[id].flags &= !flags::PLACEMENT;
    }

    /// The DOM node that follows a fiber and is already in place.
    fn next_placed_node(&self, id: FiberId) -> Option<NodeId> {
        let fibers = self.fibers.borrow();
        let mut next = id;
        'siblings: loop {
            while fibers[next].sibling.is_none() {
                let parent = fibers[next].parent?;
                if fibers[parent].tag.is_host() || fibers[parent].tag == Tag::Root {
                    return None;
                }
                next = parent;
            }
            next = fibers[next].sibling?;
            while !fibers[next].tag.has_node() {
                match fibers[next].child {
                    Some(child) if fibers[next].flags & flags::PLACEMENT == 0 => next = child,
                    _ => continue 'siblings,
                }
            }
            if fibers[next].flags & flags::PLACEMENT == 0 {
                return fibers[next].node;
            }
        }
    }

    fn commit_deletion(&self, commit: &mut Commit<'_>, id: FiberId) {
        self.unmount_subtree(id);
        let own = self.fibers.borrow()[id].node;
        let nodes = own.map_or_else(|| self.top_nodes(id), |node| vec![node]);
        let mut dom = commit.root.dom.borrow_mut();
        for node in nodes {
            dom.remove(node);
        }
        commit.deleted.push(id);
    }

    /// Clean up after insertion and layout effects, parents first.
    fn unmount_subtree(&self, id: FiberId) {
        self.unmount_effects(id, Phase::Insertion, false);
        self.unmount_effects(id, Phase::Layout, false);
        self.detach_ref(id);
        self.for_children(id, |child| self.unmount_subtree(child));
    }

    fn set_hidden(&self, commit: &Commit<'_>, id: FiberId, is_hidden: bool) {
        self.for_children(id, |child| {
            let (node, element) = {
                let fibers = self.fibers.borrow();
                (fibers[child].node, fibers[child].element.clone())
            };
            let Some(node) = node else {
                self.set_hidden(commit, child, is_hidden);
                return;
            };
            let mut dom = commit.root.dom.borrow_mut();
            match element.node().map(|node| &node.kind) {
                Some(Kind::Text(text)) => {
                    dom.set_text(node, if is_hidden { Str::Static("") } else { text.clone() });
                }
                _ => dom.set_hidden(node, is_hidden),
            }
        });
    }

    /// Visit everything below a boundary's content, except what another boundary hides.
    fn for_visible_below(&self, id: FiberId, visit: &dyn Fn(FiberId)) {
        self.for_children(id, |child| {
            let is_hidden = {
                let fibers = self.fibers.borrow();
                fibers[child].tag == Tag::Offscreen && fibers[child].is_suspended
            };
            if !is_hidden {
                self.for_visible_below(child, visit);
                visit(child);
            }
        });
    }

    /// Render the content again once the data it waits for has arrived.
    fn attach_retry(&self, id: FiberId) {
        let (suspenders, token) = {
            let mut fibers = self.fibers.borrow_mut();
            let fiber = fibers[id].boundary_mut();
            (std::mem::take(&mut fiber.suspenders), Rc::downgrade(&fiber.token))
        };
        for suspender in suspenders {
            let token = token.clone();
            suspender.on_ready(std::boxed::Box::new(move || {
                // The token is gone when the boundary was unmounted.
                if token.strong_count() > 0 {
                    runtime().retry(id);
                }
            }));
        }
    }

    // ── Layout effects ───────────────────────────────────────────────

    fn commit_layout(&self, commit: &mut Commit<'_>, id: FiberId) {
        let (fiber_flags, tag, is_hidden) = {
            let fibers = self.fibers.borrow();
            (fibers[id].flags, fibers[id].tag, fibers[id].is_suspended)
        };
        if tag == Tag::Offscreen && fiber_flags & flags::VISIBILITY != 0 && !is_hidden {
            // Shown again, so every layout effect inside runs, changed or not.
            self.for_visible_below(id, &|fiber| {
                self.mount_effects(fiber, Phase::Layout, false);
                self.attach_ref(commit.root, fiber);
            });
            return;
        }
        let is_strict = fiber_flags & flags::STRICT != 0;
        if is_strict {
            commit.strict.parents_first.push(id);
        }
        self.for_children_with(id, flags::LAYOUT, |child| self.commit_layout(commit, child));
        if is_strict {
            commit.strict.children_first.push(id);
        }

        if fiber_flags & flags::UPDATE != 0 && matches!(tag, Tag::Component(_)) {
            self.mount_effects(id, Phase::Layout, true);
        }
        if fiber_flags & flags::REF != 0 {
            self.attach_ref(commit.root, id);
        }
        if fiber_flags & flags::CALLBACK != 0 {
            self.report_to_boundary(id);
        }
    }

    fn report_to_boundary(&self, id: FiberId) {
        let (element, error) = {
            let mut fibers = self.fibers.borrow_mut();
            let boundary = fibers[id].boundary_mut();
            boundary.has_reported_error = true;
            let error = boundary.error.clone();
            (fibers[id].element.clone(), error)
        };
        if let (Some(Kind::ErrorBoundary { boundary, .. }), Some(error)) =
            (element.node().map(|node| &node.kind), error)
            && let Some(on_error) = &boundary.on_error
        {
            self.run_effect(id, || {
                on_error(error);
                Ok(())
            });
        }
    }

    fn with_node_ref(&self, id: FiberId, run: impl FnOnce(super::Ref<Option<DomElement>>, NodeId)) {
        let (element, node) = {
            let fibers = self.fibers.borrow();
            (fibers[id].memoized.clone(), fibers[id].node)
        };
        if let (Some(Kind::Box { props, .. }), Some(node)) = (element.node().map(|node| &node.kind), node)
            && let Some(node_ref) = props.node_ref
        {
            run(node_ref, node);
        }
    }

    fn attach_ref(&self, root: &Root, id: FiberId) {
        self.with_node_ref(id, |node_ref, node| {
            node_ref.set(Some(DomElement::new(Rc::downgrade(&root.dom), node)));
        });
    }

    fn detach_ref(&self, id: FiberId) {
        self.with_node_ref(id, |node_ref, _| node_ref.set(None));
    }

    // ── Running effects ──────────────────────────────────────────────

    /// Run user code that belongs to a fiber, passing a panic on to the closest error boundary.
    fn run_effect(&self, id: FiberId, run: impl FnOnce() -> Result) {
        if let Err(error) = self.guard(run).flatten() {
            self.capture_commit_error(id, error);
        }
    }

    fn for_effects(&self, id: FiberId, phase: Phase, only_due: bool, run: impl Fn(&Effect) -> Result) {
        let hooks = self.fibers.borrow()[id].hooks.clone();
        for hook in hooks.iter() {
            if let Hook::Effect(effect) = hook
                && effect.phase == phase
                && (effect.is_due || !only_due)
            {
                self.run_effect(id, || run(effect));
            }
        }
    }

    fn mount_effects(&self, id: FiberId, phase: Phase, only_due: bool) {
        self.for_effects(id, phase, only_due, Effect::mount);
    }

    fn unmount_effects(&self, id: FiberId, phase: Phase, only_due: bool) {
        self.for_effects(id, phase, only_due, Effect::unmount);
    }

    fn capture_commit_error(&self, source: FiberId, error: Error) {
        error.set_components(self.component_names(source));
        let mut next = self.fibers.borrow()[source].parent;
        while let Some(id) = next {
            let mut fibers = self.fibers.borrow_mut();
            if fibers[id].tag == Tag::ErrorBoundary && fibers[id].error().is_none() {
                let alternate = fibers[id].alternate;
                for id in std::iter::once(id).chain(alternate) {
                    fibers[id].boundary_mut().error = Some(error.clone());
                }
                drop(fibers);
                self.add_lane(id, Lanes::SYNC);
                self.mark_path_to_root(id, Lanes::SYNC);
                self.schedule_update(id, Lanes::SYNC);
                return;
            }
            next = fibers[id].parent;
        }
        if let Some(root) = self.root_of(source) {
            self.uncaught.borrow_mut().push((root, error));
        }
    }

    fn report_uncaught_errors(&self) {
        for (root, error) in self.uncaught.take() {
            self.fail(&root, error);
        }
    }

    // ── Passive effects ──────────────────────────────────────────────

    /// Run the effects of the last commit, if they haven't run yet.
    pub(crate) fn flush_passive_effects(&self) -> bool {
        if self.is_committing.get() || self.is_rendering.get() {
            return false;
        }
        let Some(PendingPassive { tree, deleted, strict }) = self.pending_passive.borrow_mut().take() else {
            return false;
        };
        self.is_committing.set(true);
        self.with_priority(Lanes::DEFAULT, || {
            for &id in &deleted {
                self.unmount_passive_subtree(id);
            }
            self.commit_passive_unmount(tree);
            self.commit_passive_mount(tree);
            self.repeat_effects(&strict);
        });
        self.is_committing.set(false);
        for id in deleted {
            self.release_subtree(id);
        }
        self.report_uncaught_errors();
        self.flush_sync_work();
        true
    }

    fn unmount_passive_subtree(&self, id: FiberId) {
        self.unmount_effects(id, Phase::Passive, false);
        self.for_children(id, |child| self.unmount_passive_subtree(child));
    }

    fn commit_passive_unmount(&self, id: FiberId) {
        self.for_children_with(id, flags::PASSIVE, |child| self.commit_passive_unmount(child));
        if self.fibers.borrow()[id].flags & flags::PASSIVE != 0 {
            self.unmount_effects(id, Phase::Passive, true);
        }
    }

    fn commit_passive_mount(&self, id: FiberId) {
        self.for_children_with(id, flags::PASSIVE, |child| self.commit_passive_mount(child));
        if self.fibers.borrow()[id].flags & flags::PASSIVE != 0 {
            self.mount_effects(id, Phase::Passive, true);
        }
    }

    /// Strict mode mounts new components, unmounts them and mounts them again, to show whether
    /// their effects clean up after themselves.
    fn repeat_effects(&self, components: &StrictComponents) {
        let StrictComponents { parents_first, children_first } = components;
        for &id in parents_first {
            self.unmount_effects(id, Phase::Layout, false);
        }
        for &id in parents_first {
            self.unmount_effects(id, Phase::Passive, false);
        }
        for &id in children_first {
            self.mount_effects(id, Phase::Layout, false);
        }
        for &id in children_first {
            self.mount_effects(id, Phase::Passive, false);
        }
    }

    fn release_subtree(&self, id: FiberId) {
        self.for_children(id, |child| self.release_subtree(child));
        let fiber = self.fibers.borrow_mut().remove(id);
        if let Some(fiber) = fiber {
            release_hooks(&fiber.hooks);
            if let Some(alternate) = fiber.alternate {
                let _alternate = self.fibers.borrow_mut().remove(alternate);
            }
        }
    }
}
