//! State that components keep between renders.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::fiber::{FiberId, SharedList, flags};
use super::handle::{self, Handle, RawHandle};
use super::lanes::Lanes;
use super::{Runtime, runtime};
use crate::error::Result;

/// One hook call of a component. Cloning only copies pointers.
#[derive(Clone)]
pub(crate) enum Hook {
    State(Rc<StateHook>),
    Effect(Rc<Effect>),
    Memo { value: Rc<dyn Any>, deps: Rc<dyn Any> },
    Ref(RawHandle),
    Callback(Rc<CallbackHook>),
    Id(Rc<str>),
    Deferred(Rc<dyn Any>),
}

impl Hook {
    /// The handle to release when the component unmounts.
    pub fn handle(&self) -> Option<RawHandle> {
        match self {
            Self::State(state) => state.queue.handle.get(),
            Self::Ref(handle) => Some(*handle),
            Self::Callback(callback) => Some(callback.handle),
            Self::Effect(_) | Self::Memo { .. } | Self::Id(_) | Self::Deferred(_) => None,
        }
    }
}

// ── State ────────────────────────────────────────────────────────────

type Value = Rc<dyn Any>;

#[derive(Clone)]
pub(crate) struct Update {
    /// Empty once the update was applied on top of a skipped one, so that it is never skipped.
    pub lane: Lanes,
    pub apply: Rc<dyn Fn(&Value) -> Value>,
    /// The result, if it was computed when the update was made.
    pub eager: Option<Value>,
}

impl Update {
    fn run(&self, state: &Value) -> Value {
        self.eager.clone().unwrap_or_else(|| (self.apply)(state))
    }
}

/// The part of a state hook that both fibers and all setters share.
pub(crate) struct StateQueue {
    /// Either fiber of the component, until it unmounts.
    pub fiber: Cell<Option<FiberId>>,
    pub pending: RefCell<Vec<Update>>,
    pub last_rendered: RefCell<Value>,
    pub are_equal: fn(&dyn Any, &dyn Any) -> bool,
    pub handle: Cell<Option<RawHandle>>,
}

pub(crate) struct StateHook {
    pub queue: Rc<StateQueue>,
    pub state: Value,
    /// State before the first skipped update, and everything from that update on.
    base_state: Value,
    base_queue: RefCell<Vec<Update>>,
}

impl StateHook {
    pub fn mount(fiber: FiberId, state: Value, are_equal: fn(&dyn Any, &dyn Any) -> bool) -> Rc<Self> {
        Rc::new(Self {
            queue: Rc::new(StateQueue {
                fiber: Cell::new(Some(fiber)),
                pending: RefCell::default(),
                last_rendered: RefCell::new(Rc::clone(&state)),
                are_equal,
                handle: Cell::new(None),
            }),
            base_state: Rc::clone(&state),
            base_queue: RefCell::default(),
            state,
        })
    }

    /// Apply the updates whose lanes are being rendered. Returns the new hook and the lanes of
    /// updates that were left out.
    pub fn process(&self, render_lanes: Lanes) -> (Rc<Self>, Lanes) {
        let mut updates = self.base_queue.borrow().clone();
        updates.append(&mut self.queue.pending.borrow_mut());
        // Kept on this hook too, in case the render in progress is thrown away.
        self.base_queue.borrow_mut().clone_from(&updates);

        let mut skipped = Lanes::NONE;
        let mut state = Rc::clone(&self.base_state);
        let mut base_state = None;
        let mut base_queue: Vec<Update> = Vec::new();
        for update in updates {
            if !render_lanes.contains(update.lane) {
                skipped |= update.lane;
                base_state.get_or_insert_with(|| Rc::clone(&state));
                base_queue.push(update);
                continue;
            }
            state = update.run(&state);
            // Everything after a skipped update has to be applied again on top of it.
            if !base_queue.is_empty() {
                base_queue.push(Update { lane: Lanes::NONE, ..update });
            }
        }
        // An equal value keeps the old one, so that comparing by address works.
        if (self.queue.are_equal)(&*state, &*self.state) {
            state = Rc::clone(&self.state);
        }
        *self.queue.last_rendered.borrow_mut() = Rc::clone(&state);
        let hook = Self {
            queue: Rc::clone(&self.queue),
            base_state: base_state.unwrap_or_else(|| Rc::clone(&state)),
            base_queue: RefCell::new(base_queue),
            state,
        };
        (Rc::new(hook), skipped)
    }

