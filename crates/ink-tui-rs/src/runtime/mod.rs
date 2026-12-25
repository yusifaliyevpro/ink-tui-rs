//! A small React: components, hooks and an interruptible renderer.
//!
//! The structure follows React's reconciler. Rendering builds a second tree of fibers
//! ([`work`]) from the elements that components return ([`reconcile`]), one fiber at a time, so that
//! it can stop for more urgent work ([`schedule`]). Once the tree is complete it is committed to the
//! DOM in one go ([`commit`]).
//!
//! User code may call back into the runtime at any time. No part of the runtime may therefore stay
//! borrowed while a component, effect, updater or `Drop` implementation of a user type runs.

mod commit;
mod constant;
mod context;
mod element;
mod fiber;
mod handle;
mod hooks;
mod lanes;
mod reconcile;
mod resource;
mod schedule;
#[cfg(test)]
mod tests;
mod work;

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

pub use constant::Constant;
pub use context::{Context, create_context, use_context};
pub use element::{Children, Component, Element, IntoElement, IntoRender, TextChild};
pub(crate) use element::{ErrorBoundaryProps, Kind, List, Str, TextContent};
pub use hooks::{
    Callback, CallbackFn, CallbackProp, Dispatch, EveryRender, IntoCleanup, Ref, SetState, StartTransition,
    start_transition, use_callback, use_callback_prop, use_deferred_value, use_effect, use_effect_event,
    use_id, use_insertion_effect, use_layout_effect, use_memo, use_optional_callback_prop, use_reducer,
    use_ref, use_state, use_transition,
};
pub use resource::Resource;

use fiber::{Fiber, FiberId, Fibers};
use hooks::{Rendering, StateHook, StateQueue, Update};
use lanes::Lanes;

use crate::dom::Dom;
use crate::error::{Error, Origin};
use crate::event_loop;

/// More renders in a row than this mean that an effect keeps updating its own state.
const MAX_NESTED_UPDATES: usize = 50;

/// One mounted app.
pub(crate) struct Root {
    pub dom: Rc<RefCell<Dom>>,
    current: Cell<FiberId>,
    state: Rc<StateQueue>,
    pending: Cell<Lanes>,
    suspended: Cell<Lanes>,
    /// Suspended lanes whose data arrived.
    pinged: Cell<Lanes>,
    /// When each lane became pending. Work that waited too long is no longer interrupted.
    pending_since: [Cell<Option<f64>>; Lanes::COUNT],
    /// The scheduled task that will render this root, with its priority.
    task: Cell<Option<(u64, Lanes)>>,
    /// Labels replace content, and hidden elements are left out.
    is_screen_reader_enabled: bool,
    events: RootEvents,
}

/// What an app does when its tree changes.
pub(crate) struct RootEvents {
    /// The DOM was updated. Runs before layout effects.
    pub on_commit: std::boxed::Box<dyn Fn()>,
    /// An error reached the root, and everything was unmounted.
    pub on_uncaught: std::boxed::Box<dyn Fn(Error)>,
}

#[derive(Default)]
pub(crate) struct Runtime {
    fibers: RefCell<Fibers>,
    roots: RefCell<Vec<Rc<Root>>>,
    rendering: RefCell<Vec<Rendering>>,
    /// The render in progress, which may be paused.
    work: RefCell<Option<schedule::Work>>,
    /// What is read for every fiber: where the render goes on, what it renders and for whom.
    next_unit: Cell<Option<FiberId>>,
    work_lanes: Cell<Lanes>,
    is_screen_reader: Cell<bool>,
    is_rendering: Cell<bool>,
    is_committing: Cell<bool>,
    priority: Cell<Option<Lanes>>,
    is_in_transition: Cell<bool>,
    /// Updates made during a paused render, held back so that all of it sees the same state.
    staged: RefCell<Vec<Staged>>,
    scheduled: RefCell<Vec<Rc<Root>>>,
    has_scheduled_microtask: Cell<bool>,
    is_flushing: Cell<bool>,
    pending_passive: RefCell<Option<commit::PendingPassive>>,
    /// Errors from effects that no boundary took care of.
    uncaught: RefCell<Vec<(Rc<Root>, Error)>>,
    next_task: Cell<u64>,
    next_id: Cell<u64>,
    /// Renders in a row that were caused by the render before them.
    nested_updates: Cell<usize>,
}

struct Staged {
    fiber: FiberId,
    queue: Rc<StateQueue>,
    update: Update,
}

