//! Results of a layout pass, with the measurements cached between passes.

use crate::algorithm::SizingMode;
use crate::style::{Dimension, Direction, PhysicalEdge};

/// Yoga found that nearly all layouts need fewer entries than this.
pub(crate) const MAX_CACHED_MEASUREMENTS: usize = 8;

#[derive(Clone, Copy, Debug)]
pub(crate) struct CachedMeasurement {
    pub available: [f32; 2],
    pub modes: [SizingMode; 2],
    pub computed: [f32; 2],
}

impl CachedMeasurement {
    pub const EMPTY: Self =
        Self { available: [-1.0; 2], modes: [SizingMode::MaxContent; 2], computed: [-1.0; 2] };
}

/// Position and size of a node, relative to its parent.
#[derive(Clone, Debug)]
pub struct Layout {
    pub(crate) computed_flex_basis: f32,
    pub(crate) generation: u32,
    pub(crate) last_owner_direction: Direction,
    pub(crate) cached_count: usize,
    pub(crate) cached_measurements: [CachedMeasurement; MAX_CACHED_MEASUREMENTS],
    pub(crate) cached_layout: CachedMeasurement,

    pub(crate) direction: Direction,
    pub(crate) dimensions: [f32; 2],
    pub(crate) measured: [f32; 2],
    pub(crate) position: [f32; 4],
    pub(crate) margin: [f32; 4],
    pub(crate) border: [f32; 4],
    pub(crate) padding: [f32; 4],
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            computed_flex_basis: f32::NAN,
            generation: 0,
            last_owner_direction: Direction::Inherit,
            cached_count: 0,
            cached_measurements: [CachedMeasurement::EMPTY; MAX_CACHED_MEASUREMENTS],
            cached_layout: CachedMeasurement::EMPTY,
            direction: Direction::Inherit,
            dimensions: [f32::NAN; 2],
            measured: [f32::NAN; 2],
            position: [0.0; 4],
            margin: [0.0; 4],
            border: [0.0; 4],
            padding: [0.0; 4],
        }
    }
}

impl Layout {
    pub fn left(&self) -> f32 {
        self.position(PhysicalEdge::Left)
    }

    pub fn top(&self) -> f32 {
        self.position(PhysicalEdge::Top)
    }

    pub fn width(&self) -> f32 {
        self.dimensions[Dimension::Width as usize]
    }

    pub fn height(&self) -> f32 {
        self.dimensions[Dimension::Height as usize]
    }

    pub fn position(&self, edge: PhysicalEdge) -> f32 {
        self.position[edge as usize]
    }

    pub fn margin(&self, edge: PhysicalEdge) -> f32 {
        self.margin[edge as usize]
    }

    pub fn border(&self, edge: PhysicalEdge) -> f32 {
        self.border[edge as usize]
    }

    pub fn padding(&self, edge: PhysicalEdge) -> f32 {
        self.padding[edge as usize]
    }

    pub(crate) fn measured(&self, dimension: Dimension) -> f32 {
        self.measured[dimension as usize]
    }

    pub(crate) fn set_position(&mut self, edge: PhysicalEdge, value: f32) {
        self.position[edge as usize] = value;
    }

    pub(crate) fn zero(&mut self) {
        *self = Self { dimensions: [0.0; 2], ..Self::default() };
    }
}
