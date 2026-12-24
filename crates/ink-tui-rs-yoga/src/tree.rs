//! The node tree: structure, styles and dirty tracking.

use crate::algorithm::{Engine, MeasureFn};
use crate::layout::Layout;
use crate::style::{
    Align, BoxSizing, Dimension, Direction, Display, Edge, FlexDirection, Gutter, Justify, Length, Overflow,
    PositionType, Style, Wrap,
};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct NodeId(u32);

impl NodeId {
    /// Small and unique among the nodes of a tree, for keeping other data in a list.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Default)]
pub struct Node {
    pub(crate) style: Style,
    pub(crate) layout: Layout,
    pub(crate) parent: Option<NodeId>,
    pub(crate) children: Vec<NodeId>,
    /// Width and height after equal minimum and maximum sizes override them.
    pub(crate) processed: [Length; 2],
    pub(crate) line_index: usize,
    pub(crate) is_dirty: bool,
    /// Sized by the measure function, and rounded so that text is never cut off.
    pub(crate) is_measured: bool,
}

#[derive(Default)]
pub struct Tree {
    nodes: Vec<Node>,
    free: Vec<NodeId>,
    generation: u32,
}

impl std::ops::Index<NodeId> for Tree {
    type Output = Node;

    #[inline]
    fn index(&self, id: NodeId) -> &Node {
        &self.nodes[id.0 as usize]
    }
}

impl std::ops::IndexMut<NodeId> for Tree {
    #[inline]
    fn index_mut(&mut self, id: NodeId) -> &mut Node {
        &mut self.nodes[id.0 as usize]
    }
}

impl Tree {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn new_node(&mut self) -> NodeId {
        let node = Node { is_dirty: true, ..Node::default() };
        if let Some(id) = self.free.pop() {
            self[id] = node;
            return id;
        }
        self.nodes.push(node);
        NodeId(self.nodes.len() as u32 - 1)
    }

    /// Release a node and everything below it. Their ids may be reused.
    pub fn free_recursive(&mut self, id: NodeId) {
        if let Some(parent) = self[id].parent {
            self.remove_child(parent, id);
        }
        self.free_subtree(id);
    }

    fn free_subtree(&mut self, id: NodeId) {
        for child in std::mem::take(&mut self[id].children) {
            self.free_subtree(child);
        }
        // Everything else is overwritten when the slot is used again.
        self[id].parent = None;
        self.free.push(id);
    }

    pub fn insert_child(&mut self, parent: NodeId, child: NodeId, index: usize) {
        debug_assert!(self[child].parent.is_none(), "the child already has a parent");
        debug_assert!(!self[parent].is_measured, "measured nodes can't have children");
        self[parent].children.insert(index, child);
        self[child].parent = Some(parent);
        self.mark_dirty(parent);
    }

    /// Give a node that has none yet all of its children at once.
    pub fn set_children(&mut self, parent: NodeId, children: Vec<NodeId>) {
        debug_assert!(self[parent].children.is_empty(), "the node has no children yet");
        for &child in &children {
            debug_assert!(self[child].parent.is_none(), "the child already has a parent");
            self[child].parent = Some(parent);
        }
        self[parent].children = children;
        self.mark_dirty(parent);
    }

    pub fn remove_child(&mut self, parent: NodeId, child: NodeId) {
        let Some(index) = self[parent].children.iter().position(|&c| c == child) else { return };
        self[parent].children.remove(index);
        self[child].parent = None;
        self[child].layout = Layout::default();
        self.mark_dirty(parent);
    }

    pub fn child_count(&self, id: NodeId) -> usize {
        self[id].children.len()
    }

    pub fn layout(&self, id: NodeId) -> &Layout {
        &self[id].layout
    }

    pub fn style(&self, id: NodeId) -> &Style {
        &self[id].style
    }

    pub fn is_dirty(&self, id: NodeId) -> bool {
        self[id].is_dirty
    }

    /// Mark a node whose content changed, so that it is measured again.
    pub fn mark_dirty(&mut self, id: NodeId) {
        let mut next = Some(id);
        while let Some(id) = next {
            let node = &mut self[id];
            if node.is_dirty {
                break;
            }
            node.is_dirty = true;
            node.layout.computed_flex_basis = f32::NAN;
            next = node.parent;
        }
    }

    /// Let the measure function passed to [`Tree::calculate_layout`] size this node.
    pub fn set_measured(&mut self, id: NodeId, is_measured: bool) {
        debug_assert!(!is_measured || self[id].children.is_empty(), "measured nodes can't have children");
        self[id].is_measured = is_measured;
    }

    /// Lay out the tree under `root`. Undefined owner sizes are NaN.
    pub fn calculate_layout(
        &mut self,
        root: NodeId,
        owner_width: f32,
        owner_height: f32,
        direction: Direction,
        measure: &mut MeasureFn<'_>,
    ) {
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        Engine::new(self, measure, generation).run(root, owner_width, owner_height, direction);
    }