/// The runtime of the current thread.
pub(crate) fn runtime() -> &'static Runtime {
    thread_local! {
        // Leaking one runtime per thread makes it usable without borrowing the thread local.
        static RUNTIME: &'static Runtime = std::boxed::Box::leak(std::boxed::Box::default());
    }
    RUNTIME.with(|runtime| *runtime)
}

impl Runtime {
    pub fn create_root(
        &self,
        dom: Rc<RefCell<Dom>>,
        is_screen_reader_enabled: bool,
        events: RootEvents,
    ) -> Rc<Root> {
        let mut fiber = Fiber::new(Element::new(Kind::Root), Lanes::NONE);
        fiber.node = Some(dom.borrow().root);
        let id = self.fibers.borrow_mut().insert(fiber);
        // The root is like a component whose state is what it renders.
        let hook = StateHook::mount(
            id,
            Rc::new(Element::EMPTY),
            |a, b| matches!((a.downcast_ref(), b.downcast_ref()), (Some(a), Some(b)) if Element::ptr_eq(a, b)),
        );
        let state = Rc::clone(&hook.queue);
        self.fibers.borrow_mut()[id].hooks = vec![hooks::Hook::State(hook)].into();
        let root = Rc::new(Root {
            dom,
            current: Cell::new(id),
            state,
            pending: Cell::default(),
            suspended: Cell::default(),
            pinged: Cell::default(),
            pending_since: Default::default(),
            task: Cell::new(None),
            is_screen_reader_enabled,
            events,
        });
        self.roots.borrow_mut().push(Rc::clone(&root));
        root
    }

    /// Render `element` into the root. Takes effect once the update is processed.
    pub fn update_root(&self, root: &Root, element: Element) {
        let element: Rc<dyn Any> = Rc::new(element);
        self.dispatch(&root.state, Rc::new(move |_| Rc::clone(&element)));
    }

    /// Render `element` into the root and wait for it.
    pub fn update_root_sync(&self, root: &Root, element: Element) {
        self.with_priority(Lanes::SYNC, || self.update_root(root, element));
        self.flush_sync_work();
    }

    /// Unmount everything and forget the root.
    pub fn remove_root(&self, root: &Rc<Root>) {
        self.update_root_sync(root, Element::EMPTY);
        self.flush_passive_effects();
        self.roots.borrow_mut().retain(|other| !Rc::ptr_eq(other, root));
        self.scheduled.borrow_mut().retain(|other| !Rc::ptr_eq(other, root));
        root.pending.set(Lanes::NONE);
        root.task.set(None);
        let fiber = root.current.get();
        let alternate = self.fibers.borrow()[fiber].alternate;
        for id in std::iter::once(fiber).chain(alternate) {
            let _fiber = self.fibers.borrow_mut().remove(id);
        }
    }

    /// Whether an update is waiting for a scheduled task.
    pub fn has_pending_work(&self, root: &Root) -> bool {
        !root.pending.get().is_empty() && root.task.get().is_some()
    }

    /// Whether this is called from a component, an effect or something else that a render runs.
    pub fn is_busy(&self) -> bool {
        self.is_rendering.get() || self.is_committing.get() || self.is_flushing.get()
    }

    fn create_id(&self) -> Rc<str> {
        let id = self.next_id.get();
        self.next_id.set(id + 1);
        Rc::from(format!("_r_{id}_"))
    }

    fn next_task_id(&self) -> u64 {
        let id = self.next_task.get();
        self.next_task.set(id + 1);
        id
    }

    // ── Updates ──────────────────────────────────────────────────────

    pub fn with_priority<R>(&self, lane: Lanes, run: impl FnOnce() -> R) -> R {
        let previous = (self.priority.replace(Some(lane)), self.is_in_transition.replace(false));
        let result = run();
        self.priority.set(previous.0);
        self.is_in_transition.set(previous.1);
        result
    }

    /// Run an event handler. Its updates are rendered before the next event.
    pub fn with_discrete_priority<R>(&self, run: impl FnOnce() -> R) -> R {
        self.with_priority(Lanes::SYNC, run)
    }

    fn with_transition(&self, run: impl FnOnce()) {
        let previous = self.is_in_transition.replace(true);
        run();
        self.is_in_transition.set(previous);
    }

    fn update_lane(&self) -> Lanes {
        let render_lanes = self.render_lanes();
        if self.is_rendering.get() && !render_lanes.is_empty() {
            return render_lanes.lowest();
        }
        if self.is_in_transition.get() {
            return Lanes::TRANSITION;
        }
        self.priority.get().unwrap_or(Lanes::DEFAULT)
    }

