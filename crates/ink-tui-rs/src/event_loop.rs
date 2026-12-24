//! A single-threaded event loop with the ordering of Node's: microtasks run after every callback,
//! then timers, then events from other threads, then tasks queued with [`set_immediate`].
//!
//! Every thread has its own loop. Time can be frozen and advanced by hand, which is how the tests
//! run timers and animations without waiting.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, VecDeque};
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Wake, Waker};
use std::time::{Duration, Instant};

type Callback = Box<dyn FnOnce()>;
type RemoteCallback = Box<dyn FnOnce() + Send>;
type LocalFuture = Pin<Box<dyn Future<Output = ()>>>;

/// Identifies a timer so it can be cancelled. Copying it is free, and clearing it twice is fine.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Timer(u64);

impl Timer {
    /// Cancel the timer. Does nothing if it already ran.
    pub fn clear(self) {
        with(|events| events.timers.borrow_mut().remove(&self.0));
    }
}

enum TimerKind {
    Once(Callback),
    Repeating(Box<dyn FnMut()>, Duration),
}

struct EventLoop {
    microtasks: RefCell<VecDeque<Callback>>,
    immediates: RefCell<VecDeque<Callback>>,
    timers: RefCell<HashMap<u64, TimerKind>>,
    /// Due times in milliseconds since the start of the loop, soonest first.
    deadlines: RefCell<BinaryHeap<Reverse<(Millis, u64)>>>,
    next_id: Cell<u64>,
    clock: Clock,
    sender: mpsc::Sender<RemoteCallback>,
    receiver: mpsc::Receiver<RemoteCallback>,
    /// Outside work that will still send something, such as input or a background thread.
    keep_alive: Cell<usize>,
    futures: RefCell<HashMap<u64, LocalFuture>>,
    /// The other ends of [`Sender`]s.
    receivers: RefCell<HashMap<u64, Rc<dyn Any>>>,
    /// The future that is being polled, and whether it cancelled itself meanwhile.
    polling: RefCell<Vec<(u64, bool)>>,
}

/// A finite number of milliseconds.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
struct Millis(f64);

impl Eq for Millis {}

#[allow(clippy::derive_ord_xor_partial_ord)]
impl Ord for Millis {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}

struct Clock {
    start: Instant,
    /// Set while time is controlled by hand.
    frozen: Cell<Option<f64>>,
}

thread_local! {
    static EVENTS: EventLoop = {
        let (sender, receiver) = mpsc::channel();
        EventLoop {
            microtasks: RefCell::default(),
            immediates: RefCell::default(),
            timers: RefCell::default(),
            deadlines: RefCell::default(),
            next_id: Cell::new(0),
            clock: Clock { start: Instant::now(), frozen: Cell::new(None) },
            sender,
            receiver,
            keep_alive: Cell::new(0),
            futures: RefCell::default(),
            receivers: RefCell::default(),
            polling: RefCell::default(),
        }
    };
}

fn with<R>(f: impl FnOnce(&EventLoop) -> R) -> R {
    EVENTS.with(f)
}

/// Whether this thread is ending, and thread locals are gone or about to be.
pub(crate) fn is_ending() -> bool {
    EVENTS.try_with(|_| ()).is_err()
}

impl EventLoop {
    fn now(&self) -> f64 {
        self.clock.frozen.get().unwrap_or_else(|| self.clock.start.elapsed().as_secs_f64() * 1000.0)
    }

    fn next_id(&self) -> u64 {
        self.next_id.replace(self.next_id.get() + 1)
    }

    fn add_timer(&self, kind: TimerKind, delay: Duration) -> Timer {
        let id = self.next_id();
        self.timers.borrow_mut().insert(id, kind);
        self.deadlines.borrow_mut().push(Reverse((Millis(self.now() + millis(delay)), id)));
        Timer(id)
    }

    /// When the next timer is due, skipping cancelled ones.
    fn next_deadline(&self) -> Option<f64> {
        let mut deadlines = self.deadlines.borrow_mut();
        while let Some(Reverse((due, id))) = deadlines.peek() {
            if self.timers.borrow().contains_key(id) {
                return Some(due.0);
            }
            deadlines.pop();
        }
        None
    }

