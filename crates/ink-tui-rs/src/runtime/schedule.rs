//! Decides what to render when.
//!
//! Urgent updates are rendered in a microtask or in the next task, without interruption. Transitions
//! are rendered in slices, so that input and timers get their turn in between.

use std::rc::Rc;

use super::fiber::FiberId;
use super::lanes::Lanes;
use super::{Root, Runtime, runtime};
use crate::error::Error;
use crate::event_loop::{self, queue_microtask, set_immediate};

/// How long a slice of interruptible work may take, in milliseconds.
const SLICE: f64 = 5.0;
/// Interruptible work that has waited this long is finished without further interruptions.
const EXPIRATION: f64 = 5000.0;

/// A render in progress.
pub(super) struct Work {
    pub root: Rc<Root>,
    pub lanes: Lanes,
    /// Root of the tree being built.
    pub tree: FiberId,
    pub next: Option<FiberId>,
    pub status: Status,
    /// Updates and pings that arrived while the render was paused.
    pub interleaved: Lanes,
    pub pinged: Lanes,
}

#[derive(Clone)]
pub(super) enum Status {
    InProgress,
    Completed,
    /// Shows the fallback of a new boundary.
    Suspended,
    /// Would replace visible content with a fallback, which only urgent updates may do.
    SuspendedWithDelay,
    /// Suspended without any boundary, so there is nothing to show.
    SuspendedAtRoot,
    /// No error boundary caught this error.
    Failed(Error),
}

impl Runtime {
    pub(super) fn schedule_root(&self, root: &Rc<Root>) {
        let is_scheduled = self.scheduled.borrow().iter().any(|other| Rc::ptr_eq(other, root));
        if !is_scheduled {
            self.scheduled.borrow_mut().push(Rc::clone(root));
        }
        if !self.has_scheduled_microtask.replace(true) {
            queue_microtask(|| runtime().process_schedule());
        }
    }

    fn process_schedule(&self) {
        self.has_scheduled_microtask.set(false);
        let roots = self.scheduled.borrow().clone();
        let mut has_sync_work = false;
        for root in roots {
            let lanes = self.schedule_task(&root);
            has_sync_work |= lanes.intersects(Lanes::SYNC);
            if lanes.is_empty() {
                self.scheduled.borrow_mut().retain(|other| !Rc::ptr_eq(other, &root));
            }
        }
        if has_sync_work {
            self.flush_sync_work();
        }
    }

    /// Lanes to render next. A paused render goes on unless there is something more urgent.
    fn next_lanes(&self, root: &Rc<Root>) -> Lanes {
        let pending = root.pending.get();
        let suspended = root.suspended.get();
        let ready = pending & !suspended;
        let ready = if ready.is_empty() { pending & root.pinged.get() } else { ready };
        let next = ready.most_urgent();
        let current =
            self.work.borrow().as_ref().filter(|work| Rc::ptr_eq(&work.root, root)).map(|w| w.lanes);
        match current {
            Some(current)
                if !next.is_empty()
                    && !current.intersects(suspended)
                    && !next.is_more_urgent_than(current) =>
            {
                current
            }
            _ => next,
        }
    }

    /// Make sure there is a task for the root's next render, and return its lanes.
    fn schedule_task(&self, root: &Rc<Root>) -> Lanes {
        let now = event_loop::now();
        for (index, _) in root.pending.get().iter() {
            let since = &root.pending_since[index];
            since.set(since.get().or(Some(now)));
        }

        let lanes = self.next_lanes(root);
        if lanes.is_empty() || lanes.intersects(Lanes::SYNC) {
            root.task.set(None);
            return lanes;
        }
        let priority = lanes.lowest();
        if root.task.get().is_none_or(|(_, scheduled)| scheduled != priority) {
            let id = self.next_task_id();
            root.task.set(Some((id, priority)));
            self.post_task(root, id);
        }
        lanes
    }

    fn post_task(&self, root: &Rc<Root>, id: u64) {
        let root = Rc::clone(root);
        set_immediate(move || runtime().run_task(&root, id));
    }

    fn run_task(&self, root: &Rc<Root>, id: u64) {
        let is_current = |root: &Root| root.task.get().is_some_and(|(task, _)| task == id);
        // Replaced by a task with another priority, or no longer needed.
        if !is_current(root) {
            return;
        }
        self.flush_passive_effects();
        if !is_current(root) {
            return;
        }
        let lanes = self.next_lanes(root);
        if lanes.is_empty() {
            root.task.set(None);
            return;
        }
        self.render_and_commit(root, lanes, false);
        self.schedule_task(root);
        if is_current(root) {
            // Paused in the middle, so go on in the next turn.
            self.post_task(root, id);
        }
    }

    /// Render all pending updates with the highest priority, on every root.
    pub(crate) fn flush_sync_work(&self) {
        if self.is_rendering.get() || self.is_committing.get() || self.is_flushing.replace(true) {
            return;
        }
        loop {
            let roots = self.scheduled.borrow().clone();
            let mut did_work = false;
            for root in roots {
                let lanes = self.next_lanes(&root);
                if lanes.intersects(Lanes::SYNC) {
                    self.flush_passive_effects();
                    let lanes = self.next_lanes(&root);
                    if lanes.intersects(Lanes::SYNC) {
                        self.render_and_commit(&root, lanes, true);
                    }
                    did_work = true;
                }
            }
            if !did_work {
                break;
            }
        }
        self.is_flushing.set(false);
    }