    /// Queue a state update.
    fn dispatch(&self, queue: &Rc<StateQueue>, apply: Rc<dyn Fn(&Rc<dyn Any>) -> Rc<dyn Any>>) {
        // The component is gone, so there is nothing to update.
        let Some(fiber) = queue.fiber.get() else { return };
        if self.nested_updates.get() > MAX_NESTED_UPDATES {
            self.nested_updates.set(0);
            panic!(
                "Maximum update depth exceeded. This can happen when a component sets state in \
                 use_layout_effect on every render."
            );
        }
        let mut update = Update { lane: self.update_lane(), apply, eager: None };

        if let Some(rendering) = self.rendering.borrow_mut().last_mut() {
            let is_own =
                rendering.fiber == fiber || self.fibers.borrow()[fiber].alternate == Some(rendering.fiber);
            if is_own {
                rendering.has_render_update = true;
                queue.pending.borrow_mut().push(update);
                return;
            }
        }

        // With nothing else pending the result is certain, and an equal state needs no render.
        let is_idle = {
            let fibers = self.fibers.borrow();
            let fiber = &fibers[fiber];
            fiber.lanes.is_empty() && fiber.alternate.is_none_or(|id| fibers[id].lanes.is_empty())
        };
        if is_idle && queue.pending.borrow().is_empty() {
            let current = Rc::clone(&queue.last_rendered.borrow());
            let next = (update.apply)(&current);
            if (queue.are_equal)(&*current, &*next) {
                return;
            }
            update.eager = Some(next);
        }

        let lane = update.lane;
        self.add_lane(fiber, lane);
        self.staged.borrow_mut().push(Staged { fiber, queue: Rc::clone(queue), update });
        if self.work.borrow().is_none() {
            self.apply_staged_updates();
        }
        self.schedule_update(fiber, lane);
    }

    fn add_lane(&self, id: FiberId, lane: Lanes) {
        let mut fibers = self.fibers.borrow_mut();
        fibers[id].lanes |= lane;
        if let Some(alternate) = fibers[id].alternate {
            fibers[alternate].lanes |= lane;
        }
    }

    /// Tell everything above a fiber that there is work below. Returns the topmost fiber.
    fn mark_path_to_root(&self, id: FiberId, lane: Lanes) -> FiberId {
        let mut fibers = self.fibers.borrow_mut();
        let mut top = id;
        while let Some(parent) = fibers[top].parent {
            fibers[parent].child_lanes |= lane;
            if let Some(alternate) = fibers[parent].alternate {
                fibers[alternate].child_lanes |= lane;
            }
            top = parent;
        }
        top
    }

    fn apply_staged_updates(&self) {
        for Staged { fiber, queue, update } in self.staged.take() {
            if queue.fiber.get().is_some() {
                self.mark_path_to_root(fiber, update.lane);
                queue.pending.borrow_mut().push(update);
            }
        }
    }

    fn unprocessed_updates(&self, queue: &Rc<StateQueue>) -> Vec<Update> {
        let mut updates = queue.pending.borrow().clone();
        let staged = self.staged.borrow();
        updates.extend(staged.iter().filter(|s| Rc::ptr_eq(&s.queue, queue)).map(|s| s.update.clone()));
        updates
    }

    fn root_of(&self, id: FiberId) -> Option<Rc<Root>> {
        let fibers = self.fibers.borrow();
        let mut top = id;
        while let Some(parent) = fibers[top].parent {
            top = parent;
        }
        let alternate = fibers[top].alternate;
        let roots = self.roots.borrow();
        roots.iter().find(|root| root.current.get() == top || Some(root.current.get()) == alternate).cloned()
    }

    fn schedule_update(&self, fiber: FiberId, lane: Lanes) {
        let Some(root) = self.root_of(fiber) else { return };
        root.pending.set(root.pending.get() | lane);
        root.suspended.set(Lanes::NONE);
        root.pinged.set(Lanes::NONE);
        if !self.is_rendering.get()
            && let Some(work) = self.work.borrow_mut().as_mut().filter(|work| Rc::ptr_eq(&work.root, &root))
        {
            work.interleaved |= lane;
        }
        self.schedule_root(&root);
    }

    // ── Running user code ────────────────────────────────────────────

    /// Run user code and turn a panic into an error.
    pub fn guard<R>(&self, run: impl FnOnce() -> R) -> Result<R, Error> {
        panics::catch(run).map_err(Error::from_panic)
    }

