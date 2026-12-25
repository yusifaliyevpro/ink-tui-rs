//! The tree of boxes and text that components render into, with a layout node for each.

mod host;
mod measure;
pub(crate) mod render;
mod styles;
mod text;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use yoga_layout as yoga;

pub(crate) use host::{Host, after_commit};
pub use measure::{BoxMetrics, DomElement, ElementMetrics, measure_element};

use self::render::Drawn;
use crate::components::{BoxProps, TextProps, TransformFn};
use crate::error::Error;
use crate::runtime::Str;
use crate::text::color::{Color, ColorLevel};
use crate::text::wrap_text::measure_text;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct NodeId {
    index: u32,
    /// Tells a node apart from an earlier one that used the same slot.
    generation: u32,
}

pub(crate) enum NodeKind {
    Root,
    Box {
        props: Rc<BoxProps>,
    },
    /// Text with its own place in the layout, or nested inside other text.
    Text {
        props: TextKind,
        is_nested: bool,
        /// Plain text, if there are no children.
        content: Str,
    },
    /// A piece of plain text next to other children.
    Raw(Str),
}

#[derive(Clone, PartialEq)]
pub(crate) enum TextKind {
    Styled { props: TextProps, background: Color },
    Transform(Option<TransformFn>),
}

pub(crate) struct Node {
    pub kind: NodeKind,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
    pub layout: Option<yoga::NodeId>,
    /// Hidden by a suspended boundary, on top of its own `display`.
    pub is_hidden: bool,
    /// Text content with nested styles applied, kept until something inside or the color level changes.
    squashed: RefCell<Option<(ColorLevel, Rc<str>)>>,
    /// Text the way it was drawn last, for as long as it stays the same.
    drawn: RefCell<Option<std::boxed::Box<Drawn>>>,
    /// The smallest width that the layout asked about since the text was marked.
    narrowest: Cell<f32>,
    generation: u32,
}

impl Node {
    fn new(kind: NodeKind, generation: u32) -> Self {
        Self {
            kind,
            parent: None,
            children: Vec::new(),
            layout: None,
            is_hidden: false,
            squashed: RefCell::new(None),
            drawn: RefCell::new(None),
            narrowest: Cell::new(f32::INFINITY),
            generation,
        }
    }

    pub fn is_static(&self) -> bool {
        matches!(&self.kind, NodeKind::Box { props } if props.is_static)
    }

    fn is_text(&self) -> bool {
        matches!(self.kind, NodeKind::Text { .. })
    }
}

type Callback = Rc<dyn Fn()>;

pub(crate) struct Dom {
    nodes: Vec<Node>,
    free: Vec<u32>,
    tree: yoga::Tree,
    /// The text node that each node of the layout belongs to.
    text_nodes: Vec<u32>,
    pub root: NodeId,
    /// The committed `Static` element, if there is one.
    pub static_node: Option<NodeId>,
    pub previous_static_node: Option<NodeId>,
    pub is_static_dirty: bool,
    /// How many static nodes there are. Most apps have none, and then nobody has to look for one.
    static_count: usize,
    /// Texts that changed, but not their size.
    same_size: Vec<NodeId>,
    /// The last layout was only calculated to confirm the one before.
    is_layout_settled: bool,
    layout_listeners: Vec<(u64, Callback)>,
    next_listener: u64,
}

impl Dom {
    pub fn new() -> Self {
        let mut tree = yoga::Tree::new();
        let layout = tree.new_node();
        let root = NodeId { index: 0, generation: 0 };
        let mut node = Node::new(NodeKind::Root, 0);
        node.layout = Some(layout);
        Self {
            nodes: vec![node],
            free: Vec::new(),
            tree,
            text_nodes: Vec::new(),
            root,
            static_node: None,
            previous_static_node: None,
            is_static_dirty: false,
            static_count: 0,
            same_size: Vec::new(),
            is_layout_settled: false,
            layout_listeners: Vec::new(),
            next_listener: 0,
        }
    }