    /// Apply updates that were made while rendering the component itself.
    fn process_render_updates(&self) -> Rc<Self> {
        let updates = self.queue.pending.take();
        let mut state = Rc::clone(&self.state);
        for update in updates {
            state = update.run(&state);
        }
        if (self.queue.are_equal)(&*state, &*self.state) {
            state = Rc::clone(&self.state);
        }
        *self.queue.last_rendered.borrow_mut() = Rc::clone(&state);
        let base_queue = self.base_queue.borrow().clone();
        let base_state = if base_queue.is_empty() { &state } else { &self.base_state };
        Rc::new(Self {
            queue: Rc::clone(&self.queue),
            base_state: Rc::clone(base_state),
            base_queue: RefCell::new(base_queue),
            state,
        })
    }
}

fn values_equal<T: PartialEq + 'static>(a: &dyn Any, b: &dyn Any) -> bool {
    match (a.downcast_ref::<T>(), b.downcast_ref::<T>()) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

fn downcast<T: Clone + 'static>(value: &Value) -> T {
    value.downcast_ref::<T>().expect("hooks are called in the same order on every render").clone()
}

/// Changes a component's state. Returned by [`use_state`].
///
/// It is `Copy`, so it can be moved into any number of closures. It keeps working after the
/// component is gone, but then has no effect.
pub struct SetState<T: 'static> {
    queue: Handle<StateQueue>,
    marker: std::marker::PhantomData<fn(T) -> T>,
}

impl<T> Clone for SetState<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for SetState<T> {}

impl<T> PartialEq for SetState<T> {
    fn eq(&self, other: &Self) -> bool {
        self.queue == other.queue
    }
}

impl<T: Clone + PartialEq + 'static> SetState<T> {
    /// Replace the state. Setting an equal value does not render again.
    pub fn set(self, value: T) {
        let value: Value = Rc::new(value);
        self.dispatch(Rc::new(move |_| Rc::clone(&value)));
    }

    /// Compute the new state from the latest one: `set_count.update(|count| count + 1)`.
    ///
    /// The function may run more than once for the same update, so it should not have side effects.
    pub fn update(self, update: impl Fn(T) -> T + 'static) {
        self.dispatch(Rc::new(move |state| Rc::new(update(downcast(state)))));
    }

    /// The latest value, including updates that aren't on screen yet.
    ///
    /// Inside of a component, use the value from [`use_state`] instead. This one is for closures
    /// that live longer than one render.
    ///
    /// # Panics
    ///
    /// When the component was unmounted a long time ago.
    pub fn get(self) -> T {
        let queue = self.queue.get().expect("the component that owns this state was unmounted");
        let mut state = Rc::clone(&queue.last_rendered.borrow());
        for update in runtime().unprocessed_updates(&queue) {
            state = update.run(&state);
        }
        downcast(&state)
    }

    fn dispatch(self, apply: Rc<dyn Fn(&Value) -> Value>) {
        if let Some(queue) = self.queue.get() {
            runtime().dispatch(&queue, apply);
        }
    }
}

