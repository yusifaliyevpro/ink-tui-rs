use std::time::Duration;

use super::fiber::Tag;
use super::*;
use crate::components::{Box as View, ErrorBoundary, StrictMode, Suspense, Text};
use crate::dom::{NodeId, NodeKind};
use crate::error::Result;
use crate::event_loop::{clock, run_microtasks, run_ready};
use crate::style::Display;

/// A component made from a closure.
struct Closure<F>(F);

impl<F: Fn() -> R + 'static, R: IntoRender> Component for Closure<F> {
    fn render(&self) -> Result<Element> {
        (self.0)().into_render()
    }
}

fn component<R: IntoRender + 'static>(render: impl Fn() -> R + 'static) -> Element {
    Element::component(Closure(render))
}

/// The same, but skipped while `props` stay equal.
struct Memo<P, F>(P, F);

impl<P: PartialEq + 'static, F: Fn(&P) -> Element + 'static> Component for Memo<P, F> {
    fn render(&self) -> Result<Element> {
        Ok((self.1)(&self.0))
    }

    fn is_unchanged(&self, next: &Self) -> bool {
        self.0 == next.0
    }
}

fn text(content: impl IntoElement) -> Element {
    Text::new().child(content).into_element()
}

struct App {
    root: Rc<Root>,
    errors: Rc<RefCell<Vec<String>>>,
    commits: Rc<Cell<usize>>,
}

impl App {
    fn empty() -> Self {
        clock::freeze();
        let errors = Rc::new(RefCell::new(Vec::new()));
        let commits = Rc::new(Cell::new(0));
        let events = RootEvents {
            on_commit: {
                let commits = Rc::clone(&commits);
                std::boxed::Box::new(move || commits.set(commits.get() + 1))
            },
            on_uncaught: {
                let errors = Rc::clone(&errors);
                std::boxed::Box::new(move |error| errors.borrow_mut().push(error.to_string()))
            },
        };
        let root = runtime().create_root(Rc::new(RefCell::new(Dom::new())), false, events);
        Self { root, errors, commits }
    }

    fn new(element: impl IntoElement) -> Self {
        let app = Self::empty();
        app.render(element);
        app
    }

    fn render(&self, element: impl IntoElement) {
        runtime().update_root_sync(&self.root, element.into_element());
    }

    /// The DOM as text: `[...]` for boxes, and hidden parts in parentheses.
    fn show(&self) -> String {
        fn show(dom: &Dom, id: NodeId, out: &mut String) {
            let node = dom.node(id);
            let is_box = matches!(node.kind, NodeKind::Box { .. });
            let is_hidden = node.layout.is_some() && !dom.is_displayed(id);
            out.push_str(match (is_box, is_hidden) {
                (_, true) => "(",
                (true, false) => "[",
                _ => "",
            });
            match &node.kind {
                NodeKind::Raw(text) | NodeKind::Text { content: text, .. } => out.push_str(text),
                _ => {}
            }
            for (index, &child) in node.children.iter().enumerate() {
                let is_block = dom.node(child).layout.is_some();
                if index > 0 && is_block {
                    out.push(' ');
                }
                show(dom, child, out);
            }
            out.push_str(match (is_box, is_hidden) {
                (_, true) => ")",
                (true, false) => "]",
                _ => "",
            });
        }
        let dom = self.root.dom.borrow();
        let mut out = String::new();
        show(&dom, dom.root, &mut out);
        out
    }
}

impl Drop for App {
    /// Every test also checks that nothing is left behind.
    fn drop(&mut self) {
        if std::thread::panicking() {
            return;
        }
        runtime().remove_root(&self.root);
        assert_eq!(self.root.dom.borrow().len(), 1, "DOM nodes leaked");
        assert_eq!(runtime().fiber_count(), 0, "fibers leaked");
    }
}

type Log = Rc<RefCell<Vec<String>>>;

fn log() -> (Log, impl Fn(&str) + Clone + 'static) {
    let log = Log::default();
    let writer = Rc::clone(&log);
    (log, move |entry: &str| writer.borrow_mut().push(entry.to_owned()))
}

