//! A running app reuses what didn't change since the last frame. That must never show.

use fastrand::Rng;
use ink_tui::__private::internals::check_frames;
use ink_tui::prelude::*;
use ink_tui::{ColorLevel, testing};

const TEXTS: [&str; 12] = [
    "",
    "plain",
    "a longer text that has to be wrapped somewhere",
    "two\nlines",
    "日本語のテキスト",
    "👨‍👩‍👧‍👦 family 🇦🇿 flag",
    "e\u{301}\u{302}\u{303}\u{304}\u{305} marks",
    "\x1b[31mred \x1b[1mbold\x1b[0m none",
    "\x1b]8;;https://example.com\x07link\x1b]8;;\x07",
    "tab\tstop",
    "trailing spaces   ",
    "  \x1b[42m  \x1b[49m  ",
];
const COLORS: [Option<&str>; 6] =
    [None, Some("red"), Some("#ff8800"), Some("blueBright"), Some("ansi256(99)"), None];
const WRAPS: [&str; 5] = ["wrap", "hard", "truncate", "truncate-start", "truncate-middle"];

#[derive(Clone, PartialEq)]
enum Scene {
    Text {
        key: u32,
        text: usize,
        color: usize,
        background: usize,
        bold: bool,
        wrap: usize,
        nested: Option<usize>,
    },
    /// Text in capitals, through a function.
    Loud { key: u32, text: usize },
    View {
        key: u32,
        is_column: bool,
        border: bool,
        border_color: usize,
        background: usize,
        is_clipped: bool,
        offset: (i32, i32),
        width: Option<u32>,
        height: Option<u32>,
        padding: u32,
        children: Vec<Scene>,
    },
}

fn scene(rng: &mut Rng, depth: u32) -> Scene {
    let key = rng.u32(..);
    let color = |rng: &mut Rng| rng.usize(..COLORS.len());
    if depth == 0 || rng.u32(..3) == 0 {
        if rng.u32(..8) == 0 {
            return Scene::Loud { key, text: rng.usize(..TEXTS.len()) };
        }
        return Scene::Text {
            key,
            text: rng.usize(..TEXTS.len()),
            color: color(rng),
            background: color(rng),
            bold: rng.bool(),
            wrap: rng.usize(..WRAPS.len()),
            nested: rng.bool().then(|| rng.usize(..TEXTS.len())),
        };
    }
    Scene::View {
        key,
        is_column: rng.bool(),
        border: rng.bool(),
        border_color: color(rng),
        background: color(rng),
        is_clipped: rng.bool(),
        offset: (rng.i32(-2..4), rng.i32(-2..4)),
        width: rng.bool().then(|| rng.u32(1..30)),
        height: rng.bool().then(|| rng.u32(1..8)),
        padding: rng.u32(..3),
        children: (0..rng.u32(1..4)).map(|_| scene(rng, depth - 1)).collect(),
    }
}

/// Change one thing somewhere.
fn change(rng: &mut Rng, target: &mut Scene, depth: u32) {
    match target {
        Scene::Loud { text, .. } => *text = rng.usize(..TEXTS.len()),
        Scene::Text { text, color, background, bold, wrap, nested, .. } => match rng.u32(..6) {
            0 => *text = rng.usize(..TEXTS.len()),
            1 => *color = rng.usize(..COLORS.len()),
            2 => *background = rng.usize(..COLORS.len()),
            3 => *bold = !*bold,
            4 => *wrap = rng.usize(..WRAPS.len()),
            _ => *nested = rng.bool().then(|| rng.usize(..TEXTS.len())),
        },
        Scene::View {
            border, border_color, background, is_clipped, offset, width, height, children, ..
        } => match rng.u32(..14) {
            0 => *border = !*border,
            1 => *border_color = rng.usize(..COLORS.len()),
            2 => *background = rng.usize(..COLORS.len()),
            3 => *is_clipped = !*is_clipped,
            4 => *offset = (rng.i32(-2..4), rng.i32(-2..4)),
            5 => *width = rng.bool().then(|| rng.u32(1..30)),
            6 => *height = rng.bool().then(|| rng.u32(1..8)),
            7 => rng.shuffle(children),
            8 if depth > 0 => children.push(scene(rng, depth - 1)),
            9 if children.len() > 1 => {
                children.remove(rng.usize(..children.len()));
            }
            _ => {
                let index = rng.usize(..children.len());
                change(rng, &mut children[index], depth.saturating_sub(1));
            }
        },
    }
}