/// Keep a value between renders. Setting it renders the component again.
///
/// ```
/// use ink_tui::prelude::*;
///
/// #[component]
/// fn Counter() -> Element {
///     let (count, set_count) = use_state(|| 0);
///     use_input(move |_, key| {
///         if key.up_arrow {
///             set_count.update(|count| count + 1);
///         }
///     });
///     jsx! { <Text>"Count: " {count}</Text> }
/// }
/// ```
///
/// The first value is created by a function, so that it is only computed once. Types without a
/// useful `==` can be wrapped in [`Shared`](crate::Shared), which compares like a JavaScript object.
pub fn use_state<T: Clone + PartialEq + 'static>(initial: impl FnOnce() -> T) -> (T, SetState<T>) {
    let rt = runtime();
    let hook = rt.use_state_hook(|fiber| StateHook::mount(fiber, Rc::new(initial()), values_equal::<T>));
    let queue = &hook.queue;
    let handle = queue.handle.get().unwrap_or_else(|| {
        let handle = handle::insert(Rc::<StateQueue>::clone(queue));
        queue.handle.set(Some(handle));
        handle
    });
    let set = SetState { queue: Handle::from_raw(handle), marker: std::marker::PhantomData };
    (downcast(&hook.state), set)
}

/// Sends actions to a reducer. Returned by [`use_reducer`].
pub struct Dispatch<A: 'static>(Callback<fn(A)>);

impl<A> Clone for Dispatch<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A> Copy for Dispatch<A> {}

impl<A: 'static> Dispatch<A> {
    /// Pass an action to the reducer, and render again with the new state.
    pub fn dispatch(self, action: A) {
        self.0.call(action);
    }
}

/// Like [`use_state`], for state that changes in response to actions.
pub fn use_reducer<S: Clone + PartialEq + 'static, A: Clone + 'static>(
    reducer: impl Fn(S, A) -> S + 'static,
    initial: impl FnOnce() -> S,
) -> (S, Dispatch<A>) {
    let (state, set_state) = use_state(initial);
    let reducer = Rc::new(reducer);
    let dispatch = use_callback(move |action: A| {
        let reducer = Rc::clone(&reducer);
        set_state.update(move |state| reducer(state, action.clone()));
    });
    (state, Dispatch(dispatch))
}

// ── Effects ──────────────────────────────────────────────────────────

/// When an effect runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Phase {
    /// While the DOM is updated, before layout.
    Insertion,
    /// After layout, before anything else can happen.
    Layout,
    /// Soon after the update is on screen.
    Passive,
}

type Cleanup = std::boxed::Box<dyn FnOnce()>;

/// Runs an effect and returns its cleanup.
pub(crate) enum Create {
    Once(Option<std::boxed::Box<dyn FnOnce() -> Result<Option<Cleanup>>>>),
    Repeatable(std::boxed::Box<dyn FnMut() -> Result<Option<Cleanup>>>),
}

impl Create {
    fn run(&mut self) -> Result<Option<Cleanup>> {
        match self {
            Self::Once(create) => create.take().map_or(Ok(None), |create| create()),
            Self::Repeatable(create) => create(),
        }
    }
}

pub(crate) struct Effect {
    pub phase: Phase,
    /// The dependencies changed, so the effect has to run after this render.
    pub is_due: bool,
    create: RefCell<Create>,
    /// Strict mode runs effects twice, using the closure from its extra render.
    spare: RefCell<Option<Create>>,
    /// Shared by every render of the effect.
    cleanup: Rc<RefCell<Option<Cleanup>>>,
    deps: Rc<dyn Any>,
}

impl Effect {
    pub fn mount(&self) -> Result {
        let create = self.spare.borrow_mut().take();
        let cleanup = match create {
            Some(mut create) => create.run(),
            None => self.create.borrow_mut().run(),
        };
        *self.cleanup.borrow_mut() = cleanup?;
        Ok(())
    }

    pub fn unmount(&self) -> Result {
        let cleanup = self.cleanup.borrow_mut().take();
        if let Some(cleanup) = cleanup {
            cleanup();
        }
        Ok(())
    }
}

