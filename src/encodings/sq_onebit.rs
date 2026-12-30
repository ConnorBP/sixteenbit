use crate::types::{ColorIndex, IndexedImage};

/// Errors produced when constructing or decoding a [`SqOneBitMask`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqOneBitError {
    /// Mask byte length must be non-empty and map to a square side length divisible by 8
    /// (e.g. 8 bytes for 8x8, 32 bytes for 16x16, 128 bytes for 32x32).
    InvalidByteLength(usize),
    /// Side length must be non-zero and a multiple of 8.
    InvalidSize(usize),
    /// Hex decoding failed.
    InvalidHex(String),
}

impl std::fmt::Display for SqOneBitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidByteLength(n) => {
                write!(f, "invalid SqOneBit byte length {n} (expected (8*k)^2 / 8)")
            }
            Self::InvalidSize(s) => write!(f, "invalid SqOneBit size {s} (must be multiple of 8)"),
            Self::InvalidHex(e) => write!(f, "invalid hex: {e}"),
        }
    }
}

impl std::error::Error for SqOneBitError {}

/// Square 1-bit-per-pixel mask encoding (no header byte).
///
/// Bits are packed row-major, MSB-first within each byte:
/// - `bit_pos = y * size + x`
/// - `byte_idx = bit_pos / 8`
/// - `bit_idx = 7 - (bit_pos % 8)`
///
/// For a 16x16 mask: `16 * 16 / 8 = 32` bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqOneBitMask {
    pub size: usize,
    pub bytes: Vec<u8>,
}

impl SqOneBitMask {
    /// Creates an all-zero (false) square mask of dimension `size x size`.
    pub fn new(size: usize) -> Result<Self, SqOneBitError> {
        if size == 0 || size % 8 != 0 {
            return Err(SqOneBitError::InvalidSize(size));
        }
        let byte_len = size
            .checked_mul(size)
            .map(|bits| bits / 8)
            .ok_or(SqOneBitError::InvalidSize(size))?;
        Ok(Self {
            size,
            bytes: vec![0u8; byte_len],
        })
    }

    /// Constructs a mask from raw packed bytes, inferring `size = isqrt(bytes.len() * 8)`.
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, SqOneBitError> {
        let total_bits = bytes.len().checked_mul(8).unwrap_or(0);
        if total_bits == 0 {
            return Err(SqOneBitError::InvalidByteLength(bytes.len()));
        }
        let side = Self::int_sqrt(total_bits);
        if side * side != total_bits || side % 8 != 0 {
            return Err(SqOneBitError::InvalidByteLength(bytes.len()));
        }
        Ok(Self { size: side, bytes })
    }

    /// Exact integer floor square root (avoids floating-point precision loss).
    fn int_sqrt(n: usize) -> usize {
        if n <= 1 {
            return n;
        }
        let mut x0 = n >> 1;
        let mut x1 = (x0 + n / x0) >> 1;
        while x1 < x0 {
            x0 = x1;
            x1 = (x0 + n / x0) >> 1;
        }
        x0
    }

    /// Builds a square mask from a predicate function `(x, y) -> bool`.
    pub fn from_fn(size: usize, f: impl Fn(usize, usize) -> bool) -> Result<Self, SqOneBitError> {
        let mut mask = Self::new(size)?;
        for y in 0..size {
            for x in 0..size {
                if f(x, y) {
                    mask.set(x, y, true);
                }
            }
        }
        Ok(mask)
    }

    /// Builds a mask from the non-empty pixels of a square `IndexedImage`.
    pub fn from_indexed<const N: usize, const W: usize>(
        image: &IndexedImage<N, W>,
    ) -> Result<Self, SqOneBitError> {
        if W.checked_mul(W) != Some(N) {
            return Err(SqOneBitError::InvalidSize(W));
        }
        let mut mask = Self::new(W)?;
        for (x, y, p) in image.enumerate_pixels() {
            if *p != ColorIndex::Empty {
                mask.set(x as usize, y as usize, true);
            }
        }
        Ok(mask)
    }

    /// Reads bit `(x, y)`, returning `None` if out of bounds.
    pub fn get(&self, x: usize, y: usize) -> Option<bool> {
        if x >= self.size || y >= self.size {
            return None;
        }
        let bit_pos = y * self.size + x;
        let byte_idx = bit_pos / 8;
        let bit_shift = 7 - (bit_pos % 8);
        Some(((self.bytes[byte_idx] >> bit_shift) & 1) == 1)
    }

    /// Sets bit `(x, y)`. Returns `false` if out of bounds.
    pub fn set(&mut self, x: usize, y: usize, value: bool) -> bool {
        if x >= self.size || y >= self.size {
            return false;
        }
        let bit_pos = y * self.size + x;
        let byte_idx = bit_pos / 8;
        let bit_mask = 1u8 << (7 - (bit_pos % 8));
        if value {
            self.bytes[byte_idx] |= bit_mask;
        } else {
            self.bytes[byte_idx] &= !bit_mask;
        }
        true
    }

    /// Encodes the mask bytes as lowercase hex.
    pub fn to_hex(&self) -> String {
        hex::encode(&self.bytes)
    }

    /// Decodes a hex string into a [`SqOneBitMask`].
    pub fn from_hex(hex_str: &str) -> Result<Self, SqOneBitError> {
        let raw =
            hex::decode(hex_str.trim()).map_err(|e| SqOneBitError::InvalidHex(e.to_string()))?;
        Self::from_bytes(raw)
    }
}
