//! Compares the text engine with results recorded from the npm packages Ink uses.
//! `oracle/gen-text.mjs` writes the cases. Set `INK_TUI_TEXT_CASES` to check another file.

use std::collections::BTreeMap;
use std::rc::Rc;

use ink_tui::style::TextWrap;
use ink_tui::text::color::{Color, ColorLevel, Layer, Modifier, colorize, set_color_level};
use ink_tui::text::sanitize::sanitize_ansi;
use ink_tui::text::slice::slice_ansi;
use ink_tui::text::strip::strip_ansi;
use ink_tui::text::styled::StyleTable;
use ink_tui::text::tokenizer::tokenize_ansi;
use ink_tui::text::truncate::{TruncatePosition, truncate};
use ink_tui::text::width::string_width;
use ink_tui::text::wrap::{WrapMode, wrap_ansi};
use ink_tui::text::wrap_text::wrap_text;
use serde_json::{Value, json};

fn run(function: &str, input: &str, args: &[Value]) -> Value {
    let number = |i: usize| args[i].as_f64().unwrap();
    let string = |i: usize| args[i].as_str().unwrap();
    match function {
        "width" => json!(string_width(input)),
        "strip" => json!(strip_ansi(input)),
        "wrap" => json!(wrap_ansi(input, number(0), WrapMode::Word)),
        "hard" => json!(wrap_ansi(input, number(0), WrapMode::Character)),
        "tabs" => json!(wrap_ansi(input, f64::INFINITY, WrapMode::None)),
        "slice" => json!(slice_ansi(input, number(0) as usize, number(1) as usize)),
        "truncate" => {
            let position = match string(1) {
                "start" => TruncatePosition::Start,
                "middle" => TruncatePosition::Middle,
                _ => TruncatePosition::End,
            };
            json!(truncate(input, number(0), position))
        }
        "styled" => {
            let (mut table, mut cells, mut out) = (StyleTable::default(), Vec::new(), String::new());
            table.parse(input, &mut cells);
            table.write(cells, &mut out);
            json!(out)
        }
        "sanitize" => json!(sanitize_ansi(input)),
        "tokenize" => {
            json!(tokenize_ansi(input).iter().map(|t| json!([t.kind(), t.value()])).collect::<Vec<_>>())
        }
        "wrapText" => {
            let wrap = match string(1) {
                "wrap" => TextWrap::Wrap,
                "hard" => TextWrap::Hard,
                "truncate" => TextWrap::Truncate,
                "truncate-end" => TextWrap::TruncateEnd,
                "truncate-middle" => TextWrap::TruncateMiddle,
                _ => TextWrap::TruncateStart,
            };
            json!(&*wrap_text(&Rc::from(input), number(0), wrap))
        }
        "colorize" => {
            let layer = if string(1) == "background" { Layer::Background } else { Layer::Foreground };
            set_color_level(match args[2].as_u64() {
                Some(0) => ColorLevel::None,
                Some(1) => ColorLevel::Basic,
                Some(2) => ColorLevel::Ansi256,
                _ => ColorLevel::TrueColor,
            });
            json!(colorize(input, Color::parse(string(0)), layer))
        }
        "modifier" => {
            set_color_level(ColorLevel::TrueColor);
            let modifier = match string(0) {
                "bold" => Modifier::Bold,
                "dim" => Modifier::Dim,
                "italic" => Modifier::Italic,
                "underline" => Modifier::Underline,
                "strikethrough" => Modifier::Strikethrough,
                _ => Modifier::Inverse,
            };
            json!(modifier.apply(input))
        }
        _ => panic!("unknown function {function}"),
    }
}

#[test]
fn matches_the_npm_packages() {
    let path = std::env::var("INK_TUI_TEXT_CASES")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/text.jsonl").to_owned());
    let cases = std::fs::read_to_string(path).unwrap();
    let mut failures: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut total = 0;
    for line in cases.lines() {
        let (function, input, args, expected): (String, String, Vec<Value>, Value) =
            serde_json::from_str(line).unwrap();
        total += 1;
        let actual = std::panic::catch_unwind(|| run(&function, &input, &args))
            .unwrap_or_else(|_| Value::String("PANIC".to_owned()));
        // JSON has one number type for JavaScript, two for Rust.
        let is_equal = actual == expected || (expected.is_number() && actual.as_f64() == expected.as_f64());
        if !is_equal {
            failures.entry(function).or_default().push(format!(
                "input    {}\n  args     {args:?}\n  expected {expected}\n  actual   {actual}",
                json!(input)
            ));
        }
    }
    let mut report = String::new();
    for (function, failures) in &failures {
        report += &format!("\n{function}: {} differ\n", failures.len());
        let mut shortest: Vec<&String> = failures.iter().collect();
        shortest.sort_by_key(|failure| failure.len());
        for failure in shortest.into_iter().take(3) {
            report += &format!("  {failure}\n");
        }
    }
    assert!(failures.is_empty(), "{total} cases:{report}");
}