/// What an effect returns: nothing, or a function that cleans up after it.
#[diagnostic::on_unimplemented(
    message = "an effect can't return `{Self}`",
    note = "end the effect with `;` to return nothing, or return a closure that cleans up"
)]
pub trait IntoCleanup {
    /// The function to call before the effect runs again and when the component goes away.
    fn into_cleanup(self) -> Result<Option<std::boxed::Box<dyn FnOnce()>>>;
}

impl IntoCleanup for () {
    /// The function to call before the effect runs again and when the component goes away.
    fn into_cleanup(self) -> Result<Option<Cleanup>> {
        Ok(None)
    }
}

impl<F: FnOnce() + 'static> IntoCleanup for F {
    /// The function to call before the effect runs again and when the component goes away.
    fn into_cleanup(self) -> Result<Option<Cleanup>> {
        Ok(Some(std::boxed::Box::new(self)))
    }
}

impl<F: FnOnce() + 'static> IntoCleanup for Option<F> {
    /// The function to call before the effect runs again and when the component goes away.
    fn into_cleanup(self) -> Result<Option<Cleanup>> {
        Ok(self.map(|cleanup| std::boxed::Box::new(cleanup) as Cleanup))
    }
}

/// An error is handled like one of the component itself.
impl<C: IntoCleanup> IntoCleanup for Result<C> {
    /// The function to call before the effect runs again and when the component goes away.
    fn into_cleanup(self) -> Result<Option<Cleanup>> {
        self?.into_cleanup()
    }
}

/// Dependencies that are never equal, for effects that run after every render.
///
/// The counterpart of leaving out the dependency array in React.
#[derive(Clone, Copy, Debug)]
pub struct EveryRender;

impl PartialEq for EveryRender {
    fn eq(&self, _: &Self) -> bool {
        false
    }
}

fn use_effect_hook<D: PartialEq + 'static>(phase: Phase, create: Create, deps: D) {
    runtime().use_hook(|slot| {
        let previous = match slot.previous.take() {
            Some(Hook::Effect(previous)) => Some(previous),
            Some(_) => panic!("hooks are called in the same order on every render"),
            None => None,
        };
        let is_due = match &slot.committed {
            Some(Hook::Effect(committed)) => committed.deps.downcast_ref::<D>() != Some(&deps),
            _ => true,
        };
        if is_due {
            slot.flags |= if phase == Phase::Passive { flags::PASSIVE } else { flags::UPDATE };
        }
        // The closure of strict mode's extra render becomes the spare one.
        let spare = previous
            .as_ref()
            .filter(|_| slot.is_strict_rerender)
            .map(|previous| std::mem::replace(&mut *previous.create.borrow_mut(), Create::Once(None)));
        Hook::Effect(Rc::new(Effect {
            phase,
            is_due,
            create: RefCell::new(create),
            spare: RefCell::new(spare),
            cleanup: previous.map(|previous| Rc::clone(&previous.cleanup)).unwrap_or_default(),
            deps: Rc::new(deps),
        }))
    });
}

/// Run `effect` after the component was rendered and `deps` changed.
///
/// Use it to start timers, load data or subscribe to something. It may return a closure that
/// cleans up before the next run and when the component unmounts.
///
/// ```
/// # use ink_tui::prelude::*;
/// # use std::time::Duration;
/// #[component]
/// fn Clock() -> Element {
///     let (seconds, set_seconds) = use_state(|| 0);
///     use_effect(
///         move || {
///             let timer = set_interval(move || set_seconds.update(|s| s + 1), Duration::from_secs(1));
///             move || timer.clear()
///         },
///         (),
///     );
///     jsx! { <Text>{seconds} "s"</Text> }
/// }
/// ```
///
/// `deps` is anything that can be compared: `()` to run once, `[count]` or `(count, name)` to run
/// when one of them changes, or [`EveryRender`].
pub fn use_effect<C: IntoCleanup>(effect: impl FnOnce() -> C + 'static, deps: impl PartialEq + 'static) {
    let create = std::boxed::Box::new(move || effect().into_cleanup());
    use_effect_hook(Phase::Passive, Create::Once(Some(create)), deps);
}

