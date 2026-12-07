//! Explicit interests let built-ins skip unrelated hooks and avoid copying
//! message drafts unnecessarily. Custom legacy implementations default to ALL.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HookMask(u16);

impl HookMask {
    pub const NONE: Self = Self(0);
    pub const ALL: Self = Self(u16::MAX);
    pub const SEND: Self = Self(1 << 0);
    pub const EDIT: Self = Self(1 << 1);
    pub const CREATE: Self = Self(1 << 2);
    pub const UPDATE: Self = Self(1 << 3);
    pub const DELETE: Self = Self(1 << 4);
    pub const TYPING: Self = Self(1 << 5);
    pub const REPLY: Self = Self(1 << 6);
    pub const MESSAGE_MENU: Self = Self(1 << 7);
    pub const MESSAGE_ACTION: Self = Self(1 << 8);
    pub const HEADER: Self = Self(1 << 9);
    pub const COMPOSER: Self = Self(1 << 10);
    pub const UI_POLICY: Self = Self(1 << 11);
    pub const IMAGE_TOOLTIP: Self = Self(1 << 12);
    pub const SURFACE: Self = Self(1 << 13);
    pub const DRAFT: Self = Self(1 << 14);

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }
}
