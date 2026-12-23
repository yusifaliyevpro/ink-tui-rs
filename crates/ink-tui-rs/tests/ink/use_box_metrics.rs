use crate::support::*;

type NodeRef = Ref<Option<DomElement>>;

/// Tracks a box and shows what is known about it.
#[component]
fn Tracked(show: fn(BoxMetrics) -> String) -> Element {
    let node = use_ref(None);
    let metrics = use_box_metrics(node);
    jsx! { <Box ref={node}><Text>{show(metrics)}</Text></Box> }
}

#[test]
fn returns_correct_size_on_first_render() {
    let app = start(jsx! { <Tracked show={|metrics| format!("{}x{}", metrics.width, metrics.height)} /> });
    assert_eq!(app.last_frame(), "100x1");
}

#[test]
fn returns_correct_position() {
    #[component]
    fn Test() -> Element {
        let node = use_ref(None);
        let BoxMetrics { left, top, .. } = use_box_metrics(node);
        jsx! {
            <Box flexDirection="column">
                <Text>"first line"</Text>
                <Box ref={node} marginLeft={5}><Text>{left} "," {top}</Text></Box>
            </Box>
        }
    }
    assert_eq!(start(jsx! { <Test /> }).last_frame(), "first line\n     5,1");
}

#[test]
fn updates_when_terminal_is_resized() {
    let app = start(jsx! { <Tracked show={|metrics| format!("Width: {}", metrics.width)} /> });
    assert_eq!(app.last_frame(), "Width: 100");
    app.stdout.resize(60, 24);
    assert_eq!(app.last_frame(), "Width: 60");
}

/// Two boxes, of which either can be tracked. The second one can be mounted later.
#[component]
fn TwoBoxes(tracks_second: bool, #[prop(default = true)] has_second: bool) -> Element {
    let (first, second) = (use_ref(None), use_ref(None));
    let metrics = use_box_metrics(if tracks_second { second } else { first });
    jsx! {
        <Box flexDirection="column">
            <Box ref={first}><Text>"short"</Text></Box>
            if has_second {
                <Box ref={second}>
                    <Text>"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789"</Text>
                </Box>
            }
            <Text>"Tracked: " {metrics.height} "," {metrics.has_measured.to_string()}</Text>
        </Box>
    }
}

#[track_caller]
fn assert_last_line(app: &TestInstance, expected: &str) {
    assert_eq!(app.last_frame().lines().last(), Some(expected));
}

#[test]
fn uses_latest_tracked_ref_when_terminal_is_resized() {
    let app = start(jsx! { <TwoBoxes /> });
    assert_last_line(&app, "Tracked: 1,true");
    app.rerender(jsx! { <TwoBoxes tracksSecond /> });
    assert_last_line(&app, "Tracked: 1,true");
    app.stdout.resize(20, 24);
    assert_last_line(&app, "Tracked: 4,true");
}

#[test]
fn updates_when_sibling_content_changes() {
    #[component]
    fn Test(sibling: String) -> Element {
        let node = use_ref(None);
        let metrics = use_box_metrics(node);
        jsx! {
            <Box flexDirection="column">
                <Box ref={node} flexDirection="column"><Text>{sibling}</Text></Box>
                <Text>"Height: " {metrics.height}</Text>
            </Box>
        }
    }
    let app = start(jsx! { <Test sibling="short" /> });
    assert_last_line(&app, "Height: 1");
    app.rerender(jsx! { <Test sibling="line 1\nline 2\nline 3" /> });
    assert_last_line(&app, "Height: 3");
}

#[component(memo)]
fn MemoizedTracked(is_mounted: bool) -> Element {
    let node = use_ref(None);
    let top = use_box_metrics(node).top;
    if is_mounted {
        jsx! { <Box ref={node}><Text>"Top: " {top}</Text></Box> }
    } else {
        jsx! { <Text>"Top: " {top}</Text> }
    }
}

fn below(sibling: &str, is_mounted: bool) -> Element {
    jsx! {
        <Box flexDirection="column">
            <Text>{sibling}</Text>
            <MemoizedTracked isMounted={is_mounted} />
        </Box>
    }
}

#[test]
fn updates_when_sibling_content_changes_but_tracked_component_is_memoized() {
    let app = start(below("line 1", true));
    assert_last_line(&app, "Top: 1");
    app.rerender(below("line 1\nline 2\nline 3", true));
    assert_last_line(&app, "Top: 3");
}

#[test]
fn updates_when_tracked_ref_attaches_after_initial_render_and_component_is_memoized() {
    let app = start(below("line 1", false));
    assert_last_line(&app, "Top: 0");
    app.rerender(below("line 1", true));
    assert_last_line(&app, "Top: 1");
    app.rerender(below("line 1\nline 2\nline 3", true));
    assert_last_line(&app, "Top: 3");
}

#[test]
fn does_not_trigger_extra_re_renders_when_layout_is_unchanged() {
    #[component]
    fn Test(count: Slot<usize>) -> Element {
        let node = use_ref(None);
        use_box_metrics(node);
        count.set(count.try_get().unwrap_or(0) + 1);
        jsx! { <Box ref={node}><Text>"Hello"</Text></Box> }
    }
    let count = Slot::new();
    let _app = start(jsx! { <Test count={count} /> });
    wait(100);
    // Once without the size and once with it. React may need another render to find out that
    // nothing changed, and so does this one.
    assert!((2..=3).contains(&count.get()), "{}", count.get());
}

#[test]
fn removes_resize_listener_on_unmount() {
    let app = start_with(jsx! { <Tracked show={|_| "Hello".into()} /> }, RenderOptions::default());
    assert!(app.stdout.has_resize_listener());
    app.unmount();
    assert!(!app.stdout.has_resize_listener());
}