    /// Names of a fiber's component and those around it.
    fn component_names(&self, id: FiberId) -> Vec<&'static str> {
        let fibers = self.fibers.borrow();
        std::iter::successors(Some(id), |id| fibers[*id].parent)
            .filter_map(|id| match &fibers[id].element.node()?.kind {
                Kind::Component(component) => Some(component.name()),
                _ => None,
            })
            .filter(|name| *name != "AppRoot")
            .collect()
    }

    fn render_lanes(&self) -> Lanes {
        self.work_lanes.get()
    }

    fn is_rendering_urgently(&self) -> bool {
        self.render_lanes().intersects(Lanes::URGENT)
    }

    /// Value of the closest provider above the component being rendered.
    pub(crate) fn read_context(&self, context: usize) -> Option<Rc<dyn Any>> {
        let fiber = {
            let mut rendering = self.rendering.borrow_mut();
            let rendering =
                rendering.last_mut().expect("use_context can only be called while a component renders");
            if !rendering.contexts.contains(&context) {
                rendering.contexts.push(context);
            }
            rendering.fiber
        };
        let fibers = self.fibers.borrow();
        let mut next = fibers[fiber].parent;
        while let Some(id) = next {
            let fiber = &fibers[id];
            if fiber.tag == fiber::Tag::Provider(context)
                && let Some(Kind::Provider(provider)) = fiber.element.node().map(|node| &node.kind)
            {
                return Some(Rc::clone(&provider.value));
            }
            next = fiber.parent;
        }
        None
    }

    /// Number of fibers in use, to find leaks in tests.
    #[cfg(test)]
    pub(crate) fn fiber_count(&self) -> usize {
        self.fibers.borrow().len()
    }
}

/// Catches panics, and keeps them from being printed over the app.
pub(crate) mod panics {
    use std::any::Any;
    use std::backtrace::{Backtrace, BacktraceStatus};
    use std::cell::{Cell, RefCell};
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::sync::Once;

    use super::Origin;

    pub struct Panic {
        pub payload: std::boxed::Box<dyn Any + Send>,
        pub origin: Option<Origin>,
        /// Only with `RUST_BACKTRACE`.
        pub backtrace: Option<String>,
    }

    thread_local! {
        static DEPTH: Cell<usize> = const { Cell::new(0) };
        static LAST: RefCell<(Option<Origin>, Option<String>)> = const { RefCell::new((None, None)) };
    }

    fn install_hook() {
        static HOOK: Once = Once::new();
        HOOK.call_once(|| {
            let default_hook = std::panic::take_hook();
            std::panic::set_hook(std::boxed::Box::new(move |info| {
                if cfg!(panic = "abort") {
                    // The process ends right after this.
                    crate::terminal::system::restore();
                }
                if cfg!(panic = "abort") || DEPTH.get() == 0 {
                    default_hook(info);
                    return;
                }
                let backtrace = Backtrace::capture();
                let backtrace =
                    (backtrace.status() == BacktraceStatus::Captured).then(|| backtrace.to_string());
                LAST.set((info.location().map(Into::into), backtrace));
            }));
        });
    }

    pub fn catch<R>(run: impl FnOnce() -> R) -> Result<R, Panic> {
        install_hook();
        DEPTH.set(DEPTH.get() + 1);
        let result = catch_unwind(AssertUnwindSafe(run));
        DEPTH.set(DEPTH.get() - 1);
        result.map_err(|payload| {
            let (origin, backtrace) = LAST.take();
            Panic { payload, origin, backtrace }
        })
    }
}

/// Render everything that is urgent right now, along with the updates made by `run`.
pub fn flush_sync<R>(run: impl FnOnce() -> R) -> R {
    let rt = runtime();
    let result = rt.with_discrete_priority(run);
    rt.flush_sync_work();
    result
}

/// A value that is only equal to itself and its copies, like an object in JavaScript.
///
/// Wrap state or props in it when comparing them is slow or impossible.
#[derive(Default)]
pub struct Shared<T: ?Sized>(Rc<T>);

impl<T> Shared<T> {
    /// Share a value.
    pub fn new(value: T) -> Self {
        Self(Rc::new(value))
    }

    /// The shared value itself.
    pub fn into_rc(self) -> Rc<T> {
        self.0
    }
}

/// For values without a known size: `Shared::from(Rc::new(value) as Rc<dyn Trait>)`.
impl<T: ?Sized> From<Rc<T>> for Shared<T> {
    fn from(value: Rc<T>) -> Self {
        Self(value)
    }
}

impl<T: ?Sized> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}

impl<T: ?Sized> PartialEq for Shared<T> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl<T: ?Sized> std::ops::Deref for Shared<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T: ?Sized + std::fmt::Debug> std::fmt::Debug for Shared<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// Waits a turn of the event loop, so that effects and scheduled renders get to run.
pub(crate) fn defer(run: impl FnOnce() + 'static) {
    event_loop::set_immediate(run);
}