    fn run_due_timer(&self) -> bool {
        let now = self.now();
        if self.next_deadline().is_none_or(|due| due > now) {
            return false;
        }
        let Some(Reverse((_, id))) = self.deadlines.borrow_mut().pop() else { return false };
        let timer = self.timers.borrow_mut().remove(&id);
        match timer {
            Some(TimerKind::Once(callback)) => callback(),
            Some(TimerKind::Repeating(mut callback, interval)) => {
                // Registered while it runs, so that the callback can clear its own interval.
                let placeholder = TimerKind::Once(Box::new(|| {}));
                self.timers.borrow_mut().insert(id, placeholder);
                callback();
                let mut timers = self.timers.borrow_mut();
                if let Some(timer) = timers.get_mut(&id) {
                    *timer = TimerKind::Repeating(callback, interval);
                    let due = Millis(now + millis(interval).max(1.0));
                    self.deadlines.borrow_mut().push(Reverse((due, id)));
                }
            }
            None => {}
        }
        true
    }
}

/// Timers can seem to be early by this many milliseconds, because durations are rounded. Whoever
/// compares times has to allow for it, or would set the timer again for next to nothing.
pub(crate) const TIMER_PRECISION: f64 = 1e-3;

fn millis(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

/// Milliseconds since the loop started, with fractions.
pub fn now() -> f64 {
    with(EventLoop::now)
}

/// Run `callback` before anything else happens.
pub fn queue_microtask(callback: impl FnOnce() + 'static) {
    with(|events| events.microtasks.borrow_mut().push_back(Box::new(callback)));
}

/// Run `callback` in a later turn of the loop.
pub fn set_immediate(callback: impl FnOnce() + 'static) {
    with(|events| events.immediates.borrow_mut().push_back(Box::new(callback)));
}

/// Run `callback` once after `delay`.
pub fn set_timeout(callback: impl FnOnce() + 'static, delay: Duration) -> Timer {
    with(|events| events.add_timer(TimerKind::Once(Box::new(callback)), delay))
}

/// Run `callback` every `interval` until the timer is cleared.
pub fn set_interval(callback: impl FnMut() + 'static, interval: Duration) -> Timer {
    with(|events| events.add_timer(TimerKind::Repeating(Box::new(callback), interval), interval))
}

/// Queues callbacks on the event loop it was created on, from any thread.
#[derive(Clone)]
pub struct Remote(mpsc::Sender<RemoteCallback>);

impl Remote {
    /// Run a callback on the thread of the event loop.
    pub fn send(&self, callback: impl FnOnce() + Send + 'static) {
        // The loop only goes away together with its thread, and then there is nobody left to run it.
        let _ = self.0.send(Box::new(callback));
    }
}

/// A handle that other threads can use to run something on this one.
pub fn remote() -> Remote {
    with(|events| Remote(events.sender.clone()))
}

/// Keeps the loop waiting for outside events until it is dropped.
pub struct KeepAlive(());

/// Keep the event loop running for as long as the returned value exists.
pub fn keep_alive() -> KeepAlive {
    with(|events| events.keep_alive.set(events.keep_alive.get() + 1));
    KeepAlive(())
}

impl Drop for KeepAlive {
    fn drop(&mut self) {
        // Futures that never finished are dropped together with the loop.
        let _ = EVENTS.try_with(|events| events.keep_alive.set(events.keep_alive.get() - 1));
    }
}

/// Run everything that is queued to happen right after the current callback.
pub fn run_microtasks() {
    while let Some(callback) = with(|events| events.microtasks.borrow_mut().pop_front()) {
        callback();
    }
}

/// Run one callback and the microtasks it queues. Returns false when nothing is ready.
pub fn run_once() -> bool {
    run_microtasks();
    let ran = EVENTS.with(EventLoop::run_due_timer)
        || match with(|events| events.receiver.try_recv()) {
            Ok(callback) => {
                callback();
                true
            }
            Err(_) => match with(|events| events.immediates.borrow_mut().pop_front()) {
                Some(callback) => {
                    callback();
                    true
                }
                None => false,
            },
        };
    run_microtasks();
    ran
}

/// Run everything that is ready now, without waiting for timers or other threads.
pub fn run_ready() {
    while run_once() {}
}

/// Run the loop until `is_done`, sleeping while there is nothing to do. Returns false if the loop
/// ran out of work first, which is when a Node process would exit.
pub fn run_until(is_done: impl Fn() -> bool) -> bool {
    loop {
        run_microtasks();
        if is_done() {
            return true;
        }
        if run_once() {
            continue;
        }
        let (deadline, is_kept_alive) = with(|events| (events.next_deadline(), events.keep_alive.get() > 0));
        // There is no point in waiting for a clock that stands still.
        if let (Some(due), true) = (deadline, with(|events| events.clock.frozen.get().is_some())) {
            with(|events| events.clock.frozen.set(Some(due)));
            continue;
        }
        let received = match deadline {
            Some(due) => {
                let wait = Duration::from_secs_f64((due - now()).max(0.0) / 1000.0);
                with(|events| events.receiver.recv_timeout(wait))
            }
            None if is_kept_alive => {
                with(|events| events.receiver.recv().map_err(|_| RecvTimeoutError::Disconnected))
            }
            None => return false,
        };
        if let Ok(callback) = received {
            callback();
        }
    }
}

struct FutureWaker {
    id: u64,
    // `Waker` has to be `Sync`, which a plain channel sender is not guaranteed to be everywhere.
    remote: Mutex<Remote>,
}

impl Wake for FutureWaker {
    fn wake(self: Arc<Self>) {
        let id = self.id;
        if let Ok(remote) = self.remote.lock() {
            remote.send(move || poll_future(id));
        }
    }
}

/// Run a future on this thread's event loop. It may use state setters and other handles freely.
///
/// An effect can return the task, and it is cancelled when the effect runs again. That way, an old answer
/// never replaces a newer one:
///
/// ```
/// # use ink_tui::prelude::*;
/// # fn search(query: &str) -> String { query.to_uppercase() }
/// #[component]
/// fn Search(query: String) -> Element {
///     let (result, set_result) = use_state(String::new);
///     let wanted = query.clone();
///     use_effect(
///         move || {
///             spawn(async move {
///                 set_result.set(spawn_blocking(move || search(&wanted)).await);
///             })
///         },
///         [query],
///     );
///     jsx! { <Text>{result}</Text> }
/// }
/// # let app = ink_tui::testing::render(jsx! { <Search query="crab" /> });
/// # app.wait_until_exit().unwrap();
/// # assert_eq!(app.last_frame(), "CRAB");
/// ```
pub fn spawn(future: impl Future<Output = ()> + 'static) -> Task {
    spawn_task(future)
}

/// A future that is running on the event loop. Returned by [`spawn`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Task(u64);

impl Task {
    /// Drop the future without finishing it. Does nothing if it is done already.
    ///
    /// Work that [`spawn_blocking`] started still finishes, but nobody gets the result.
    pub fn cancel(self) {
        let _future = with(|events| events.futures.borrow_mut().remove(&self.0));
        with(|events| {
            for (id, is_cancelled) in events.polling.borrow_mut().iter_mut() {
                *is_cancelled |= *id == self.0;
            }
        });
    }
}

pub(crate) fn spawn_task(future: impl Future<Output = ()> + 'static) -> Task {
    let keep_alive = keep_alive();
    let future = async move {
        let _keep_alive = keep_alive;
        future.await;
    };
    let id = with(|events| {
        let id = events.next_id();
        events.futures.borrow_mut().insert(id, Box::pin(future));
        id
    });
    queue_microtask(move || poll_future(id));
    Task(id)
}

fn poll_future(id: u64) {
    // Taken out while it runs, because it may spawn other futures.
    let Some(mut future) = with(|events| events.futures.borrow_mut().remove(&id)) else { return };
    let waker = Waker::from(Arc::new(FutureWaker { id, remote: Mutex::new(remote()) }));
    with(|events| events.polling.borrow_mut().push((id, false)));
    let is_pending = future.as_mut().poll(&mut Context::from_waker(&waker)).is_pending();
    let is_cancelled =
        with(|events| events.polling.borrow_mut().pop()).is_some_and(|(_, cancelled)| cancelled);
    if is_pending && !is_cancelled {
        with(|events| events.futures.borrow_mut().insert(id, future));
    }
}

struct Shared<T> {
    value: Option<T>,
    waker: Option<Waker>,
}

/// Resolves with the result of work that runs elsewhere.
struct Completion<T>(Arc<Mutex<Shared<T>>>);

impl<T> Future for Completion<T> {
    type Output = T;

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<T> {
        let mut shared = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        match shared.value.take() {
            Some(value) => Poll::Ready(value),
            None => {
                shared.waker = Some(context.waker().clone());
                Poll::Pending
            }
        }
    }
}

fn completion<T>() -> (Completion<T>, impl FnOnce(T)) {
    let shared = Arc::new(Mutex::new(Shared { value: None, waker: None }));
    let completion = Completion(Arc::clone(&shared));
    let complete = move |value| {
        let waker = {
            let mut shared = shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            shared.value = Some(value);
            shared.waker.take()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    };
    (completion, complete)
}

/// Run blocking work on its own thread and wait for the result without blocking the UI.
///
/// ```no_run
/// # use ink_tui::{spawn, spawn_blocking};
/// spawn(async {
///     let text = spawn_blocking(|| std::fs::read_to_string("Cargo.toml")).await;
/// });
/// ```
pub fn spawn_blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> impl Future<Output = T> {
    let (completion, complete) = completion();
    std::thread::spawn(move || complete(work()));
    completion
}

/// Sends values to the function given to [`channel`], from any thread.
pub struct Sender<T>(Arc<Channel<T>>);

struct Channel<T> {
    id: u64,
    remote: Mutex<Remote>,
    marker: std::marker::PhantomData<fn(T)>,
}

impl<T> Clone for Sender<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T> Channel<T> {
    fn run(&self, callback: impl FnOnce() + Send + 'static) {
        self.remote.lock().unwrap_or_else(std::sync::PoisonError::into_inner).send(callback);
    }
}

impl<T: Send + 'static> Sender<T> {
    /// Send a value to the receiving end, which handles it on the thread of the app.
    pub fn send(&self, value: T) {
        let id = self.0.id;
        self.0.run(move || {
            let receiver = with(|events| events.receivers.borrow().get(&id).cloned());
            if let Some(receiver) = receiver.and_then(|receiver| receiver.downcast::<Receiver<T>>().ok()) {
                (receiver.on_value)(value);
            }
        });
    }
}

impl<T> Drop for Channel<T> {
    fn drop(&mut self) {
        let id = self.id;
        self.run(move || drop(with(|events| events.receivers.borrow_mut().remove(&id))));
    }
}

struct Receiver<T> {
    on_value: Box<dyn Fn(T)>,
    _keep_alive: KeepAlive,
}

/// Pass values from other threads to a function on the UI thread, for example to show progress.
/// State setters can't leave the UI thread, but the sender can.
///
/// ```
/// use ink_tui::prelude::*;
///
/// #[component]
/// fn Download() -> Element {
///     let (percent, set_percent) = use_state(|| 0);
///     use_effect(
///         move || {
///             let progress = channel(move |percent| set_percent.set(percent));
///             std::thread::spawn(move || {
///                 for percent in (0..=100).step_by(20) {
///                     progress.send(percent);
///                 }
///             });
///         },
///         (),
///     );
///     jsx! { <Text>{percent} "%"</Text> }
/// }
///
/// let app = ink_tui::testing::render(jsx! { <Download /> });
/// app.wait_until_exit().unwrap();
/// assert_eq!(app.last_frame(), "100%");
/// ```
///
/// The app keeps running as long as there is a sender.
pub fn channel<T: Send + 'static>(on_value: impl Fn(T) + 'static) -> Sender<T> {
    let receiver = Receiver { on_value: Box::new(on_value), _keep_alive: keep_alive() };
    let id = with(|events| {
        let id = events.next_id();
        events.receivers.borrow_mut().insert(id, Rc::new(receiver));
        id
    });
    Sender(Arc::new(Channel { id, remote: Mutex::new(remote()), marker: std::marker::PhantomData }))
}