#[test]
fn does_not_crash_when_resize_fires_after_unmount() {
    let app = start_with(jsx! { <Tracked show={|_| "Hello".into()} /> }, RenderOptions::default());
    app.unmount();
    app.stdout.emit_resize();
    wait(50);
}

#[test]
fn returns_zeros_when_ref_is_not_attached() {
    #[component]
    fn Test() -> Element {
        let metrics = use_box_metrics(use_ref(None));
        jsx! { <Box><Text>{(metrics == BoxMetrics::default()).to_string()}</Text></Box> }
    }
    assert_eq!(start(jsx! { <Test /> }).last_frame(), "true");
}

#[test]
fn has_measured_becomes_true_when_tracked_element_is_mounted_on_initial_render() {
    let app = start(jsx! { <Tracked show={|metrics| metrics.has_measured.to_string()} /> });
    assert_eq!(app.last_frame(), "true");
}

#[test]
fn has_measured_resets_when_tracked_ref_switches_to_a_detached_element() {
    let app = start(jsx! { <TwoBoxes hasSecond={false} /> });
    assert_last_line(&app, "Tracked: 1,true");
    app.rerender(jsx! { <TwoBoxes tracksSecond hasSecond={false} /> });
    assert_last_line(&app, "Tracked: 0,false");
    app.rerender(jsx! { <TwoBoxes tracksSecond hasSecond /> });
    assert_last_line(&app, "Tracked: 1,true");
}

#[component]
fn Mountable(is_mounted: bool) -> Element {
    let node = use_ref(None);
    let BoxMetrics { width, height, left, top, has_measured, .. } = use_box_metrics(node);
    jsx! {
        <Box flexDirection="column">
            if is_mounted {
                <Box ref={node} width={10}><Text>"1234567890"</Text></Box>
            }
            <Text>{format!("Metrics: {width},{height},{left},{top},{has_measured}")}</Text>
        </Box>
    }
}

#[test]
fn has_measured_becomes_true_after_the_tracked_element_is_measured() {
    let app = start(jsx! { <Mountable isMounted={false} /> });
    assert_last_line(&app, "Metrics: 0,0,0,0,false");
    app.rerender(jsx! { <Mountable isMounted /> });
    assert_last_line(&app, "Metrics: 10,1,0,0,true");
}

#[test]
fn resets_metrics_when_tracked_element_unmounts() {
    let app = start(jsx! { <Mountable isMounted /> });
    assert_last_line(&app, "Metrics: 10,1,0,0,true");
    app.rerender(jsx! { <Mountable isMounted={false} /> });
    assert_last_line(&app, "Metrics: 0,0,0,0,false");
}

#[test]
fn returns_viewport_client_size_and_content_size_for_overflowing_content() {
    #[component]
    fn Test() -> Element {
        let (viewport, content) = (use_ref(None), use_ref(None));
        let BoxMetrics { client_width, client_height, .. } = use_box_metrics(viewport);
        let BoxMetrics { width, height, .. } = use_box_metrics(content);
        jsx! {
            <Box flexDirection="column">
                <Box ref={viewport} width={12} height={2} overflow="hidden" flexDirection="column">
                    <Box ref={content} width={20} height={5} flexShrink={0} flexGrow={0} />
                </Box>
                <Text>{format!("client:{client_width}x{client_height} content:{width}x{height}")}</Text>
            </Box>
        }
    }
    assert_last_line(&start(jsx! { <Test /> }), "client:12x2 content:20x5");
}

#[test]
fn content_size_updates_when_content_grows() {
    #[component]
    fn Test(count: usize) -> Element {
        let content = use_ref(None);
        let metrics = use_box_metrics(content);
        jsx! {
            <Box flexDirection="column">
                <Box height={2} overflowY="hidden" flexDirection="column">
                    <Box ref={content} flexDirection="column" flexShrink={0}>
                        for index in 0..count { <Text key={index}>"item " {index}</Text> }
                    </Box>
                </Box>
                <Text>"contentHeight:" {metrics.height}</Text>
            </Box>
        }
    }
    let app = start(jsx! { <Test count={2} /> });
    assert_last_line(&app, "contentHeight:2");
    app.rerender(jsx! { <Test count={3} /> });
    assert_last_line(&app, "contentHeight:3");
}

#[component]
fn Child(node: NodeRef, set_visible: Slot<SetState<bool>>) -> Element {
    let (is_visible, set) = use_state(|| false);
    set_visible.set(set);
    jsx! {
        if is_visible {
            <Box ref={node} width={10}><Text>"Tracked"</Text></Box>
        }
    }
}

#[component]
fn Parent(set_visible: Slot<SetState<bool>>) -> Element {
    let node = use_ref(None);
    let BoxMetrics { width, has_measured, .. } = use_box_metrics(node);
    jsx! {
        <Box flexDirection="column">
            <Child node={node} setVisible={set_visible} />
            <Text>{format!("{width}:{has_measured}")}</Text>
        </Box>
    }
}

fn tracks_a_box_mounted_by_child_state(concurrent: bool) {
    let set_visible = Slot::new();
    let options = RenderOptions { debug: true, concurrent, ..RenderOptions::default() };
    let app = start_with(jsx! { <Parent setVisible={set_visible} /> }, options);
    assert_eq!(app.last_frame(), "0:false");
    set_visible.get().set(true);
    assert_eq!(app.last_frame(), "Tracked\n10:true");
    set_visible.get().set(false);
    assert_eq!(app.last_frame(), "0:false");
}

cases! { tracks_a_box_mounted_by_child_state:
    fn tracks_a_box_mounted_by_child_state_concurrent_false(false);
    fn tracks_a_box_mounted_by_child_state_concurrent_true(true);
}