/// Like [`use_effect`], but runs right after layout and before anything else happens. State set
/// here is rendered before the user sees the first version.
///
/// The effect can run again when content that was hidden by a suspense boundary is shown.
pub fn use_layout_effect<C: IntoCleanup>(
    mut effect: impl FnMut() -> C + 'static,
    deps: impl PartialEq + 'static,
) {
    let create = std::boxed::Box::new(move || effect().into_cleanup());
    use_effect_hook(Phase::Layout, Create::Repeatable(create), deps);
}

/// Like [`use_layout_effect`], but runs even earlier, before the new layout is calculated.
pub fn use_insertion_effect<C: IntoCleanup>(
    mut effect: impl FnMut() -> C + 'static,
    deps: impl PartialEq + 'static,
) {
    let create = std::boxed::Box::new(move || effect().into_cleanup());
    use_effect_hook(Phase::Insertion, Create::Repeatable(create), deps);
}

// ── Refs, memos and ids ──────────────────────────────────────────────

/// A value that components can change without rendering again. Returned by [`use_ref`].
///
/// It is `Copy`, so every closure that captures it sees the same value.
pub struct Ref<T: 'static>(Handle<RefCell<T>>);

impl<T> Clone for Ref<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Ref<T> {}

impl<T> PartialEq for Ref<T> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<T: 'static> Ref<T> {
    fn cell(self) -> Rc<RefCell<T>> {
        self.0.get().expect("the component that owns this ref was unmounted a long time ago")
    }

    /// A copy of the current value.
    pub fn current(self) -> T
    where
        T: Clone,
    {
        self.cell().borrow().clone()
    }

    /// Look at the value without copying it.
    pub fn with<R>(self, read: impl FnOnce(&T) -> R) -> R {
        read(&self.cell().borrow())
    }

    /// Replace the value. This doesn't render anything.
    pub fn set(self, value: T) {
        if let Some(cell) = self.0.get() {
            // Dropping the old value may run code that uses this ref.
            let _old = cell.replace(value);
        }
    }

    /// Change the value in place and return whatever `change` returns.
    pub fn update<R>(self, change: impl FnOnce(&mut T) -> R) -> R {
        change(&mut self.cell().borrow_mut())
    }
}

/// Keep a value between renders that does not affect what is rendered, like a timer or a
/// reference to a [`Box`](crate::Box).
pub fn use_ref<T: 'static>(initial: T) -> Ref<T> {
    let hook = runtime().use_hook(|slot| match slot.previous.take() {
        Some(hook) => hook,
        None => Hook::Ref(handle::insert(Rc::new(RefCell::new(initial)))),
    });
    match hook {
        Hook::Ref(handle) => Ref(Handle::from_raw(handle)),
        _ => panic!("hooks are called in the same order on every render"),
    }
}

/// Cache the result of a calculation until `deps` change.
pub fn use_memo<T: Clone + 'static, D: PartialEq + 'static>(calculate: impl FnOnce() -> T, deps: D) -> T {
    let hook = runtime().use_hook(|slot| {
        if let Some(Hook::Memo { value, deps: previous }) = &slot.previous
            && previous.downcast_ref::<D>() == Some(&deps)
        {
            return Hook::Memo { value: Rc::clone(value), deps: Rc::clone(previous) };
        }
        Hook::Memo { value: Rc::new(calculate()), deps: Rc::new(deps) }
    });
    match hook {
        Hook::Memo { value, .. } => downcast(&value),
        _ => panic!("hooks are called in the same order on every render"),
    }
}