fn view(scene: &Scene) -> Element {
    match scene {
        Scene::Loud { key, text } => jsx! {
            <Transform key={key} transform={|line, index| format!("{index}{}", line.to_uppercase())}>
                <Text>{TEXTS[*text]}</Text>
            </Transform>
        },
        Scene::Text { key, text, color, background, bold, wrap, nested } => jsx! {
            <Text
                key={key}
                color={COLORS[*color]}
                backgroundColor={COLORS[*background]}
                bold={*bold}
                wrap={WRAPS[*wrap]}
            >
                {TEXTS[*text]}
                if let Some(nested) = nested { <Text italic color="green">{TEXTS[*nested]}</Text> }
            </Text>
        },
        Scene::View {
            key,
            is_column,
            border,
            border_color,
            background,
            is_clipped,
            offset,
            width,
            height,
            padding,
            children,
        } => jsx! {
            <Box
                key={key}
                flexDirection={if *is_column { "column" } else { "row" }}
                borderStyle={border.then_some(ink_tui::style::BorderStyle::Round)}
                borderColor={COLORS[*border_color]}
                backgroundColor={COLORS[*background]}
                overflow={if *is_clipped { "hidden" } else { "visible" }}
                contentOffsetX={offset.0}
                contentOffsetY={offset.1}
                width={*width}
                height={*height}
                padding={*padding}
            >
                for child in children { {view(child)} }
            </Box>
        },
    }
}

/// Compared with a drawing of the same layout from scratch. The layout itself isn't always the one of a
/// new app: Yoga remembers sizes from before, and its results can then be off by a cell.
#[test]
fn every_frame_is_drawn_as_if_it_was_the_first() {
    check_frames();
    let number =
        |name, default| std::env::var(name).ok().and_then(|value| value.parse().ok()).unwrap_or(default);
    let first = number("INK_TUI_SEED", 1);
    for seed in first..first + number("INK_TUI_COUNT", 100) {
        let mut rng = Rng::with_seed(seed);
        testing::set_color_level(ColorLevel::TrueColor);
        let mut scene = scene(&mut rng, 3);
        let (stdout, stdin) = (testing::TestStdout::new(40), testing::TestStdin::new());
        let app = testing::render_to(stdout, stdin, view(&scene), RenderOptions::default());
        for _ in 0..60 {
            if rng.u32(..12) == 0 {
                let levels =
                    [ColorLevel::None, ColorLevel::Basic, ColorLevel::Ansi256, ColorLevel::TrueColor];
                testing::set_color_level(levels[rng.usize(..levels.len())]);
            }
            change(&mut rng, &mut scene, 3);
            app.rerender(view(&scene));
        }
        app.unmount();
        // Panics while drawing end the app, so they show up here.
        app.wait_until_exit().unwrap_or_else(|error| panic!("seed {seed}: {error}"));
    }
}

/// Yoga makes the inner box 17 million cells wide, and Ink runs out of memory.
#[test]
fn survives_boxes_that_yoga_makes_huge() {
    let element = jsx! {
        <Box>
            <Box width={23}><Text>"plain"</Text></Box>
            <Text>"👨‍👩‍👧‍👦 family 🇦🇿 flag"</Text>
            <Box borderStyle="round" width={3}>
                <Box borderStyle="round"><Text>"plain"</Text></Box>
                <Text wrap="truncate-start">"plain"</Text>
                <Text>"plain"</Text>
            </Box>
        </Box>
    };
    let length = render_to_string(element, 40).unwrap().len();
    assert!((30_000..200_000).contains(&length), "{length}");
}