    fn render_and_commit(&self, root: &Rc<Root>, lanes: Lanes, is_sync: bool) {
        let now = event_loop::now();
        let has_expired = lanes
            .iter()
            .any(|(index, _)| root.pending_since[index].get().is_some_and(|since| now - since >= EXPIRATION));
        let deadline = (!is_sync && !lanes.intersects(Lanes::URGENT) && !has_expired).then_some(now + SLICE);

        match self.render(root, lanes, deadline) {
            Status::InProgress => {}
            Status::SuspendedWithDelay if !lanes.intersects(Lanes::URGENT) => self.suspend(root, lanes),
            Status::SuspendedAtRoot => self.suspend(root, lanes),
            Status::Failed(error) => self.fail(root, error),
            Status::Completed | Status::Suspended | Status::SuspendedWithDelay => self.commit(root, lanes),
        }
        self.schedule_root(root);
    }

    /// Put the lanes aside until the data they wait for arrives.
    fn suspend(&self, root: &Root, lanes: Lanes) {
        let Some(work) = self.work.borrow_mut().take() else { return };
        self.discard(work.tree);
        self.apply_staged_updates();
        let lanes = lanes & !work.interleaved & !work.pinged;
        root.suspended.set(root.suspended.get() | lanes);
        root.pinged.set(root.pinged.get() & !lanes);
    }

    /// Unmount everything after an error that nobody handled.
    pub(super) fn fail(&self, root: &Rc<Root>, error: Error) {
        if let Some(work) = self.work.borrow_mut().take() {
            self.discard(work.tree);
        }
        self.apply_staged_updates();
        self.with_priority(Lanes::SYNC, || self.update_root(root, super::Element::EMPTY));
        let lanes = root.pending.get();
        if let Status::Completed = self.render(root, lanes, None) {
            self.commit(root, lanes);
        }
        (root.events.on_uncaught)(error);
    }

    /// Build the next tree, until it is complete or the deadline has passed.
    fn render(&self, root: &Rc<Root>, lanes: Lanes, deadline: Option<f64>) -> Status {
        let continues = self
            .work
            .borrow()
            .as_ref()
            .is_some_and(|work| Rc::ptr_eq(&work.root, root) && work.lanes == lanes);
        if !continues {
            self.start_work(root, lanes);
        }

        self.is_rendering.set(true);
        loop {
            let next = self.work.borrow().as_ref().and_then(|work| work.next);
            let Some(unit) = next else { break };
            if deadline.is_some_and(|deadline| event_loop::now() >= deadline) {
                self.is_rendering.set(false);
                return Status::InProgress;
            }
            self.perform_unit(unit);
        }
        self.is_rendering.set(false);
        self.apply_staged_updates();

        let mut work = self.work.borrow_mut();
        let Some(work) = work.as_mut() else { return Status::InProgress };
        if let Status::InProgress = work.status {
            work.status = Status::Completed;
        }
        work.status.clone()
    }

    fn start_work(&self, root: &Rc<Root>, lanes: Lanes) {
        let abandoned = self.work.borrow_mut().take();
        if let Some(work) = abandoned {
            self.discard(work.tree);
        }
        self.apply_staged_updates();
        let current = root.current.get();
        let element = self.fibers.borrow()[current].element.clone();
        let tree = self.create_work_in_progress(current, element);
        *self.work.borrow_mut() = Some(Work {
            root: Rc::clone(root),
            lanes,
            tree,
            next: Some(tree),
            status: Status::InProgress,
            interleaved: Lanes::NONE,
            pinged: Lanes::NONE,
        });
    }

    pub(super) fn set_next_unit(&self, next: Option<FiberId>) {
        if let Some(work) = self.work.borrow_mut().as_mut() {
            work.next = next;
        }
    }

    pub(super) fn set_status(&self, status: Status) {
        if let Some(work) = self.work.borrow_mut().as_mut() {
            work.status = status;
        }
    }

    /// Data arrived for a render that is waiting outside of the tree.
    pub(super) fn ping(&self, root: &Rc<Root>, lanes: Lanes) {
        root.pinged.set(root.pinged.get() | (root.suspended.get() & lanes));
        let mut restart = false;
        if let Some(work) = self.work.borrow_mut().as_mut().filter(|work| Rc::ptr_eq(&work.root, root)) {
            work.pinged |= lanes;
            restart = work.lanes.intersects(lanes) && matches!(work.status, Status::SuspendedWithDelay);
        }
        if restart && !self.is_rendering.get() {
            self.start_work(root, lanes);
        }
        self.schedule_root(root);
    }

    /// Data arrived for a boundary that shows its fallback.
    pub(super) fn retry(&self, boundary: FiberId) {
        self.add_lane(boundary, Lanes::RETRY);
        self.mark_path_to_root(boundary, Lanes::RETRY);
        if let Some(root) = self.root_of(boundary) {
            root.pending.set(root.pending.get() | Lanes::RETRY);
            root.suspended.set(root.suspended.get() & !Lanes::RETRY);
            self.schedule_root(&root);
        }
    }
}