/// Passes a handle out of a component.
fn slot<T: Copy + 'static>() -> (Rc<Cell<Option<T>>>, impl Fn(T) + Clone + 'static) {
    let slot = Rc::new(Cell::new(None));
    let writer = Rc::clone(&slot);
    (slot, move |value| writer.set(Some(value)))
}

#[test]
fn renders_nested_components() {
    let app = App::new(
        View::new()
            .child(component(|| text("a")))
            .child(component(|| View::new().child(text("b")).child(text("c")))),
    );
    assert_eq!(app.show(), "[a [b c]]");
}

#[test]
fn renders_strings_numbers_options_and_lists() {
    let app = App::new(
        Text::new()
            .child("n=")
            .child(5)
            .child(None::<&str>)
            .child(true)
            .child(Some("!"))
            .child(vec!["x", "y"]),
    );
    assert_eq!(app.show(), "n=5!xy");
}

#[test]
fn state_updates_are_batched() {
    let (set, share) = slot::<SetState<i32>>();
    let renders = Rc::new(Cell::new(0));
    let count_renders = Rc::clone(&renders);
    let app = App::new(component(move || {
        count_renders.set(count_renders.get() + 1);
        let (count, set_count) = use_state(|| 0);
        share(set_count);
        text(count)
    }));
    let set = set.get().unwrap();
    assert_eq!(app.show(), "0");
    set.update(|n| n + 1);
    set.update(|n| n + 1);
    set.update(|n| n * 10);
    assert_eq!(set.get(), 20, "`get` includes pending updates");
    assert_eq!(app.show(), "0", "nothing renders until the event loop runs");
    run_ready();
    assert_eq!(app.show(), "20");
    assert_eq!(renders.get(), 2);
}

#[test]
fn setting_an_equal_state_does_not_render() {
    let (set, share) = slot::<SetState<String>>();
    let renders = Rc::new(Cell::new(0));
    let count_renders = Rc::clone(&renders);
    let _app = App::new(component(move || {
        count_renders.set(count_renders.get() + 1);
        let (name, set_name) = use_state(|| "a".to_owned());
        share(set_name);
        text(name)
    }));
    set.get().unwrap().set("a".to_owned());
    run_ready();
    assert_eq!(renders.get(), 1);
}

#[test]
fn discrete_updates_render_in_a_microtask() {
    let (set, share) = slot::<SetState<i32>>();
    let app = App::new(component(move || {
        let (count, set_count) = use_state(|| 0);
        share(set_count);
        text(count)
    }));
    runtime().with_discrete_priority(|| set.get().unwrap().set(1));
    run_microtasks();
    assert_eq!(app.show(), "1");
    set.get().unwrap().set(2);
    run_microtasks();
    assert_eq!(app.show(), "1", "other updates wait for a task");
    run_ready();
    assert_eq!(app.show(), "2");
}

#[test]
fn state_can_be_adjusted_while_rendering() {
    let app = App::new(component(|| {
        let (count, set_count) = use_state(|| 0);
        if count < 3 {
            set_count.set(count + 1);
        }
        text(count)
    }));
    assert_eq!(app.show(), "3");
    assert_eq!(app.commits.get(), 1);
}

#[test]
fn endless_updates_while_rendering_are_an_error() {
    let app = App::new(component(|| {
        let (count, set_count) = use_state(|| 0);
        set_count.set(count + 1);
        text(count)
    }));
    assert!(app.errors.borrow()[0].starts_with("Too many re-renders"));
    assert_eq!(app.show(), "");
}

#[test]
fn endless_updates_in_layout_effects_are_an_error() {
    let app = App::new(component(|| {
        let (count, set_count) = use_state(|| 0);
        use_layout_effect(move || set_count.set(count + 1), EveryRender);
        text(count)
    }));
    assert!(app.errors.borrow()[0].starts_with("Maximum update depth exceeded"));
}