/// Wait for some time. The timer starts right away, not when the future is first polled.
pub fn sleep(duration: Duration) -> impl Future<Output = ()> {
    let (completion, complete) = completion();
    set_timeout(move || complete(()), duration);
    completion
}

/// Wait for the next turn of the loop. Effects and renders that are already scheduled run before.
pub(crate) fn next_turn() -> impl Future<Output = ()> {
    let (completion, complete) = completion();
    set_immediate(move || complete(()));
    completion
}

/// Something that happens once, which any number of futures can wait for.
#[derive(Default)]
pub(crate) struct Gate {
    is_open: Cell<bool>,
    waiting: RefCell<Vec<Waker>>,
}

impl Gate {
    pub fn open(&self) {
        self.is_open.set(true);
        for waker in self.waiting.take() {
            waker.wake();
        }
    }

    pub fn is_open(&self) -> bool {
        self.is_open.get()
    }

    /// Wait until any of the gates is open.
    pub fn any<const N: usize>(gates: [Rc<Self>; N]) -> impl Future<Output = ()> {
        std::future::poll_fn(move |context| {
            if gates.iter().any(|gate| gate.is_open()) {
                return Poll::Ready(());
            }
            for gate in &gates {
                gate.waiting.borrow_mut().push(context.waker().clone());
            }
            Poll::Pending
        })
    }
}