    pub fn get(&self, id: NodeId) -> Option<&Node> {
        self.nodes.get(id.index as usize).filter(|node| node.generation == id.generation)
    }

    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id.index as usize]
    }

    fn node_mut(&mut self, id: NodeId) -> &mut Node {
        &mut self.nodes[id.index as usize]
    }

    pub fn layout(&self, id: NodeId) -> Option<&yoga::Layout> {
        self.get(id)?.layout.map(|layout| self.tree.layout(layout))
    }

    pub fn is_displayed(&self, id: NodeId) -> bool {
        self.node(id).layout.is_some_and(|id| self.tree.style(id).display == yoga::Display::Flex)
    }

    /// How many nodes are in use, the root included.
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.nodes.len() - self.free.len()
    }

    fn insert(&mut self, kind: NodeKind) -> NodeId {
        if let Some(index) = self.free.pop() {
            let slot = &mut self.nodes[index as usize];
            let generation = slot.generation;
            *slot = Node::new(kind, generation);
            return NodeId { index, generation };
        }
        self.nodes.push(Node::new(kind, 0));
        NodeId { index: self.nodes.len() as u32 - 1, generation: 0 }
    }

    pub fn create_box(&mut self, props: Rc<BoxProps>) -> NodeId {
        let layout = self.tree.new_node();
        styles::apply_box(&mut self.tree, layout, &props.style);
        self.static_count += usize::from(props.is_static);
        let id = self.insert(NodeKind::Box { props });
        self.node_mut(id).layout = Some(layout);
        id
    }

    pub fn create_text(&mut self, props: TextKind, content: Str, is_nested: bool) -> NodeId {
        let id = self.insert(NodeKind::Text { props, is_nested, content });
        if !is_nested {
            let layout = self.tree.new_node();
            styles::apply_text(&mut self.tree, layout);
            self.tree.set_measured(layout, true);
            if self.text_nodes.len() <= layout.index() {
                self.text_nodes.resize(layout.index() + 1, 0);
            }
            self.text_nodes[layout.index()] = id.index;
            self.node_mut(id).layout = Some(layout);
        }
        id
    }

    pub fn create_raw_text(&mut self, text: Str) -> NodeId {
        self.insert(NodeKind::Raw(text))
    }

    pub fn update_box(&mut self, id: NodeId, props: Rc<BoxProps>) {
        // Static content has to be written again whenever it is rendered.
        self.is_static_dirty |= props.is_static;
        if matches!(&self.node(id).kind, NodeKind::Box { props: old } if *old == props) {
            return;
        }
        let is_hidden = self.node(id).is_hidden;
        if let Some(layout) = self.node(id).layout {
            styles::apply_box(&mut self.tree, layout, &props.style);
            if is_hidden {
                self.tree.set_display(layout, yoga::Display::None);
            }
        }
        self.static_count += usize::from(props.is_static);
        self.static_count -= usize::from(self.node(id).is_static());
        self.node_mut(id).kind = NodeKind::Box { props };
    }

    pub fn update_text(&mut self, id: NodeId, props: TextKind, content: Str) {
        let node = self.node_mut(id);
        let NodeKind::Text { props: old, is_nested, content: old_content } = &mut node.kind else { return };
        let mut is_changed = *old_content != content;
        if is_changed {
            *old_content = content;
        }
        if *old != props {
            // The style of nested text is part of the text around it.
            is_changed |= *is_nested;
            if old.wrap() != props.wrap() {
                node.narrowest.set(0.0);
                is_changed = true;
            }
            *old = props;
            *node.drawn.get_mut() = None;
        }
        if is_changed {
            self.mark_text_changed(id);
        }
    }

    pub fn set_text(&mut self, id: NodeId, text: Str) {
        self.node_mut(id).kind = NodeKind::Raw(text);
        self.mark_text_changed(id);
    }

    /// Hide or show a node when the boundary around it suspends or resumes.
    pub fn set_hidden(&mut self, id: NodeId, is_hidden: bool) {
        let node = self.node_mut(id);
        node.is_hidden = is_hidden;
        let displays_none = matches!(&node.kind, NodeKind::Box { props } if props.style.display == Some(crate::style::Display::None));
        if let Some(layout) = node.layout {
            let display = if is_hidden || displays_none { yoga::Display::None } else { yoga::Display::Flex };
            self.tree.set_display(layout, display);
        }
        if self.node(id).layout.is_none() {
            self.mark_text_changed(id);
        }
    }

    /// Put a new node's children into it.
    pub fn set_children(&mut self, parent: NodeId, children: Vec<NodeId>) {
        if let Some(layout) = self.node(parent).layout {
            let layouts: Vec<_> = children.iter().filter_map(|&child| self.node(child).layout).collect();
            if !layouts.is_empty() {
                self.tree.set_children(layout, layouts);
            }
        }
        for &child in &children {
            self.node_mut(child).parent = Some(parent);
        }
        self.node_mut(parent).children = children;
    }

    pub fn insert_before(&mut self, parent: NodeId, child: NodeId, before: Option<NodeId>) {
        if let Some(old_parent) = self.node(child).parent {
            self.detach(old_parent, child);
        }
        let siblings = &self.node(parent).children;
        let index = before
            .and_then(|before| siblings.iter().position(|&sibling| sibling == before))
            .unwrap_or(siblings.len());
        if let (Some(parent_layout), Some(child_layout)) = (self.node(parent).layout, self.node(child).layout)
        {
            self.tree.insert_child(parent_layout, child_layout, index);
        }
        self.node_mut(parent).children.insert(index, child);
        self.node_mut(child).parent = Some(parent);
        if self.node(parent).is_text() {
            self.mark_text_changed(parent);
        }
    }

    fn detach(&mut self, parent: NodeId, child: NodeId) {
        if let (Some(parent_layout), Some(child_layout)) = (self.node(parent).layout, self.node(child).layout)
        {
            self.tree.remove_child(parent_layout, child_layout);
        }
        self.node_mut(child).parent = None;
        self.node_mut(parent).children.retain(|&sibling| sibling != child);
        if self.node(parent).is_text() {
            self.mark_text_changed(parent);
        }
    }

    /// Take a node out of the tree and release it with everything below it.
    pub fn remove(&mut self, id: NodeId) {
        let mut ancestor = self.static_node;
        while let Some(node) = ancestor {
            if node == id {
                self.static_node = None;
                break;
            }
            ancestor = self.node(node).parent;
        }
        if let Some(parent) = self.node(id).parent {
            self.detach(parent, id);
        }
        if let Some(layout) = self.node(id).layout {
            self.tree.free_recursive(layout);
        }
        self.release(id);
    }

    fn release(&mut self, id: NodeId) {
        for child in std::mem::take(&mut self.node_mut(id).children) {
            self.release(child);
        }
        self.static_count -= usize::from(self.node(id).is_static());
        let node = self.node_mut(id);
        *node = Node::new(NodeKind::Root, node.generation.wrapping_add(1));
        self.free.push(id.index);
    }

    /// Forget the squashed text up to the closest text that is measured, and measure that again if its size
    /// can be different.
    fn mark_text_changed(&mut self, id: NodeId) {
        let mut next = Some(id);
        while let Some(id) = next {
            let node = self.node_mut(id);
            let old = node.squashed.get_mut().take();
            if let Some(layout) = node.layout {
                let node = self.node(id);
                // The root is no text and has nothing to measure.
                if node.parent.is_none() {
                    return;
                }
                if old.is_some_and(|(_, old)| self.has_same_size(node, &old)) {
                    self.same_size.push(id);
                } else {
                    node.narrowest.set(f32::INFINITY);
                    self.tree.mark_dirty(layout);
                }
                return;
            }
            next = node.parent;
        }
    }

    /// Whether a text takes as much space as before, in every width that the layout asked about.
    fn has_same_size(&self, node: &Node, old: &Rc<str>) -> bool {
        let (old, new) = (measure_text(old), measure_text(&self.squash(node)));
        // With less space than that, it was wrapped, and the new text may wrap in other places.
        old == new && new.width as f32 <= node.narrowest.get()
    }

    pub fn calculate_layout(&mut self, width: usize) {
        let Some(root) = self.node(self.root).layout else { return };
        self.tree.set_dimension(root, yoga::Dimension::Width, yoga::Length::points(width as f32));

        // Texts of the same size need no new layout. Yoga remembers sizes from before, though, and its results
        // can be off by a cell until the next time, so that Ink's layout settles with the next change.
        let same_size = std::mem::take(&mut self.same_size);
        let has_changed = self.tree.is_dirty(root);
        if !has_changed && (same_size.is_empty() || self.is_layout_settled) {
            return;
        }
        for id in same_size {
            // Texts may be gone by now.
            if let Some(node) = self.get(id)
                && let Some(layout) = node.layout
            {
                node.narrowest.set(f32::INFINITY);
                self.tree.mark_dirty(layout);
            }
        }
        self.is_layout_settled = !has_changed;

        // The tree is taken out so that measuring can read the text nodes meanwhile.
        let mut tree = std::mem::take(&mut self.tree);
        tree.calculate_layout(
            root,
            f32::NAN,
            f32::NAN,
            yoga::Direction::Ltr,
            &mut |layout, width, mode, _, _| {
                let node = self.text_nodes[layout.index()];
                self.measure_text_node(&self.nodes[node as usize], width, mode)
            },
        );
        self.tree = tree;
    }

    fn measure_text_node(&self, node: &Node, width: f32, mode: yoga::MeasureMode) -> yoga::Size {
        let NodeKind::Text { props, .. } = &node.kind else { return yoga::Size::default() };
        let text = self.squash(node);
        if mode != yoga::MeasureMode::Undefined {
            node.narrowest.set(node.narrowest.get().min(width));
        }
        let natural = measure_text(&text);
        let as_size = |size: crate::text::wrap_text::TextSize| yoga::Size {
            width: size.width as f32,
            height: size.height as f32,
        };
        if mode == yoga::MeasureMode::Undefined || natural.width as f32 <= width {
            return as_size(natural);
        }
        let wrap = props.wrap();
        let wrapped =
            as_size(measure_text(&crate::text::wrap_text::wrap_text(&text, f64::from(width), wrap)));
        // Truncated text keeps the whole width, or a wide character at the cut would truncate it again.
        if wrap.truncates() { yoga::Size { width, ..wrapped } } else { wrapped }
    }

    pub fn find_static_node(&self) -> Option<NodeId> {
        if self.static_count == 0 { None } else { self.find_static_below(self.root) }
    }

    fn find_static_below(&self, id: NodeId) -> Option<NodeId> {
        let node = self.node(id);
        if node.is_static() {
            return Some(id);
        }
        if node.is_text() {
            return None;
        }
        node.children.iter().find_map(|&child| self.find_static_below(child))
    }

    pub fn add_layout_listener(&mut self, listener: Callback) -> u64 {
        self.next_listener += 1;
        self.layout_listeners.push((self.next_listener, listener));
        self.next_listener
    }

    pub fn remove_layout_listener(&mut self, id: u64) {
        self.layout_listeners.retain(|(listener, _)| *listener != id);
    }

    pub fn layout_listeners(&self) -> Vec<Callback> {
        self.layout_listeners.iter().map(|(_, listener)| Rc::clone(listener)).collect()
    }
}

