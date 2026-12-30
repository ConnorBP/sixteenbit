use crate::types::{ColorIndex, IndexedImage};
use bytemuck::Contiguous;

/// Number of bits reserved for `left_offset` in the 1-byte header (0..=15).
pub const HEADER_OFFSET_BITS: u8 = 4;
/// Number of bits reserved for `encoded_width` in the 1-byte header (0..=15, representing width 1..=16).
pub const HEADER_WIDTH_BITS: u8 = 4;
/// Maximum exclusive value for `left_offset` (max stored value is 15).
pub const OFFSET_LIMIT: u8 = 1 << HEADER_OFFSET_BITS;
/// Maximum exclusive value for `encoded_width` (max stored value is 15, real width 16).
pub const WIDTH_LIMIT: u8 = 1 << HEADER_WIDTH_BITS;
/// Bit mask for extracting `encoded_width` from the header byte.
pub const WIDTH_MASK: u8 = WIDTH_LIMIT - 1;

/// Maximum run length representable in a single run byte (5 bits store `run_length - 1`, so 1..=32).
pub const RUN_LENGTH_LIMIT: u8 = 1 << 5;
/// Bit mask for extracting `run_length - 1` from a run byte.
pub const RUN_LENGTH_MASK: u8 = RUN_LENGTH_LIMIT - 1;

/// Structure representing an image encoded with the 1-byte-per-run color RLE format.
///
/// Format (`Mirror-RLE` v3, 16x16 max, 100% backward-compatible with v2):
/// - Byte 0 (bijective 1-byte header, `hi = b0 >> 4`, `lo = b0 & 0x0F`):
///   - If `hi + lo <= 15` (136 states, **asymmetric**, identical to v2):
///     `is_symmetric = false`, `left_offset = hi` (`0..=15`), `encoded_width = lo` (`0..=15`),
///     `real_width = encoded_width + 1` (`1..=16`), `decode_width = real_width`.
///   - If `hi + lo >= 16` (120 states, **horizontally mirror-symmetric**):
///     `is_symmetric = true`, `left_offset = 15 - hi` (`0..=14`), `encoded_width = 16 - lo` (`1..=15`),
///     `real_width = encoded_width + 1` (`2..=16`), `decode_width = ceil(real_width / 2)`.
///     Odd widths store the center column once.
/// - Bytes 1..N (runs): top 3 bits = `ColorIndex` (0..=7), bottom 5 bits = `run_length - 1` (0..=31, real length = +1).
/// - Runs wrap across `decode_width` starting at `(x = left_offset, y = vertical_trim)`.
/// - Trailing `ColorIndex::Empty` runs are omitted on encode and inferred as empty on decode.
/// - `vertical_trim` is external to the encoding and must be supplied at decode time.
/// - Empty canvas (or all rows trimmed) encodes canonically to the single byte `0x00`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct OneByteRle {
    pub header_offset: u8,
    pub header_width: u8,
    pub bytes: Vec<u8>,
}

impl OneByteRle {
    pub fn new() -> Self {
        Self {
            header_offset: 0,
            header_width: 0,
            bytes: vec![],
        }
    }

    /// Consumes a vec of bytes to create the encoder/decoder object.
    /// Returns `None` if `bytes` is empty.
    pub fn new_with_bytes(bytes: Vec<u8>) -> Option<Self> {
        if bytes.is_empty() {
            return None;
        }

        let (_, header_offset, header_width) = Self::decode_header_v3(bytes[0]);

        Some(Self {
            header_offset,
            header_width,
            bytes,
        })
    }

    /// Decodes a `Mirror-RLE` v3 bijective header byte into `(is_symmetric, left_offset, encoded_width)`.
    ///
    /// Covers all 256 byte values cleanly with zero collisions:
    /// - `hi + lo <= 15` (136 values): asymmetric (`left_offset = hi`, `encoded_width = lo`).
    /// - `hi + lo >= 16` (120 values): symmetric (`left_offset = 15 - hi`, `encoded_width = 16 - lo`).
    pub fn decode_header_v3(header_byte: u8) -> (bool, u8, u8) {
        let hi = header_byte >> HEADER_WIDTH_BITS;
        let lo = header_byte & WIDTH_MASK;
        if hi + lo <= 15 {
            (false, hi, lo)
        } else {
            (true, 15 - hi, 16 - lo)
        }
    }

