use crate::screen::Screen;
use crate::support::*;

/// A tall static item is printed together with a live line, which then changes on its own.
#[component]
fn StaticCommit(item_lines: usize) -> Element {
    let app = use_app();
    let (phase, set_phase) = use_state(|| 0);
    use_effect(
        move || {
            spawn(async move {
                for phase in 1..=2 {
                    app.wait_until_render_flush().await;
                    set_phase.set(phase);
                    sleep(Duration::ZERO).await;
                }
                app.wait_until_render_flush().await;
                app.exit();
            });
        },
        (),
    );
    let lines: Vec<String> = (1..=item_lines).map(|line| format!("line {line}")).collect();
    let items = if phase == 0 { vec![] } else { vec![lines.join("\n")] };
    jsx! {
        <>
            <Static items={items}>{|item: String, _| jsx! { <Text key={item}>{item}</Text> }}</Static>
            <Text>{if phase == 2 { "INPUT BOX" } else { "input box" }}</Text>
        </>
    }
}

#[test]
fn test_973_static_item_taller_than_viewport_keeps_its_last_line() {
    let stdout = TestStdout::new(100);
    stdout.set_size(Some(100), Some(6));
    let app = start_to(stdout, jsx! { <StaticCommit itemLines={6} /> }, RenderOptions::default());
    app.wait_until_exit().unwrap();
    let output = app.stdout.output();
    let mut screen = Screen::new(6);
    screen.write(&output);
    let lines = screen.lines();
    assert!(lines.contains(&"line 6".to_owned()), "{lines:?}");
    assert!(lines.contains(&"INPUT BOX".to_owned()), "{lines:?}");
    assert!(!output.contains("\x1b[1;1H\x1b[J"));
}
