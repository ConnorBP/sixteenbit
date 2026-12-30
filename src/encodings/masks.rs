/// Zero-byte procedural pattern masks for DNA trait selection (2-bit ID, 4 variants).
#[repr(u8)]
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
pub enum ProceduralMask {
    #[default]
    Solid = 0,
    HStripe = 1,
    VStripe = 2,
    CrossDots = 3,
}

impl ProceduralMask {
    pub const fn all() -> [Self; 4] {
        [Self::Solid, Self::HStripe, Self::VStripe, Self::CrossDots]
    }

    pub const fn from_id(id: u8) -> Option<Self> {
        match id {
            0 => Some(Self::Solid),
            1 => Some(Self::HStripe),
            2 => Some(Self::VStripe),
            3 => Some(Self::CrossDots),
            _ => None,
        }
    }

    /// Evaluates whether pixel `(x, y)` is active under this mask.
    pub const fn sample(&self, x: usize, y: usize) -> bool {
        match self {
            Self::Solid => true,
            Self::HStripe => y % 2 == 0,
            Self::VStripe => x % 2 == 0,
            Self::CrossDots => (x + y) % 2 == 0,
        }
    }
}