pub(crate) fn box_inside_text() -> Error {
    Error::new("<Box> can’t be nested inside <Text> component")
}

pub(crate) fn text_outside_text(text: &str) -> Error {
    Error::new(format!("Text string \"{text}\" must be rendered inside <Text> component"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(dom: &mut Dom, content: &'static str) -> NodeId {
        dom.create_text(TextKind::Transform(None), Str::Static(content), false)
    }

    /// Whether the last change led to a new layout.
    fn has_new_layout(dom: &mut Dom, width: usize) -> bool {
        let root = dom.node(dom.root).layout.unwrap();
        dom.tree.mark_layout_seen(root);
        dom.calculate_layout(width);
        dom.tree.has_new_layout(root)
    }

    #[test]
    fn texts_only_lead_to_a_new_layout_when_their_size_changes() {
        let mut dom = Dom::new();
        let (first, second) = (text(&mut dom, "a"), text(&mut dom, "long text"));
        dom.set_children(dom.root, vec![first, second]);
        let change = |dom: &mut Dom, id: NodeId, content: &'static str| {
            dom.update_text(id, TextKind::Transform(None), Str::Static(content));
        };
        assert!(has_new_layout(&mut dom, 20));
        assert!(!has_new_layout(&mut dom, 20), "nothing changed");

        change(&mut dom, first, "b");
        assert!(has_new_layout(&mut dom, 20), "the layout settles once");
        for content in ["c", "\x1b[1md\x1b[22m", "é", "c"] {
            change(&mut dom, first, content);
            assert!(!has_new_layout(&mut dom, 20), "{content:?} is as wide as before");
        }
        for content in ["cc", "c\nc", "", "日"] {
            change(&mut dom, first, content);
            assert!(has_new_layout(&mut dom, 20), "{content:?} has another size");
        }

        // The second text has to wrap now, and nobody knows where without a new layout.
        assert!(has_new_layout(&mut dom, 6));
        for content in ["text long", "long text", "lo ngtext"] {
            change(&mut dom, second, content);
            assert!(has_new_layout(&mut dom, 6), "{content:?} can wrap in other places");
        }
        change(&mut dom, second, "l ongtext");
        dom.remove(second);
        assert!(has_new_layout(&mut dom, 6), "texts can be gone before they are measured again");
    }
}