#[test]
fn effects_run_children_first_and_clean_up_before_running_again() {
    let (log, write) = log();
    let (set, share) = slot::<SetState<i32>>();
    let child_write = write.clone();
    let app = App::new(component(move || {
        let (count, set_count) = use_state(|| 0);
        share(set_count);
        let write = write.clone();
        use_effect(
            move || {
                write(&format!("parent {count}"));
                move || write(&format!("parent cleanup {count}"))
            },
            [count],
        );
        let write = child_write.clone();
        component(move || {
            let write = write.clone();
            use_effect(
                move || {
                    write("child");
                    move || write("child cleanup")
                },
                (),
            );
            text("x")
        })
    }));
    assert_eq!(log.take(), ["child", "parent 0"]);
    set.get().unwrap().set(1);
    run_ready();
    assert_eq!(log.take(), ["parent cleanup 0", "parent 1"]);
    app.render(());
    assert_eq!(log.take(), ["parent cleanup 1", "child cleanup"]);
}

#[test]
fn effect_phases_run_in_order() {
    let (log, write) = log();
    let _app = App::new(component(move || {
        let (insertion, layout, passive) = (write.clone(), write.clone(), write.clone());
        use_effect(move || passive("passive"), ());
        use_layout_effect(move || layout("layout"), ());
        use_insertion_effect(move || insertion("insertion"), ());
        text("x")
    }));
    assert_eq!(*log.borrow(), ["insertion", "layout", "passive"]);
}

#[test]
fn layout_effect_updates_render_before_anything_else() {
    let app = App::empty();
    app.render(component(|| {
        let (is_ready, set_ready) = use_state(|| false);
        use_layout_effect(move || set_ready.set(true), ());
        text(if is_ready { "ready" } else { "waiting" })
    }));
    assert_eq!(app.show(), "ready");
    assert_eq!(app.commits.get(), 2);
}

#[test]
fn effects_without_changed_dependencies_do_not_run() {
    let (log, write) = log();
    let (set, share) = slot::<SetState<i32>>();
    let _app = App::new(component(move || {
        let (count, set_count) = use_state(|| 0);
        share(set_count);
        let (always, half) = (write.clone(), write.clone());
        use_effect(move || always("always"), EveryRender);
        use_effect(move || half("half"), (count / 2, "constant"));
        text(count)
    }));
    for n in 1..=2 {
        set.get().unwrap().set(n);
        run_ready();
    }
    assert_eq!(*log.borrow(), ["always", "half", "always", "always", "half"]);
}

fn keyed_list(items: &[&'static str], write: &(impl Fn(&str) + Clone + 'static)) -> Element {
    View::new()
        .child(
            items
                .iter()
                .map(|&item| {
                    let write = write.clone();
                    component(move || {
                        let write = write.clone();
                        let (id, _) = use_state(|| item);
                        use_effect(move || move || write(&format!("removed {id}")), ());
                        text(id)
                    })
                    .with_key(item)
                })
                .collect::<Vec<_>>(),
        )
        .into_element()
}

#[test]
fn keyed_children_move_with_their_state() {
    let (log, write) = log();
    let app = App::new(keyed_list(&["a", "b", "c", "d"], &write));
    for items in [
        &["d", "a", "b", "c"][..],
        &["c", "b", "a", "d"],
        &["x", "c", "y", "a"],
        &["a"],
        &["b", "a", "c"],
        &[],
        &["z", "y"],
    ] {
        app.render(keyed_list(items, &write));
        assert_eq!(app.show(), format!("[{}]", items.join(" ")));
    }
    assert_eq!(log.borrow().len(), "bd".len() + "xcy".len() + "bac".len());
}

#[test]
fn random_list_changes_match_a_fresh_render() {
    let (_, write) = log();
    let names = ["a", "b", "c", "d", "e", "f", "g", "h"];
    let app = App::new(keyed_list(&[], &write));
    let mut seed = 7_u32;
    let mut random = |max: usize| {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
        (seed >> 16) as usize % max
    };
    for _ in 0..300 {
        let mut items = names.to_vec();
        for i in (1..items.len()).rev() {
            items.swap(i, random(i + 1));
        }
        items.truncate(random(names.len() + 1));
        app.render(keyed_list(&items, &write));
        assert_eq!(app.show(), format!("[{}]", items.join(" ")));
    }
}