/// Functions to call when something happens.
pub(crate) struct Listeners<T: ?Sized> {
    list: RefCell<Vec<(u64, Rc<dyn Fn(&T)>)>>,
    next_id: Cell<u64>,
}

impl<T: ?Sized> Default for Listeners<T> {
    fn default() -> Self {
        Self { list: RefCell::default(), next_id: Cell::default() }
    }
}

impl<T: ?Sized> Listeners<T> {
    pub fn add(&self, listener: impl Fn(&T) + 'static) -> u64 {
        let id = self.next_id.get();
        self.next_id.set(id + 1);
        self.list.borrow_mut().push((id, Rc::new(listener)));
        id
    }

    pub fn remove(&self, id: u64) {
        let removed = {
            let mut list = self.list.borrow_mut();
            list.iter().position(|(other, _)| *other == id).map(|index| list.remove(index))
        };
        drop(removed);
    }

    pub fn is_empty(&self) -> bool {
        self.list.borrow().is_empty()
    }

    /// Call everyone who was listening at the start.
    pub fn emit(&self, event: &T) {
        let listeners: Vec<Rc<dyn Fn(&T)>> =
            self.list.borrow().iter().map(|(_, listener)| Rc::clone(listener)).collect();
        for listener in listeners {
            listener(event);
        }
    }
}