    fn update<T: PartialEq>(&mut self, id: NodeId, field: impl FnOnce(&mut Style) -> &mut T, value: T) {
        let field = field(&mut self[id].style);
        if *field != value {
            *field = value;
            self.mark_dirty(id);
        }
    }

    fn update_edge(
        &mut self,
        id: NodeId,
        field: impl Fn(&mut Style) -> &mut crate::style::Edges,
        edge: Edge,
        value: Length,
    ) {
        let edges = field(&mut self[id].style);
        if edges.get(edge) != value {
            edges.set(edge, value);
            self.mark_dirty(id);
        }
    }

    pub fn set_direction(&mut self, id: NodeId, value: Direction) {
        self.update(id, |s| &mut s.direction, value);
    }

    pub fn set_flex_direction(&mut self, id: NodeId, value: FlexDirection) {
        self.update(id, |s| &mut s.flex_direction, value);
    }

    pub fn set_justify_content(&mut self, id: NodeId, value: Justify) {
        self.update(id, |s| &mut s.justify_content, value);
    }

    pub fn set_align_content(&mut self, id: NodeId, value: Align) {
        self.update(id, |s| &mut s.align_content, value);
    }

    pub fn set_align_items(&mut self, id: NodeId, value: Align) {
        self.update(id, |s| &mut s.align_items, value);
    }

    pub fn set_align_self(&mut self, id: NodeId, value: Align) {
        self.update(id, |s| &mut s.align_self, value);
    }

    pub fn set_position_type(&mut self, id: NodeId, value: PositionType) {
        self.update(id, |s| &mut s.position_type, value);
    }

    pub fn set_flex_wrap(&mut self, id: NodeId, value: Wrap) {
        self.update(id, |s| &mut s.flex_wrap, value);
    }

    pub fn set_overflow(&mut self, id: NodeId, value: Overflow) {
        self.update(id, |s| &mut s.overflow, value);
    }

    pub fn set_display(&mut self, id: NodeId, value: Display) {
        self.update(id, |s| &mut s.display, value);
    }

    pub fn set_box_sizing(&mut self, id: NodeId, value: BoxSizing) {
        self.update(id, |s| &mut s.box_sizing, value);
    }

    pub fn set_flex(&mut self, id: NodeId, value: Option<f32>) {
        self.update(id, |s| &mut s.flex, defined(value));
    }

    pub fn set_flex_grow(&mut self, id: NodeId, value: Option<f32>) {
        self.update(id, |s| &mut s.flex_grow, defined(value));
    }

    pub fn set_flex_shrink(&mut self, id: NodeId, value: Option<f32>) {
        self.update(id, |s| &mut s.flex_shrink, defined(value));
    }

    pub fn set_flex_basis(&mut self, id: NodeId, value: Length) {
        self.update(id, |s| &mut s.flex_basis, value);
    }

    pub fn set_margin(&mut self, id: NodeId, edge: Edge, value: Length) {
        self.update_edge(id, |s| &mut s.margin, edge, value);
    }

    pub fn set_position(&mut self, id: NodeId, edge: Edge, value: Length) {
        self.update_edge(id, |s| &mut s.position, edge, value);
    }

    pub fn set_padding(&mut self, id: NodeId, edge: Edge, value: Length) {
        self.update_edge(id, |s| &mut s.padding, edge, value);
    }

    pub fn set_border(&mut self, id: NodeId, edge: Edge, value: f32) {
        self.update_edge(id, |s| &mut s.border, edge, Length::points(value));
    }

    pub fn set_gap(&mut self, id: NodeId, gutter: Gutter, value: Length) {
        self.update(id, |s| &mut s.gap[gutter as usize], value);
    }

    pub fn set_dimension(&mut self, id: NodeId, dimension: Dimension, value: Length) {
        self.update(id, |s| &mut s.dimensions[dimension as usize], value);
    }

    pub fn set_min_dimension(&mut self, id: NodeId, dimension: Dimension, value: Length) {
        self.update(id, |s| &mut s.min_dimensions[dimension as usize], value);
    }

    pub fn set_max_dimension(&mut self, id: NodeId, dimension: Dimension, value: Length) {
        self.update(id, |s| &mut s.max_dimensions[dimension as usize], value);
    }

    /// Zero and infinite ratios act as unset.
    pub fn set_aspect_ratio(&mut self, id: NodeId, value: Option<f32>) {
        self.update(id, |s| &mut s.aspect_ratio, value.filter(|ratio| *ratio != 0.0 && ratio.is_finite()));
    }
}

fn defined(value: Option<f32>) -> Option<f32> {
    value.filter(|value| !value.is_nan())
}