#[test]
fn conditional_children_keep_their_siblings() {
    let list = |shows_first: bool| {
        View::new().child(shows_first.then(|| text("first"))).child(component(|| {
            let id = use_id();
            text(id)
        }))
    };
    let app = App::new(list(false));
    let before = app.show();
    app.render(list(true));
    assert_eq!(app.show(), before.replace('[', "[first "));
    app.render(list(false));
    assert_eq!(app.show(), before);
}

#[test]
fn changing_the_type_replaces_the_component() {
    let (log, write) = log();
    let first = component(move || {
        let write = write.clone();
        use_effect(move || move || write("gone"), ());
        text("first")
    });
    let app = App::new(first);
    app.render(component(|| View::new().child(text("second"))));
    assert_eq!(app.show(), "[second]");
    assert_eq!(*log.borrow(), ["gone"]);
}

#[test]
fn memoized_components_skip_rendering_but_not_their_own_updates() {
    let renders = Rc::new(Cell::new(0));
    let (set, share) = slot::<SetState<i32>>();
    let item = |props: i32| {
        let (renders, share) = (Rc::clone(&renders), share.clone());
        Element::component(Memo(props, move |props: &i32| {
            renders.set(renders.get() + 1);
            let (own, set_own) = use_state(|| 0);
            share(set_own);
            text(format!("{props}/{own}"))
        }))
    };
    let app = App::new(item(1));
    app.render(item(1));
    assert_eq!(renders.get(), 1);
    app.render(item(2));
    assert_eq!((renders.get(), app.show()), (2, "2/0".to_owned()));
    set.get().unwrap().set(5);
    run_ready();
    assert_eq!((renders.get(), app.show()), (3, "2/5".to_owned()));
}

static THEME: Context<&str> = create_context(|| "default");

#[test]
fn context_reaches_through_memoized_components() {
    let reader = || component(|| text(use_context(&THEME)));
    let middle =
        move || Element::component(Memo((), move |_: &()| View::new().child(reader()).into_element()));
    let app = App::new(middle());
    assert_eq!(app.show(), "[default]");
    app.render(THEME.provider("dark", middle()));
    assert_eq!(app.show(), "[dark]");
    app.render(THEME.provider("light", middle()));
    assert_eq!(app.show(), "[light]");
    app.render(THEME.provider("outer", View::new().child(middle()).child(THEME.provider("inner", middle()))));
    assert_eq!(app.show(), "[[outer] [inner]]");
}

#[test]
fn refs_and_memos_keep_their_value() {
    let (set, share) = slot::<SetState<i32>>();
    let calculations = Rc::new(Cell::new(0));
    let count_calculations = Rc::clone(&calculations);
    let app = App::new(component(move || {
        let (count, set_count) = use_state(|| 1);
        share(set_count);
        let renders = use_ref(0);
        renders.update(|n| *n += 1);
        let count_calculations = Rc::clone(&count_calculations);
        let parity = use_memo(
            move || {
                count_calculations.set(count_calculations.get() + 1);
                count % 2
            },
            [count % 2],
        );
        text(format!("{count} {parity} {}", renders.current()))
    }));
    set.get().unwrap().set(3);
    run_ready();
    assert_eq!(app.show(), "3 1 2");
    assert_eq!(calculations.get(), 1);
}

#[test]
fn callbacks_stay_the_same_and_call_the_latest_closure() {
    let (set, share) = slot::<SetState<i32>>();
    let (callback, share_callback) = slot::<Callback<fn(i32) -> i32>>();
    let _app = App::new(component(move || {
        let (count, set_count) = use_state(|| 1);
        share(set_count);
        share_callback(use_callback(move |n: i32| n * count));
        text(count)
    }));
    let first = callback.get().unwrap();
    assert_eq!(first.call(10), 10);
    set.get().unwrap().set(2);
    run_ready();
    assert!(callback.get().unwrap() == first);
    assert_eq!(first.call(10), 20);
}

#[test]
fn reducers_handle_actions() {
    let (dispatch, share) = slot::<Dispatch<i32>>();
    let app = App::new(component(move || {
        let (total, add) = use_reducer(|total: i32, amount: i32| total + amount, || 100);
        share(add);
        text(total)
    }));
    dispatch.get().unwrap().dispatch(5);
    dispatch.get().unwrap().dispatch(-10);
    run_ready();
    assert_eq!(app.show(), "95");
}