/// Control over the loop's clock, for tests.
pub mod clock {
    use super::{Duration, TIMER_PRECISION, millis, run_once, run_ready, with};

    /// Number of timers that have neither run nor been cleared.
    pub fn timer_count() -> usize {
        with(|events| events.timers.borrow().len())
    }

    /// Stop time. It only moves on with [`advance`].
    pub fn freeze() {
        with(|events| events.clock.frozen.set(Some(events.now())));
    }

    /// Move time forward from inside of a callback, as if it took that long to run.
    pub fn advance_without_running(duration: Duration) {
        with(|events| events.clock.frozen.set(Some(events.now() + millis(duration))));
    }

    /// Move time forward, running every timer on the way at its exact due time.
    pub fn advance(duration: Duration) {
        run_ready();
        let end = with(|events| events.now()) + millis(duration);
        while let Some(due) =
            with(|events| events.next_deadline()).filter(|due| *due <= end + TIMER_PRECISION)
        {
            with(|events| events.clock.frozen.set(Some(due.max(events.now()))));
            run_once();
            run_ready();
        }
        with(|events| events.clock.frozen.set(Some(end)));
        run_ready();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn log() -> (Rc<RefCell<Vec<&'static str>>>, impl Fn(&'static str) -> Callback) {
        let log = Rc::new(RefCell::new(Vec::new()));
        let writer = Rc::clone(&log);
        (log, move |entry| {
            let log = Rc::clone(&writer);
            Box::new(move || log.borrow_mut().push(entry))
        })
    }

    #[test]
    fn microtasks_run_before_timers_and_immediates() {
        clock::freeze();
        let (log, write) = log();
        set_immediate(write("immediate"));
        set_timeout(write("timeout"), Duration::ZERO);
        queue_microtask(write("microtask"));
        run_ready();
        assert_eq!(*log.borrow(), ["microtask", "timeout", "immediate"]);
    }

    #[test]
    fn timers_run_in_order_when_time_advances() {
        clock::freeze();
        let (log, write) = log();
        set_timeout(write("late"), Duration::from_millis(20));
        set_timeout(write("early"), Duration::from_millis(10));
        let cancelled = set_timeout(write("cancelled"), Duration::from_millis(5));
        cancelled.clear();
        clock::advance(Duration::from_millis(9));
        assert!(log.borrow().is_empty());
        clock::advance(Duration::from_millis(11));
        assert_eq!(*log.borrow(), ["early", "late"]);
    }

    #[test]
    fn intervals_repeat_until_cleared_from_inside() {
        clock::freeze();
        let count = Rc::new(Cell::new(0));
        let timer = Rc::new(Cell::new(None::<Timer>));
        let (counter, own_timer) = (Rc::clone(&count), Rc::clone(&timer));
        let interval = move || {
            counter.set(counter.get() + 1);
            if counter.get() == 3 {
                own_timer.get().unwrap().clear();
            }
        };
        timer.set(Some(set_interval(interval, Duration::from_millis(10))));
        clock::advance(Duration::from_millis(100));
        assert_eq!(count.get(), 3);
    }

    #[test]
    fn futures_wait_for_threads_and_timers() {
        let result = Rc::new(Cell::new(0));
        let output = Rc::clone(&result);
        spawn(async move {
            let value = spawn_blocking(|| 20).await;
            sleep(Duration::from_millis(1)).await;
            output.set(value + 1);
        });
        let watched = Rc::clone(&result);
        assert!(run_until(move || watched.get() != 0));
        assert_eq!(result.get(), 21);
    }

    #[test]
    fn the_loop_ends_when_nothing_is_left() {
        assert!(!run_until(|| false));
    }
}