/// An id that is unique in the app and stays the same for the life of the component.
pub fn use_id() -> Rc<str> {
    let rt = runtime();
    let hook = rt.use_hook(|slot| slot.previous.take().unwrap_or_else(|| Hook::Id(rt.create_id())));
    match hook {
        Hook::Id(id) => id,
        _ => panic!("hooks are called in the same order on every render"),
    }
}

// ── Callbacks ────────────────────────────────────────────────────────

pub(crate) struct CallbackHook {
    pub handle: RawHandle,
    slot: Rc<RefCell<Value>>,
    /// The function from the latest render, which takes over once that render is on screen.
    next: Value,
}

impl CallbackHook {
    pub fn commit(&self) {
        let _old = self.slot.replace(Rc::clone(&self.next));
    }
}

/// A function that components can pass around freely.
///
/// The type parameter is the function's signature, so `Callback<fn(String, usize)>` takes a string
/// and a number. It is `Copy`, stays the same for the life of the component that created it, and
/// always calls the function from the latest render.
pub struct Callback<F: 'static = fn()>(Handle<RefCell<Value>>, std::marker::PhantomData<fn(F)>);

impl<F> Clone for Callback<F> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<F> Copy for Callback<F> {}

impl<F> PartialEq for Callback<F> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

/// Functions that can become a [`Callback`] with the signature `S`.
pub trait CallbackFn<S>: 'static {
    #[doc(hidden)]
    fn erase(self) -> Rc<dyn Any>;
}

/// A callback as a component receives it: a function written in place, or an existing callback.
pub struct CallbackProp<S: 'static>(CallbackSource<S>);

enum CallbackSource<S: 'static> {
    Function(Value),
    Existing(Callback<S>),
}

impl<S> Clone for CallbackProp<S> {
    fn clone(&self) -> Self {
        Self(match &self.0 {
            CallbackSource::Function(function) => CallbackSource::Function(Rc::clone(function)),
            CallbackSource::Existing(callback) => CallbackSource::Existing(*callback),
        })
    }
}

impl<S> PartialEq for CallbackProp<S> {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (CallbackSource::Function(a), CallbackSource::Function(b)) => Rc::ptr_eq(a, b),
            (CallbackSource::Existing(a), CallbackSource::Existing(b)) => a == b,
            _ => false,
        }
    }
}

impl<S> CallbackProp<S> {
    /// Wrap a function.
    pub fn new(function: impl CallbackFn<S>) -> Self {
        Self(CallbackSource::Function(function.erase()))
    }
}

impl<S> From<Callback<S>> for CallbackProp<S> {
    fn from(callback: Callback<S>) -> Self {
        Self(CallbackSource::Existing(callback))
    }
}

macro_rules! callbacks {
    ($(($($arg:ident: $type:ident),*)),+ $(,)?) => {$(
        impl<$($type: 'static,)* R: 'static> Callback<fn($($type),*) -> R> {
            /// # Panics
            ///
            /// When the component that owns the callback was unmounted a long time ago.
            pub fn call(self, $($arg: $type),*) -> R {
                let slot = self.0.get().expect("the component that owns this callback was unmounted");
                let function = Rc::clone(&slot.borrow());
                let function = function
                    .downcast_ref::<std::boxed::Box<dyn Fn($($type),*) -> R>>()
                    .expect("callbacks keep their signature");
                function($($arg),*)
            }
        }

        impl<Function, $($type: 'static,)* R: 'static> CallbackFn<fn($($type),*) -> R> for Function
        where
            Function: Fn($($type),*) -> R + 'static,
        {
            fn erase(self) -> Rc<dyn Any> {
                Rc::new(std::boxed::Box::new(self) as std::boxed::Box<dyn Fn($($type),*) -> R>)
            }
        }
    )+};
}

callbacks!((), (a: A), (a: A, b: B), (a: A, b: B, c: C), (a: A, b: B, c: C, d: D));

fn use_callback_hook<S: 'static>(next: Value) -> Callback<S> {
    let hook = runtime().use_hook(|slot| {
        slot.flags |= flags::EVENT;
        let (handle, cell) = match slot.previous.take() {
            Some(Hook::Callback(previous)) => (previous.handle, Rc::clone(&previous.slot)),
            Some(_) => panic!("hooks are called in the same order on every render"),
            None => {
                let cell = Rc::new(RefCell::new(Rc::clone(&next)));
                (handle::insert(Rc::<RefCell<Value>>::clone(&cell)), cell)
            }
        };
        Hook::Callback(Rc::new(CallbackHook { handle, slot: cell, next }))
    });
    match hook {
        Hook::Callback(callback) => Callback(Handle::from_raw(callback.handle), std::marker::PhantomData),
        _ => panic!("hooks are called in the same order on every render"),
    }
}

/// Turn a closure into a [`Callback`]. Unlike in React there is no dependency list, because the
/// callback always calls the closure from the latest render.
///
/// It must not be called while rendering, only from effects, event handlers and other callbacks.
pub fn use_callback<S: 'static>(function: impl CallbackFn<S>) -> Callback<S> {
    use_callback_hook(function.erase())
}