#[test]
fn setters_of_unmounted_components_do_nothing() {
    let (set, share) = slot::<SetState<i32>>();
    let app = App::new(component(move || {
        let (count, set_count) = use_state(|| 7);
        share(set_count);
        text(count)
    }));
    app.render(text("other"));
    set.get().unwrap().set(8);
    run_ready();
    assert_eq!(app.show(), "other");
    assert_eq!(set.get().unwrap().get(), 7);
}

#[test]
fn errors_reach_the_closest_boundary() {
    let (log, write) = log();
    let fails = || component(|| -> Result<Element> { Err(Error::new("broken")) });
    let app = App::new(
        View::new().child(text("before")).child(
            ErrorBoundary::new()
                .fallback(|error| text(format!("caught {error}")))
                .on_error(move |error| write(&error.to_string()))
                .child(View::new().child(text("lost")).child(fails())),
        ),
    );
    assert_eq!(app.show(), "[before caught broken]");
    assert_eq!(*log.borrow(), ["broken"]);
}

#[test]
fn panics_are_errors_too() {
    let app = App::new(component(|| -> Element { panic!("oh {}", "no") }));
    assert_eq!(*app.errors.borrow(), ["oh no"]);
    assert_eq!(app.show(), "");
}

#[test]
fn a_boundary_does_not_catch_errors_of_its_own_fallback() {
    let fails = |message: &'static str| component(move || -> Result<Element> { Err(Error::new(message)) });
    let app = App::new(
        ErrorBoundary::new()
            .fallback(|error| text(format!("outer {error}")))
            .child(ErrorBoundary::new().fallback(move |_| fails("second")).child(fails("first"))),
    );
    assert_eq!(app.show(), "outer second");
}

#[test]
fn a_panic_in_an_effect_reaches_the_boundary() {
    let app =
        App::new(ErrorBoundary::new().fallback(|error| text(error.to_string())).child(component(|| {
            let fails = true;
            use_effect(move || assert!(!fails, "effect failed"), ());
            text("fine")
        })));
    run_ready();
    assert_eq!(app.show(), "effect failed");
}

#[test]
fn boxes_and_strings_are_checked_against_their_parent() {
    let app = App::new(Text::new().child(View::new()));
    assert_eq!(*app.errors.borrow(), ["<Box> can’t be nested inside <Text> component"]);
    drop(app);
    let app = App::new(View::new().child("loose"));
    assert_eq!(*app.errors.borrow(), ["Text string \"loose\" must be rendered inside <Text> component"]);
}

fn message(resource: &Resource<&'static str>) -> Element {
    let resource = resource.clone();
    component(move || -> Result<Element> { Ok(text(resource.read()?)) })
}

#[test]
fn suspense_shows_its_fallback_until_the_data_arrives() {
    let data = Resource::pending();
    let app = App::new(
        View::new()
            .child(text("a"))
            .child(Suspense::new().fallback(text("loading")).child(text("b")).child(message(&data)))
            .child(text("c")),
    );
    assert_eq!(app.show(), "[a loading c]");
    data.resolve("done");
    run_ready();
    assert_eq!(app.show(), "[a b done c]");
}

#[test]
fn visible_content_is_hidden_and_keeps_its_state() {
    let (set, share) = slot::<SetState<bool>>();
    let (log, write) = log();
    let data = Resource::pending();
    let for_component = data.clone();
    let app = App::new(Suspense::new().fallback(text("loading")).child(component(move || {
        let (loads, set_loads) = use_state(|| false);
        share(set_loads);
        let (write, data) = (write.clone(), for_component.clone());
        View::new()
            .child(component(move || {
                let id = use_ref("kept");
                let write = write.clone();
                use_layout_effect(
                    move || {
                        write("mount");
                        let write = write.clone();
                        move || write("unmount")
                    },
                    (),
                );
                text(id.current())
            }))
            .child(loads.then(|| message(&data)))
    })));
    assert_eq!(app.show(), "[kept]");
    set.get().unwrap().set(true);
    run_ready();
    assert_eq!(app.show(), "(kept) loading");
    data.resolve("done");
    run_ready();
    assert_eq!(app.show(), "[kept done]");
    assert_eq!(*log.borrow(), ["mount", "unmount", "mount"]);
}

