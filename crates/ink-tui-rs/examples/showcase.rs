//! The demo in the readme: a small project generator. `--record` prints its frames as JSON lines instead,
//! which `assets/generate.mjs` turns into an animation.

use std::time::Duration;

use ink_tui::prelude::*;
use ink_tui::testing;

const TEMPLATES: [(&str, &str); 4] = [
    ("Dashboard", "charts, tables and live data"),
    ("Chat", "messages, history and a text field"),
    ("Installer", "steps, progress and questions"),
    ("Blank", "only the basics"),
];
const TASKS: [(&str, usize); 3] = [("Downloading template", 14), ("Installing crates", 26), ("Building", 20)];
const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
const BAR: usize = 24;

#[component]
fn Question(on_select: Callback<fn(usize)>) -> Element {
    let (selected, set_selected) = use_state(|| 0);
    use_input(move |_, key| {
        if key.down_arrow {
            set_selected.update(|index| (index + 1) % TEMPLATES.len());
        }
        if key.up_arrow {
            set_selected.update(|index| (index + TEMPLATES.len() - 1) % TEMPLATES.len());
        }
        if key.return_ {
            on_select.call(selected);
        }
    });
    jsx! {
        <Box flexDirection="column">
            <Text bold>"What would you like to build?"</Text>
            for (index, (name, description)) in TEMPLATES.into_iter().enumerate() {
                <Box key={index}>
                    <Box width={14}>
                        <Text color={if index == selected { "cyan" } else { "white" }}>
                            {if index == selected { "❯ " } else { "  " }}{name}
                        </Text>
                    </Box>
                    <Text dimColor>{description}</Text>
                </Box>
            }
        </Box>
    }
}

#[component]
fn Task(name: &'static str, done: usize, total: usize) -> Element {
    let filled = done.min(total) * BAR / total;
    let is_done = done >= total;
    jsx! {
        <Box gap={1}>
            if is_done { <Text color="green">"✔"</Text> } else { <Text color="cyan">{SPINNER[done % 10]}</Text> }
            <Box width={22}><Text>{name}</Text></Box>
            <Text color={if is_done { "green" } else { "cyan" }}>
                {"━".repeat(filled)}<Text color="gray">{"━".repeat(BAR - filled)}</Text>
            </Text>
            <Text dimColor>{format!("{:>3}%", done.min(total) * 100 / total)}</Text>
        </Box>
    }
}

#[component]
fn Showcase() -> Element {
    let app = use_app();
    let (template, set_template) = use_state(|| None::<usize>);
    let options = AnimationOptions { interval: Duration::from_millis(80), is_active: template.is_some() };
    let step = use_animation_with(options).frame;
    let finish: usize = TASKS.iter().map(|(_, total)| total + 1).sum();
    let is_done = step >= finish;

    use_effect(
        move || {
            if is_done {
                app.exit();
            }
        },
        [is_done],
    );

    let Some(template) = template else {
        return jsx! { <Question onSelect={move |index| set_template.set(Some(index))} /> };
    };
    let mut before = 0;
    let started = TASKS.into_iter().filter_map(|(name, total)| {
        let start = before;
        before += total + 1;
        (step >= start).then(|| (name, total, step - start))
    });
    let tasks: Vec<_> = started.collect();
    jsx! {
        <Box flexDirection="column">
            <Text><Text color="green">"✔ "</Text>"Template: "<Text bold>{TEMPLATES[template].0}</Text></Text>
            for (name, total, done) in tasks { <Task key={name} name={name} done={done} total={total} /> }
            if is_done {
                <Box borderStyle="round" borderColor="green" paddingX={2} marginTop={1} alignSelf="flex-start">
                    <Text>"Ready! Start it with "<Text color="cyan" bold>"cargo run"</Text></Text>
                </Box>
            }
        </Box>
    }
}

/// Play the demo without a terminal, and print what it shows after each step.
fn record() {
    testing::set_color_level(ink_tui::ColorLevel::Basic);
    let app = testing::render(jsx! { <Showcase /> });
    let show = |time: u64| {
        testing::advance(Duration::from_millis(time));
        println!("{}", serde_json::json!({ "duration": time, "frame": app.last_frame() }));
    };
    show(900);
    for _ in 0..2 {
        app.stdin.write("\x1b[B");
        show(450);
    }
    app.stdin.write("\r");
    let steps: usize = TASKS.iter().map(|(_, total)| total + 1).sum();
    (0..steps).for_each(|_| show(80));
    show(2500);
}

fn main() -> Result {
    if std::env::args().any(|argument| argument == "--record") {
        record();
        return Ok(());
    }
    render(jsx! { <Showcase /> }).wait_until_exit()
}