    /// Encodes `(is_symmetric, left_offset, encoded_width)` into a `Mirror-RLE` v3 bijective header byte.
    ///
    /// Requires `left_offset + encoded_width <= 15`, and `encoded_width >= 1` when `sym` is `true`.
    pub fn encode_header_v3(sym: bool, left: u8, enc_w: u8) -> u8 {
        assert!(left < OFFSET_LIMIT, "left_offset out of range: {left}");
        assert!(enc_w < WIDTH_LIMIT, "encoded_width out of range: {enc_w}");
        assert!(
            left + enc_w <= 15,
            "bounding box exceeds 16px width: left={left}, enc_w={enc_w}"
        );
        if !sym {
            (left << HEADER_WIDTH_BITS) | (enc_w & WIDTH_MASK)
        } else {
            assert!(enc_w >= 1, "symmetric header requires width >= 2 (enc_w >= 1)");
            let hi = 15 - left;
            let lo = 16 - enc_w;
            (hi << HEADER_WIDTH_BITS) | (lo & WIDTH_MASK)
        }
    }

    /// Parses a header byte into `(left_offset, encoded_width)` using v3 bijective decoding.
    /// Real pixel width is `encoded_width + 1`.
    pub fn get_header_from_byte(header_byte: u8) -> (u8, u8) {
        let (_, header_offset, header_width) = Self::decode_header_v3(header_byte);
        (header_offset, header_width)
    }

    /// Returns `true` if the encoded payload uses horizontal mirror symmetry.
    pub fn is_symmetric(&self) -> bool {
        self.bytes
            .first()
            .map(|&b| Self::decode_header_v3(b).0)
            .unwrap_or(false)
    }

    /// Returns `(left_offset, encoded_width)` from the first byte, or `None` if empty.
    pub fn get_header(&self) -> Option<(u8, u8)> {
        self.bytes.first().map(|&b| Self::get_header_from_byte(b))
    }

    /// Actual bounding-box width in pixels (`encoded_width + 1`).
    pub fn real_width(&self) -> usize {
        self.header_width as usize + 1
    }

    /// Total encoded size in bytes (including the 1-byte header).
    pub fn byte_len(&self) -> usize {
        self.bytes.len()
    }

    /// Encodes the raw bytes as a lowercase hex string.
    pub fn to_hex(&self) -> String {
        hex::encode(&self.bytes)
    }

    /// Decodes a hex string (ignoring surrounding whitespace) into a `OneByteRle`.
    pub fn from_hex(hex_str: &str) -> Result<Self, String> {
        let raw = hex::decode(hex_str.trim()).map_err(|e| format!("invalid hex: {e}"))?;
        Self::new_with_bytes(raw).ok_or_else(|| "RLE payload is empty".to_string())
    }

    /// Returns ownership of inner bytes and consumes `self`.
    pub fn bytes(self) -> Vec<u8> {
        self.bytes
    }

    /// Parses and returns all run bytes following the header.
    pub fn runs(&self) -> Vec<RunByte> {
        if self.bytes.len() <= 1 {
            return vec![];
        }
        self.bytes[1..]
            .iter()
            .filter_map(|&b| RunByte::from_byte(b))
            .collect()
    }

    /// Writes the first (header) byte encoding an asymmetric `left_offset` (0..=15) and `encode_width` (0..=15).
    ///
    /// Backward-compatible with v2. Use [`Self::push_header_v3`] to set the horizontal symmetry flag.
    pub fn push_header(&mut self, offset: u8, encode_width: u8) {
        self.push_header_v3(false, offset, encode_width);
    }

    /// Writes the first (header) byte using the `Mirror-RLE` v3 bijective encoding.
    pub fn push_header_v3(&mut self, sym: bool, offset: u8, encode_width: u8) {
        assert!(self.bytes.is_empty(), "header already pushed");
        let header_byte = Self::encode_header_v3(sym, offset, encode_width);
        self.header_offset = offset;
        self.header_width = encode_width;
        self.bytes.push(header_byte);
    }