#[test]
fn hiding_and_showing_preserves_display_none() {
    let (set, share) = slot::<SetState<bool>>();
    let data = Resource::pending();
    let for_component = data.clone();
    let app = App::new(Suspense::new().fallback(text("loading")).child(component(move || {
        let (loads, set_loads) = use_state(|| false);
        share(set_loads);
        Element::fragment(vec![
            View::new().display(Display::None).child(text("never")).into_element(),
            loads.then(|| message(&for_component)).into_element(),
        ])
    })));
    set.get().unwrap().set(true);
    run_ready();
    data.resolve("done");
    run_ready();
    assert_eq!(app.show(), "(never) done");
}

#[test]
fn suspending_without_a_boundary_shows_nothing_until_ready() {
    let data = Resource::pending();
    let app = App::new(message(&data));
    assert_eq!((app.show(), app.commits.get()), (String::new(), 0));
    data.resolve("done");
    run_ready();
    assert_eq!(app.show(), "done");
}

#[test]
fn a_transition_keeps_the_old_content_while_it_loads() {
    let (start, share) = slot::<(StartTransition, SetState<bool>)>();
    let data = Resource::pending();
    let for_component = data.clone();
    let app = App::new(Suspense::new().fallback(text("loading")).child(component(move || {
        let (is_pending, start) = use_transition();
        let (is_next, set_next) = use_state(|| false);
        share((start, set_next));
        View::new().child(text(if is_pending { "pending" } else { "idle" })).child(if is_next {
            message(&for_component)
        } else {
            text("old")
        })
    })));
    let (start, set_next) = start.get().unwrap();
    start.start(move || set_next.set(true));
    run_ready();
    assert_eq!(app.show(), "[pending old]");
    data.resolve("new");
    run_ready();
    assert_eq!(app.show(), "[idle new]");
}

#[test]
fn urgent_updates_interrupt_a_transition() {
    let (sets, share) = slot::<(SetState<i32>, SetState<i32>)>();
    let app = App::new(component(move || {
        let (urgent, set_urgent) = use_state(|| 0);
        let (slow, set_slow) = use_state(|| 0);
        share((set_urgent, set_slow));
        // Rendering takes time, so the transition is split into several slices.
        let items = (0..5).map(move |n| {
            component(move || {
                clock::advance_without_running(Duration::from_millis(3));
                text(slow * 10 + n)
            })
        });
        View::new().child(text(urgent)).child(View::new().child(items.collect::<Vec<_>>()))
    }));
    let (set_urgent, set_slow) = sets.get().unwrap();
    start_transition(|| set_slow.set(1));
    // The first slice doesn't finish the render.
    for _ in 0..2 {
        event_loop::run_once();
    }
    assert_eq!(app.show(), "[0 [0 1 2 3 4]]");
    runtime().with_discrete_priority(|| set_urgent.set(1));
    run_microtasks();
    assert_eq!(app.show(), "[1 [0 1 2 3 4]]", "the urgent update is not held up");
    run_ready();
    assert_eq!(app.show(), "[1 [10 11 12 13 14]]");
}

#[test]
fn updates_of_different_priority_apply_in_order() {
    let (set, share) = slot::<SetState<String>>();
    let app = App::new(component(move || {
        let (letters, set_letters) = use_state(String::new);
        share(set_letters);
        text(letters)
    }));
    let set = set.get().unwrap();
    let add = |letter: char| set.update(move |letters| format!("{letters}{letter}"));
    start_transition(|| add('a'));
    runtime().with_discrete_priority(|| add('b'));
    start_transition(|| add('c'));
    runtime().with_discrete_priority(|| add('d'));
    run_microtasks();
    assert_eq!(app.show(), "bd", "skipped updates come later");
    run_ready();
    assert_eq!(app.show(), "abcd", "but in the order they were made");
}

