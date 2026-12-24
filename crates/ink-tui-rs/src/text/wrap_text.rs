//! Port of Ink's `wrap-text` and `measure-text`, with the same caching.

use std::cell::RefCell;
use std::rc::Rc;

use super::cache::LruCache;
use super::is_printable_ascii;
use super::styled::{Cell, StyleTable};
use super::truncate::{TruncatePosition, truncate};
use super::width::widest_line;
use super::wrap::{WrapMode, wrap_ansi};
use crate::style::TextWrap;

const CACHE_SIZE: usize = 4096;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct TextSize {
    pub width: usize,
    pub height: usize,
}

type WrapKey = (u64, TextWrap, Rc<str>);

thread_local! {
    static WRAPPED: RefCell<LruCache<WrapKey, Rc<str>>> = RefCell::new(LruCache::new(CACHE_SIZE));
    static MEASURED: RefCell<LruCache<Rc<str>, TextSize>> = RefCell::new(LruCache::new(CACHE_SIZE));
}

/// Fit `text` into `max_width` columns.
pub fn wrap_text(text: &Rc<str>, max_width: f64, wrap: TextWrap) -> Rc<str> {
    // Text with no room keeps its natural width instead of breaking after every character.
    if max_width <= 0.0 && matches!(wrap, TextWrap::Wrap | TextWrap::Hard) {
        return Rc::clone(text);
    }
    // Layout rounds a fraction of a column up to the one column it renders into.
    let max_width = if max_width > 0.0 && max_width < 1.0 { 1.0 } else { max_width };

    let key = (max_width.to_bits(), wrap, Rc::clone(text));
    if let Some(wrapped) = WRAPPED.with_borrow_mut(|cache| cache.get(&key)) {
        return wrapped;
    }
    let wrapped: Rc<str> = Rc::from(match wrap {
        TextWrap::Wrap => wrap_ansi(text, max_width, WrapMode::Word),
        TextWrap::Hard => wrap_ansi(text, max_width, WrapMode::Character),
        TextWrap::Truncate | TextWrap::TruncateEnd => truncate_lines(text, max_width, TruncatePosition::End),
        TextWrap::TruncateMiddle => truncate_lines(text, max_width, TruncatePosition::Middle),
        TextWrap::TruncateStart => truncate_lines(text, max_width, TruncatePosition::Start),
    });
    WRAPPED.with_borrow_mut(|cache| cache.insert(key, Rc::clone(&wrapped)));
    wrapped
}

/// Truncate each line on its own, reopening styles and links that span several lines.
fn truncate_lines(text: &str, max_width: f64, position: TruncatePosition) -> String {
    if !text.contains('\n') {
        return truncate(text, max_width, position);
    }
    let mut table = StyleTable::default();
    let mut cells: Vec<Cell> = Vec::new();
    table.parse(text, &mut cells);
    let lines: Vec<String> = cells
        .split(|cell| cell.is_newline())
        .map(|line| {
            let mut styled = String::new();
            table.write(line.iter().copied(), &mut styled);
            truncate(&styled, max_width, position)
        })
        .collect();
    lines.join("\n")
}

/// Width of the widest line and number of lines.
pub fn measure_text(text: &Rc<str>) -> TextSize {
    if text.is_empty() {
        return TextSize::default();
    }
    // Faster than looking it up.
    if is_printable_ascii(text) {
        return TextSize { width: text.len(), height: 1 };
    }
    if let Some(size) = MEASURED.with_borrow_mut(|cache| cache.get(text)) {
        return size;
    }
    let size = TextSize { width: widest_line(text), height: text.split('\n').count() };
    MEASURED.with_borrow_mut(|cache| cache.insert(Rc::clone(text), size));
    size
}