/// React's name for the same thing.
pub fn use_effect_event<S: 'static>(function: impl CallbackFn<S>) -> Callback<S> {
    use_callback_hook(function.erase())
}

/// Used by `#[component]` to turn callback props into [`Callback`]s.
#[doc(hidden)]
pub fn use_callback_prop<S: 'static>(prop: &CallbackProp<S>) -> Callback<S> {
    match &prop.0 {
        CallbackSource::Function(function) => use_callback_hook(Rc::clone(function)),
        CallbackSource::Existing(callback) => {
            // The hook is still called, so that the prop can switch between both kinds.
            use_callback_hook::<S>(Rc::new(()));
            *callback
        }
    }
}

#[doc(hidden)]
pub fn use_optional_callback_prop<S: 'static>(prop: Option<&CallbackProp<S>>) -> Option<Callback<S>> {
    if prop.is_none() {
        // Keeps the number of hooks the same when the prop comes and goes.
        use_callback_hook::<S>(Rc::new(()));
    }
    prop.map(use_callback_prop)
}

// ── Transitions ──────────────────────────────────────────────────────

/// Starts transitions. Returned by [`use_transition`].
#[derive(Clone, Copy, PartialEq)]
pub struct StartTransition(SetState<bool>);

impl StartTransition {
    /// Mark the updates made by `action` as not urgent.
    pub fn start(self, action: impl FnOnce()) {
        runtime().with_priority(Lanes::DEFAULT, || self.0.set(true));
        start_transition(|| {
            self.0.set(false);
            action();
        });
    }
}

/// Render updates in the background. Returns whether that is still going on, and what to start
/// such updates with.
///
/// Typing and other urgent updates interrupt a transition instead of waiting for it.
pub fn use_transition() -> (bool, StartTransition) {
    let (is_pending, set_pending) = use_state(|| false);
    (is_pending, StartTransition(set_pending))
}

/// Mark the updates made by `action` as not urgent, without tracking when they are done.
pub fn start_transition(action: impl FnOnce()) {
    runtime().with_transition(action);
}

/// A copy of `value` that lags behind while more urgent updates are rendered.
pub fn use_deferred_value<T: Clone + PartialEq + 'static>(value: T) -> T {
    let rt = runtime();
    let hook = rt.use_hook(|slot| {
        let Some(Hook::Deferred(previous)) = &slot.previous else {
            return Hook::Deferred(Rc::new(value));
        };
        if previous.downcast_ref::<T>() == Some(&value) {
            return Hook::Deferred(Rc::clone(previous));
        }
        if rt.is_rendering_urgently() {
            slot.lanes |= Lanes::DEFERRED;
            return Hook::Deferred(Rc::clone(previous));
        }
        slot.did_change = true;
        Hook::Deferred(Rc::new(value))
    });
    match hook {
        Hook::Deferred(value) => downcast(&value),
        _ => panic!("hooks are called in the same order on every render"),
    }
}