#[test]
fn deferred_values_lag_behind() {
    let (set, share) = slot::<SetState<i32>>();
    let (log, write) = log();
    let _app = App::new(component(move || {
        let (value, set_value) = use_state(|| 0);
        share(set_value);
        let deferred = use_deferred_value(value);
        write(&format!("{value}/{deferred}"));
        text(value)
    }));
    set.get().unwrap().set(1);
    run_ready();
    assert_eq!(*log.borrow(), ["0/0", "1/0", "1/1"]);
}

#[test]
fn strict_mode_repeats_renders_and_effects() {
    let (log, write) = log();
    let app = App::new(StrictMode::new().child(component(move || {
        write("render");
        let effect = write.clone();
        use_effect(
            move || {
                effect("mount");
                move || effect("unmount")
            },
            (),
        );
        text("x")
    })));
    assert_eq!(*log.borrow(), ["render", "render", "mount", "unmount", "mount"]);
    assert_eq!(app.show(), "x");
}

#[test]
fn changing_the_number_of_hooks_is_an_error() {
    let (set, share) = slot::<SetState<bool>>();
    let app = App::new(component(move || {
        let (is_short, set_short) = use_state(|| false);
        share(set_short);
        if !is_short {
            use_ref(0);
        }
        text("x")
    }));
    set.get().unwrap().set(true);
    run_ready();
    assert!(app.errors.borrow()[0].starts_with("Rendered fewer hooks than expected"));
}

#[test]
fn tags_tell_components_apart() {
    let a = component(|| text("a"));
    let b = component(|| text("b"));
    assert!(Tag::of(&a) != Tag::of(&b));
}

/// Plain text is kept in its node, and everything else in nodes of its own.
#[test]
fn text_can_change_into_any_other_content() {
    let id = || component(use_id);
    let contents: Vec<std::boxed::Box<dyn Fn() -> Element>> = vec![
        std::boxed::Box::new(|| text("a")),
        std::boxed::Box::new(|| text("a text that is too long to be kept in place")),
        std::boxed::Box::new(|| text("")),
        std::boxed::Box::new(|| text(None::<&str>)),
        std::boxed::Box::new(|| text(vec!["x", "y"])),
        std::boxed::Box::new(|| text(Element::fragment("fragment"))),
        std::boxed::Box::new(|| {
            Text::new().child("n=").child(5).child(None::<&str>).child('!').into_element()
        }),
        std::boxed::Box::new(|| Text::new().child("n=").child(text("nested")).child(5).into_element()),
        std::boxed::Box::new(|| text(component(|| "component"))),
        std::boxed::Box::new(|| text(text("only nested"))),
        std::boxed::Box::new(|| Text::new().child(vec!["x"]).child(component(|| text(1))).into_element()),
    ];
    let fresh: Vec<String> =
        contents.iter().map(|content| App::new(View::new().child(content())).show()).collect();
    for (old, old_shown) in contents.iter().zip(&fresh) {
        for (new, new_shown) in contents.iter().zip(&fresh) {
            let app = App::new(View::new().child(old()));
            app.render(View::new().child(new()));
            assert_eq!(app.show(), *new_shown);
            app.render(View::new().child(old()));
            assert_eq!(app.show(), *old_shown);
        }
    }

    // Text around a component doesn't change its position, and so it keeps its state.
    let around = |before: Option<&str>| text(vec![before.into_element(), id(), "after".into_element()]);
    let app = App::new(around(None));
    let shown = app.show();
    app.render(around(Some("before")));
    assert_eq!(app.show(), format!("before{shown}"));
}

#[test]
fn plain_text_needs_no_fibers() {
    let app = App::new(View::new().child(Text::new().child("n=").child(5)));
    assert_eq!(app.show(), "[n=5]");
    let (fibers, nodes) = (runtime().fiber_count(), app.root.dom.borrow().len());
    app.render(View::new());
    assert_eq!(app.root.dom.borrow().len(), nodes - 1);
    assert!(runtime().fiber_count() <= fibers);
    assert_eq!(nodes, 3, "the root, the box and the text");
}
