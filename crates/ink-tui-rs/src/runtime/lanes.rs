//! Priorities of updates. A render handles one priority at a time and leaves the rest for later.

use std::ops::{BitAnd, BitOr, BitOrAssign, Not};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) struct Lanes(u8);

impl Lanes {
    pub const NONE: Self = Self(0);
    /// Key presses and pastes, and updates from layout effects.
    pub const SYNC: Self = Self(1);
    /// Everything without a special priority.
    pub const DEFAULT: Self = Self(1 << 1);
    /// Updates inside `start_transition`, which may be interrupted.
    pub const TRANSITION: Self = Self(1 << 2);
    /// Another try at rendering a suspended boundary.
    pub const RETRY: Self = Self(1 << 3);
    /// The delayed half of `use_deferred_value`.
    pub const DEFERRED: Self = Self(1 << 4);

    /// Rendered together and without interruption.
    pub const URGENT: Self = Self(Self::SYNC.0 | Self::DEFAULT.0);
    pub const COUNT: usize = 5;

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn intersects(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    pub fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// The lanes to render next.
    pub fn most_urgent(self) -> Self {
        let urgent = self & Self::URGENT;
        if urgent.is_empty() { self.lowest() } else { urgent }
    }

    /// The single most urgent lane.
    pub fn lowest(self) -> Self {
        Self(self.0 & self.0.wrapping_neg())
    }

    pub fn is_more_urgent_than(self, other: Self) -> bool {
        self.lowest().0 < other.lowest().0
    }

    pub fn iter(self) -> impl Iterator<Item = (usize, Self)> {
        (0..Self::COUNT)
            .map(|index| (index, Self(1 << index)))
            .filter(move |(_, lane)| self.intersects(*lane))
    }
}

impl BitOr for Lanes {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl BitOrAssign for Lanes {
    fn bitor_assign(&mut self, other: Self) {
        self.0 |= other.0;
    }
}

impl BitAnd for Lanes {
    type Output = Self;

    fn bitand(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }
}

impl Not for Lanes {
    type Output = Self;

    fn not(self) -> Self {
        Self(!self.0)
    }
}