// ── Calling hooks ────────────────────────────────────────────────────

/// The component that is being rendered.
pub(crate) struct Rendering {
    pub fiber: FiberId,
    pub index: usize,
    /// Hooks of this render so far. A repeated pass starts from those of the pass before.
    pub hooks: Vec<Hook>,
    /// Hooks of the last committed render.
    pub previous: Option<SharedList<Hook>>,
    pub contexts: Vec<usize>,
    pub is_rerender: bool,
    pub is_strict_rerender: bool,
    pub has_render_update: bool,
    pub flags: u16,
    /// Lanes of updates that this render left out.
    pub lanes: Lanes,
    pub did_change: bool,
}

/// What a hook gets to work with.
pub(crate) struct Slot {
    /// The hook to continue from. Differs from the committed one when rendering repeatedly.
    pub previous: Option<Hook>,
    pub committed: Option<Hook>,
    pub is_rerender: bool,
    pub is_strict_rerender: bool,
    pub flags: u16,
    pub lanes: Lanes,
    pub did_change: bool,
}

const OUTSIDE_COMPONENT: &str =
    "hooks can only be called while a component renders, not from effects, event handlers or other functions";

impl Runtime {
    /// Run the next hook of the component being rendered.
    pub fn use_hook(&self, hook: impl FnOnce(&mut Slot) -> Hook) -> Hook {
        let mut slot = {
            let mut rendering = self.rendering.borrow_mut();
            let rendering = rendering.last_mut().expect(OUTSIDE_COMPONENT);
            let index = rendering.index;
            let committed = rendering.previous.as_ref().map(|hooks| {
                hooks.get(index).cloned().expect(
                    "rendered more hooks than during the previous render; hooks can't be called conditionally",
                )
            });
            Slot {
                previous: if rendering.is_rerender {
                    rendering.hooks.get(index).cloned()
                } else {
                    committed.clone()
                },
                committed,
                is_rerender: rendering.is_rerender,
                is_strict_rerender: rendering.is_strict_rerender,
                flags: 0,
                lanes: Lanes::NONE,
                did_change: false,
            }
        };
        // Runs user code, so the runtime must not be borrowed here.
        let hook = hook(&mut slot);
        let mut rendering = self.rendering.borrow_mut();
        let rendering = rendering.last_mut().expect(OUTSIDE_COMPONENT);
        match rendering.hooks.get_mut(rendering.index) {
            Some(existing) => *existing = hook.clone(),
            None => rendering.hooks.push(hook.clone()),
        }
        rendering.index += 1;
        rendering.flags |= slot.flags;
        rendering.lanes |= slot.lanes;
        rendering.did_change |= slot.did_change;
        hook
    }

    fn use_state_hook(&self, mount: impl FnOnce(FiberId) -> Rc<StateHook>) -> Rc<StateHook> {
        let render_lanes = self.render_lanes();
        let fiber = self.rendering.borrow().last().expect(OUTSIDE_COMPONENT).fiber;
        let hook = self.use_hook(|slot| {
            let Some(previous) = &slot.previous else { return Hook::State(mount(fiber)) };
            let Hook::State(previous) = previous else {
                panic!("hooks are called in the same order on every render")
            };
            let next = if slot.is_rerender {
                previous.process_render_updates()
            } else {
                let (next, skipped) = previous.process(render_lanes);
                slot.lanes |= skipped;
                next
            };
            slot.did_change |= !Rc::ptr_eq(&next.state, &previous.state);
            Hook::State(next)
        });
        match hook {
            Hook::State(state) => state,
            _ => unreachable!("the hook was just created"),
        }
    }
}