    /// Pushes one run byte after the header.
    pub fn push_pixel_run(&mut self, pixel_run: &RunByte) {
        assert!(
            !self.bytes.is_empty(),
            "push_header must be called before push_pixel_run"
        );
        self.bytes.push(pixel_run.get());
    }

    /// Appends all pixel runs from a slice.
    pub fn append_pixel_runs(&mut self, new_pixel_bytes: &[RunByte]) {
        for pixel in new_pixel_bytes {
            self.push_pixel_run(pixel);
        }
    }
}

/// Implemented for reference so we don't clone every pixel before encoding.
impl<const N: usize, const W: usize> From<&IndexedImage<N, W>> for OneByteRle {
    fn from(value: &IndexedImage<N, W>) -> Self {
        indexed_to_rle::<N, W>(value)
    }
}

/// Creates an `IndexedImage` buffer from `OneByteRle` bytes (with `vertical_trim = 0`).
impl<const N: usize, const W: usize> From<OneByteRle> for IndexedImage<N, W> {
    fn from(val: OneByteRle) -> Self {
        rle_to_indexed::<N, W>(&val, 0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunByte {
    pub color: ColorIndex, // top 3 bits
    pub run_length: u8,    // bottom 5 bits store (run_length - 1), valid range 1..=32
}

impl RunByte {
    pub fn new(color: ColorIndex, run_length: u8) -> Self {
        assert!((color as u8) < (1 << 3), "color index out of 3-bit range");
        assert!(
            (1..=RUN_LENGTH_LIMIT).contains(&run_length),
            "run_length out of range 1..={RUN_LENGTH_LIMIT}: {run_length}"
        );
        Self { color, run_length }
    }

    pub fn get(&self) -> u8 {
        assert!(
            (1..=RUN_LENGTH_LIMIT).contains(&self.run_length),
            "run_length out of range 1..={RUN_LENGTH_LIMIT}: {}",
            self.run_length
        );
        ((self.color as u8) << 5) | ((self.run_length - 1) & RUN_LENGTH_MASK)
    }

    pub fn from_byte(byte: u8) -> Option<Self> {
        ColorIndex::from_integer(byte >> 5).map(|color| Self {
            color,
            run_length: (byte & RUN_LENGTH_MASK) + 1,
        })
    }
}

/// Decodes `OneByteRle` into a fresh `IndexedImage` starting at row `trim`.
pub fn rle_to_indexed<const PIXELS: usize, const WIDTH: usize>(
    rle: &OneByteRle,
    trim: u8,
) -> IndexedImage<PIXELS, WIDTH> {
    let mut out = IndexedImage::new();
    out.vertical_trim = trim;
    rle_on_indexed(&mut out, rle, trim, true);
    out
}

/// Decodes `OneByteRle` (`Mirror-RLE` v3, backward-compatible with v2) onto an existing
/// `IndexedImage` starting at `(left_offset, trim)`.
///
/// If `overwrite` is `true`, `ColorIndex::Empty` pixels clear the destination cell;
/// otherwise transparent runs leave existing pixels untouched (layer compositing).
pub fn rle_on_indexed<const PIXELS: usize, const WIDTH: usize>(
    image_out: &mut IndexedImage<PIXELS, WIDTH>,
    rle: &OneByteRle,
    trim: u8,
    overwrite: bool,
) {
    assert!(
        WIDTH > 0 && PIXELS % WIDTH == 0,
        "invalid dimensions: PIXELS={PIXELS}, WIDTH={WIDTH}"
    );
    let Some(&header_byte) = rle.bytes.first() else {
        return;
    };

    let (is_sym, header_offset, header_width) = OneByteRle::decode_header_v3(header_byte);
    let height = PIXELS / WIDTH;
    let real_width = header_width as usize + 1;
    let decode_width = if is_sym {
        real_width.div_ceil(2)
    } else {
        real_width
    };
    let left_offset = header_offset as usize;
    let mut dx: usize = 0;
    let mut y = trim as usize;

    for b in rle.bytes.iter().skip(1) {
        let Some(run) = RunByte::from_byte(*b) else {
            break;
        };

        for _ in 0..run.run_length {
            if y >= height {
                return;
            }
            if overwrite || run.color != ColorIndex::Empty {
                let lx = left_offset + dx;
                if lx < WIDTH {
                    let index = WIDTH * y + lx;
                    if index < PIXELS {
                        image_out[(lx, y)] = run.color;
                    }
                }
                if is_sym {
                    let rx = left_offset + (real_width - 1 - dx);
                    if rx < WIDTH && rx != lx {
                        let index = WIDTH * y + rx;
                        if index < PIXELS {
                            image_out[(rx, y)] = run.color;
                        }
                    }
                }
            }

            dx += 1;
            if dx == decode_width {
                dx = 0;
                y += 1;
            }
        }
    }
}

/// Encodes an `IndexedImage` into `OneByteRle` (`Mirror-RLE` v3, bijective 1-byte header).
///
/// Requires `WIDTH <= 16` so `left_offset` and `encoded_width` fit in the 1-byte bijection.
/// Steps:
/// 1. Find the tight horizontal bounding box `[min_x..=max_x]` over non-empty pixels at `y >= vertical_trim`.
/// 2. Check horizontal mirror symmetry inside `[min_x..=max_x]` (for `real_width >= 2`).
/// 3. Emit runs in row-major order over `decode_width` (`ceil(real_width / 2)` if symmetric, else `real_width`).
/// 4. Strip trailing `ColorIndex::Empty` runs.
/// 5. Prepend the 1-byte bijective header via [`OneByteRle::push_header_v3`].
pub fn indexed_to_rle<const PIXELS: usize, const WIDTH: usize>(
    image: &IndexedImage<PIXELS, WIDTH>,
) -> OneByteRle {
    assert!(
        WIDTH > 0 && WIDTH <= WIDTH_LIMIT as usize && PIXELS % WIDTH == 0,
        "Mirror-RLE v3 requires 1 <= WIDTH <= {WIDTH_LIMIT} and PIXELS % WIDTH == 0, got PIXELS={PIXELS}, WIDTH={WIDTH}"
    );

    let height = PIXELS / WIDTH;
    let mut min_x = WIDTH as u8 - 1;
    let mut max_x = 0u8;
    let min_y = image.vertical_trim;

    for (x, y, p) in image.enumerate_pixels() {
        if y < min_y {
            continue;
        }
        if *p != ColorIndex::Empty {
            if x < min_x {
                min_x = x;
            }
            if x > max_x {
                max_x = x;
            }
        }
    }

    // Empty canvas (or only trimmed rows) -> canonical 1-byte header `0x00`.
    if min_x > max_x {
        let mut out = OneByteRle::new();
        out.push_header_v3(false, 0, 0);
        return out;
    }

    let offset = min_x;
    let encode_width = max_x - offset;
    let real_width = encode_width as usize + 1;
    debug_assert!(offset < OFFSET_LIMIT);
    debug_assert!(encode_width < WIDTH_LIMIT);
    debug_assert!(offset + encode_width <= 15);

    // Check horizontal mirror symmetry across the tight bounding box for y >= vertical_trim.
    let mut is_sym = encode_width >= 1;
    if is_sym {
        'sym_check: for y in (min_y as usize)..height {
            for dx in 0..(real_width / 2) {
                let lx = offset as usize + dx;
                let rx = max_x as usize - dx;
                if image[(lx, y)] != image[(rx, y)] {
                    is_sym = false;
                    break 'sym_check;
                }
            }
        }
    }

    let decode_width = if is_sym {
        real_width.div_ceil(2)
    } else {
        real_width
    };

    let mut runs: Vec<RunByte> = Vec::new();
    for y in (min_y as usize)..height {
        for dx in 0..decode_width {
            let p = image[(offset as usize + dx, y)];
            match runs.last_mut() {
                Some(last) if last.color == p && last.run_length < RUN_LENGTH_LIMIT => {
                    last.run_length += 1;
                }
                _ => {
                    runs.push(RunByte::new(p, 1));
                }
            }
        }
    }

    // Strip trailing empty runs (inferred as transparent on decode).
    while matches!(runs.last(), Some(r) if r.color == ColorIndex::Empty) {
        runs.pop();
    }

    let mut out = OneByteRle::new();
    out.push_header_v3(is_sym, offset, encode_width);
    out.append_pixel_runs(&runs);
    out
}
