use std::{ops::{Index, IndexMut}, fmt::Display};
use bytemuck::{Zeroable, Contiguous};


/// A super small 3bit color index
/// Represents a color type we can pick from our selected palette
#[repr(u8)]
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
// #[transparent(u8)]
pub enum ColorIndex {
    #[default]
    Empty = 0,
    Dark = 1,
    Bright = 2,
    Skin = 3, // Might rename this to MidTone to be more generic
    ShirtAccent1 = 4,
    PantsAccent2 = 5,
    EyesAccent3 = 6,
    Accent4 = 7,
}

// we are treating the enum as a raw u8
// so this just double checks that the compiler is in fact treating it as such
static_assertions::assert_eq_size!(ColorIndex,u8);

unsafe impl Zeroable for ColorIndex {
    fn zeroed() -> Self {
        Self::Empty
    }
}

unsafe impl Contiguous for ColorIndex {
    type Int = u8;
    const MAX_VALUE: u8 = ColorIndex::Accent4 as u8;
    const MIN_VALUE: u8 = ColorIndex::Empty as u8;
}

impl TryFrom<u8> for ColorIndex {
    type Error = u8;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::from_u8(value).ok_or(value)
    }
}

impl Display for ColorIndex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self)
    }
}

impl ColorIndex {
    pub const fn from_u8(val: u8) -> Option<Self> {
        match val {
            0 => Some(Self::Empty),
            1 => Some(Self::Dark),
            2 => Some(Self::Bright),
            3 => Some(Self::Skin),
            4 => Some(Self::ShirtAccent1),
            5 => Some(Self::PantsAccent2),
            6 => Some(Self::EyesAccent3),
            7 => Some(Self::Accent4),
            _ => None,
        }
    }

    /// Maps an ASCII art symbol to a `ColorIndex`.
    /// `.` = Empty, `#` = Dark, `W` = Bright, `S` = Skin,
    /// `C` = ShirtAccent1, `P` = PantsAccent2, `E` = EyesAccent3, `A` = Accent4.
    pub const fn from_char(c: char) -> Option<Self> {
        match c {
            '.' | ' ' => Some(Self::Empty),
            '#' => Some(Self::Dark),
            'W' => Some(Self::Bright),
            'S' => Some(Self::Skin),
            'C' => Some(Self::ShirtAccent1),
            'P' => Some(Self::PantsAccent2),
            'E' => Some(Self::EyesAccent3),
            'A' => Some(Self::Accent4),
            _ => None,
        }
    }

    pub const fn to_char(&self) -> char {
        match self {
            Self::Empty => '.',
            Self::Dark => '#',
            Self::Bright => 'W',
            Self::Skin => 'S',
            Self::ShirtAccent1 => 'C',
            Self::PantsAccent2 => 'P',
            Self::EyesAccent3 => 'E',
            Self::Accent4 => 'A',
        }
    }
}

/// Representation of the Non-Encoded pixel bytes that are in the intermediary indexed format already.
#[derive(Clone, PartialEq, Eq)]
pub struct IndexedImage<const N: usize, const W: usize> {
    pub vertical_trim: u8,
    resolution: [u8;2],
    pixels: [ColorIndex;N],
}

impl<const N: usize, const W: usize> std::fmt::Debug for IndexedImage<N, W> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(
            f,
            "IndexedImage({}x{}, trim={}):",
            self.resolution[0], self.resolution[1], self.vertical_trim
        )?;
        for row in self.to_ascii() {
            writeln!(f, "  {row}")?;
        }
        Ok(())
    }
}

impl<const N: usize, const W: usize> IndexedImage<N,W> {
    /// shifts all pixels by (x, y) and drops any out of bounds
    pub fn shift(&mut self, x_offset: i32, y_offset: i32) {
        let res = self.resolution;

        let sampler = self.clone();

        for (new_x, new_y,p) in self.enumerate_pixels_mut() {

            let sample_x = (new_x as i32) - x_offset;
            let sample_y = (new_y as i32) - y_offset;

            *p = if
            sample_x >= res[0] as i32
            || sample_x < 0
            || sample_y >= res[1] as i32
            || sample_y < 0
            {
                ColorIndex::Empty
            } else {
                sampler[(sample_x as usize, sample_y as usize)]
            };
        }
    }
}

impl<const N: usize, const W: usize> Default for IndexedImage<N,W> {
    fn default() -> Self {
        Self {
            vertical_trim: 0,
            resolution: [W as u8,(N/W) as u8],
            pixels: std::array::from_fn::<_,N,_>(|_| ColorIndex::Empty)
        }
    }
}

impl<const N: usize,const W: usize> IndexedImage<N,W> {
    pub fn new() -> Self {
        // panic if the inputted pixel count is not the same as array size
        // sadly static assertions are not working here
        // debug_assert_eq!(W as usize * H as usize, N);
        IndexedImage {
            vertical_trim: 0,
            resolution: [W as u8,(N/W) as u8],
            pixels: std::array::from_fn::<_,N,_>(|_| ColorIndex::Empty),
        }
    }
    pub fn enumerate_pixels(&self) -> EnumerateIndexedImage<N,W> {
        EnumerateIndexedImage {
            image: self,
            x: 0,
            y: 0,
        }
    }

    pub fn enumerate_pixels_mut(&mut self) -> EnumerateIndexedImageMut<'_, N, W> {
        EnumerateIndexedImageMut {
            width: self.resolution[0],
            x: 0,
            y: 0,
            iter: self.pixels.iter_mut(),
        }
    }

    /// Parses an ASCII art grid (exact height `N / W`, exact row width `W`) into an `IndexedImage`.
    pub fn from_ascii(rows: &[&str], vertical_trim: u8) -> Result<Self, String> {
        let height = N / W;
        if rows.len() != height {
            return Err(format!("expected {height} rows, got {}", rows.len()));
        }
        let mut img = Self::new();
        img.vertical_trim = vertical_trim;
        for (y, row) in rows.iter().enumerate() {
            let chars: Vec<char> = row.chars().collect();
            if chars.len() != W {
                return Err(format!(
                    "row {y}: expected width {W}, got {}",
                    chars.len()
                ));
            }
            for (x, ch) in chars.into_iter().enumerate() {
                let color = ColorIndex::from_char(ch)
                    .ok_or_else(|| format!("row {y} col {x}: unknown color char '{ch}'"))?;
                img[(x, y)] = color;
            }
        }
        Ok(img)
    }

    /// Formats the image as ASCII rows using [`ColorIndex::to_char`].
    pub fn to_ascii(&self) -> Vec<String> {
        let height = N / W;
        (0..height)
            .map(|y| {
                (0..W)
                    .map(|x| self[(x, y)].to_char())
                    .collect::<String>()
            })
            .collect()
    }

    /// Iterative 4-neighbor flood fill starting at `(start_x, start_y)`.
    /// No-op if out of bounds or if the target color already equals `replacement`.
    pub fn flood_fill(&mut self, start_x: usize, start_y: usize, replacement: ColorIndex) {
        let height = N / W;
        if start_x >= W || start_y >= height {
            return;
        }
        let target = self[(start_x, start_y)];
        if target == replacement {
            return;
        }
        let mut stack = vec![(start_x, start_y)];
        while let Some((x, y)) = stack.pop() {
            if self[(x, y)] != target {
                continue;
            }
            self[(x, y)] = replacement;
            if x > 0 && self[(x - 1, y)] == target {
                stack.push((x - 1, y));
            }
            if x + 1 < W && self[(x + 1, y)] == target {
                stack.push((x + 1, y));
            }
            if y > 0 && self[(x, y - 1)] == target {
                stack.push((x, y - 1));
            }
            if y + 1 < height && self[(x, y + 1)] == target {
                stack.push((x, y + 1));
            }
        }
    }
}

impl<const N: usize, const W: usize> Index<(usize, usize)> for IndexedImage<N,W> {
    type Output = ColorIndex;

    fn index(&self, index: (usize, usize)) -> &Self::Output {
        // total pixel count (N) must always be divisible by WIDTH
        debug_assert_eq!(N % W, 0);

        // calculate flat index into the array
        let index = 
            self.resolution[0] as usize // width
            * index.1 // y
            + index.0; // x

        &self.pixels[index]
    }
}

impl<const N: usize, const W: usize> IndexMut<(usize, usize)> for IndexedImage<N,W> {
    fn index_mut(&mut self, index: (usize, usize)) -> &mut ColorIndex {
        // total pixel count (N) must always be divisible by WIDTH
        debug_assert_eq!(N % W, 0);

        // calculate flat index into the array
        let index = 
            self.resolution[0] as usize // width
            * index.1 // y
            + index.0; // x

        &mut self.pixels[index]
    }
}

/// for enumerating pixel contents with ease.
/// Based on the enumerate pixels system of the image crate.
pub struct EnumerateIndexedImage<'a, const N: usize, const W: usize> {
    image: &'a IndexedImage<N,W>,
    x: u8,
    y: u8,
}

impl<'a, const N: usize, const W: usize> Iterator for EnumerateIndexedImage<'a,N,W> {
    type Item = (u8,u8, &'a ColorIndex);

    #[inline(always)]
    fn next(&mut self) -> Option<Self::Item> {
        if self.x >= self.image.resolution[0] {
            self.x = 0;
            self.y += 1;
        }
        let (x, y) = (self.x, self.y);
        self.x += 1;
        
        // calculate flat index into the array
        let index = 
            self.image.resolution[0] as usize // width
            * y as usize
            + x as usize;

        // stop when we run out of pixels
        if index >= N {
            return None;
        }
        
        // info!("enumerating pixel {x} {y}");
        Some((x,y,&self.image[(x as usize, y as usize)]))
    }

    #[inline(always)]
    fn size_hint(&self) -> (usize, Option<usize>) {
        let len = self.image.resolution[0] as usize * self.image.resolution[1] as usize;
        (len, Some(len))
    }
}

pub struct EnumerateIndexedImageMut<'a, const N: usize, const W: usize> {
    width: u8,
    x: u8,
    y: u8,
    iter: std::slice::IterMut<'a, ColorIndex>,
}

impl<'a, const N: usize, const W: usize> Iterator for EnumerateIndexedImageMut<'a, N, W> {
    type Item = (u8, u8, &'a mut ColorIndex);

    #[inline(always)]
    fn next(&mut self) -> Option<Self::Item> {
        let pixel = self.iter.next()?;
        if self.x >= self.width {
            self.x = 0;
            self.y += 1;
        }
        let (x, y) = (self.x, self.y);
        self.x += 1;
        Some((x, y, pixel))
    }

    #[inline(always)]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.iter.size_hint()
    }
}

/// Collection of 16 retro-fantasy palettes (`P0..=P15`, matching the 4-bit palette ID in DNA v2).
pub struct PaletteCollection<T> {
    palettes: [Palette<T>; 16],
}

impl<T> PaletteCollection<T> {
    pub const COUNT: usize = 16;

    pub fn iter(&self) -> std::slice::Iter<'_, Palette<T>> {
        self.palettes.iter()
    }
}

impl Default for PaletteCollection<u8> {
    fn default() -> Self {
        use image::Rgb;
        Self {
            palettes: [
                Palette::new("Classic Hero",  Rgb([0x2C, 0x3E, 0x58]), Rgb([0x5E, 0x43, 0x5A]), [Rgb([0x1D, 0x16, 0x26]), Rgb([0xFA, 0xF3, 0xE0]), Rgb([0xF2, 0xC2, 0x9B]), Rgb([0xD9, 0x4B, 0x43]), Rgb([0x36, 0x55, 0x8F]), Rgb([0x39, 0xD9, 0xA9]), Rgb([0xF0, 0xB4, 0x40])]),
                Palette::new("Dungeon Slate", Rgb([0x26, 0x2A, 0x38]), Rgb([0x4A, 0x38, 0x32]), [Rgb([0x14, 0x18, 0x24]), Rgb([0xE2, 0xEC, 0xF5]), Rgb([0xB8, 0xA9, 0xA3]), Rgb([0x4B, 0x64, 0x88]), Rgb([0x2E, 0x3A, 0x52]), Rgb([0x3C, 0xE6, 0xF5]), Rgb([0xD4, 0x9E, 0x48])]),
                Palette::new("Forest Ranger", Rgb([0x29, 0x3D, 0x38]), Rgb([0x5A, 0x4A, 0x36]), [Rgb([0x1E, 0x1A, 0x14]), Rgb([0xF5, 0xF2, 0xE6]), Rgb([0xDF, 0xB3, 0x92]), Rgb([0x4C, 0x8C, 0x4A]), Rgb([0x35, 0x53, 0x36]), Rgb([0xF2, 0xC9, 0x4C]), Rgb([0xA6, 0x6E, 0x38])]),
                Palette::new("Royal Crimson", Rgb([0x2E, 0x1F, 0x38]), Rgb([0x6B, 0x32, 0x42]), [Rgb([0x1C, 0x10, 0x18]), Rgb([0xFF, 0xF5, 0xF7]), Rgb([0xE6, 0xB8, 0xA2]), Rgb([0xC9, 0x2A, 0x42]), Rgb([0x4A, 0x23, 0x5A]), Rgb([0xFF, 0x6E, 0xC7]), Rgb([0xF4, 0xC4, 0x30])]),
                Palette::new("Cyber Vapor",   Rgb([0x1E, 0x17, 0x40]), Rgb([0x16, 0x4C, 0x6E]), [Rgb([0x12, 0x0B, 0x29]), Rgb([0xF0, 0xFA, 0xFF]), Rgb([0xD2, 0xB7, 0xE5]), Rgb([0xFF, 0x2A, 0x85]), Rgb([0x3B, 0x1D, 0x6E]), Rgb([0x00, 0xF5, 0xFF]), Rgb([0x5B, 0xFF, 0xB0])]),
                Palette::new("Game Boy",      Rgb([0x22, 0x35, 0x2C]), Rgb([0x43, 0x5A, 0x46]), [Rgb([0x0F, 0x38, 0x0F]), Rgb([0xE8, 0xF8, 0xD8]), Rgb([0xA8, 0xC9, 0x56]), Rgb([0x3E, 0x75, 0x3E]), Rgb([0x21, 0x4F, 0x24]), Rgb([0x7C, 0xB8, 0x38]), Rgb([0xC8, 0xE8, 0x78])]),
                Palette::new("Undead Bone",   Rgb([0x28, 0x23, 0x36]), Rgb([0x3A, 0x47, 0x44]), [Rgb([0x1A, 0x10, 0x21]), Rgb([0xEF, 0xEC, 0xE1]), Rgb([0xC8, 0xC4, 0xB4]), Rgb([0x4E, 0x56, 0x69]), Rgb([0x2B, 0x2D, 0x3E]), Rgb([0x9E, 0xFF, 0x3B]), Rgb([0x9C, 0x7A, 0x4C])]),
                Palette::new("Solar Gold",    Rgb([0x36, 0x52, 0x78]), Rgb([0x7A, 0x54, 0x38]), [Rgb([0x29, 0x1A, 0x10]), Rgb([0xFF, 0xFD, 0xF0]), Rgb([0xE8, 0xC1, 0x9A]), Rgb([0xF2, 0xA9, 0x22]), Rgb([0x2B, 0x7B, 0xBB]), Rgb([0x5C, 0xE1, 0xFF]), Rgb([0xC8, 0x5A, 0x17])]),
                Palette::new("Arctic Frost",  Rgb([0x1D, 0x2F, 0x45]), Rgb([0x3A, 0x5A, 0x70]), [Rgb([0x11, 0x1C, 0x2E]), Rgb([0xED, 0xF7, 0xFC]), Rgb([0xC8, 0xDB, 0xE6]), Rgb([0x3E, 0x8B, 0xB0]), Rgb([0x23, 0x47, 0x68]), Rgb([0x5F, 0xF5, 0xE8]), Rgb([0x89, 0xB4, 0xE8])]),
                Palette::new("Ember Forge",   Rgb([0x2B, 0x20, 0x22]), Rgb([0x5E, 0x30, 0x24]), [Rgb([0x1D, 0x15, 0x14]), Rgb([0xF5, 0xEC, 0xE2]), Rgb([0xC9, 0xA7, 0x98]), Rgb([0xC9, 0x48, 0x24]), Rgb([0x42, 0x46, 0x52]), Rgb([0xFF, 0xA7, 0x26]), Rgb([0xE8, 0xC1, 0x70])]),
                Palette::new("Pastel Fairy",  Rgb([0x38, 0x2A, 0x4D]), Rgb([0x63, 0x46, 0x6E]), [Rgb([0x2E, 0x1E, 0x36]), Rgb([0xFF, 0xF7, 0xF2]), Rgb([0xF7, 0xD1, 0xC6]), Rgb([0xF2, 0x8F, 0xB1]), Rgb([0x7B, 0x6F, 0xA8]), Rgb([0x6C, 0xE5, 0xC8]), Rgb([0xF9, 0xDC, 0x7E])]),
                Palette::new("Desert Nomad",  Rgb([0x3E, 0x2B, 0x26]), Rgb([0x75, 0x54, 0x3E]), [Rgb([0x2C, 0x19, 0x14]), Rgb([0xFA, 0xF0, 0xDA]), Rgb([0xDF, 0xB0, 0x84]), Rgb([0xC9, 0x68, 0x3A]), Rgb([0x6B, 0x4B, 0x3B]), Rgb([0x2E, 0xC4, 0xB6]), Rgb([0xE9, 0xC4, 0x6A])]),
                Palette::new("Void Arcane",   Rgb([0x1B, 0x14, 0x2E]), Rgb([0x3D, 0x28, 0x5E]), [Rgb([0x12, 0x0D, 0x1E]), Rgb([0xEA, 0xE2, 0xFA]), Rgb([0xBA, 0xA6, 0xD8]), Rgb([0x6D, 0x3E, 0xC4]), Rgb([0x2C, 0x1F, 0x4A]), Rgb([0xFF, 0xD8, 0x4D]), Rgb([0xC7, 0x6C, 0xF5])]),
                Palette::new("Swamp Witch",   Rgb([0x24, 0x2E, 0x25]), Rgb([0x46, 0x4E, 0x35]), [Rgb([0x1B, 0x1F, 0x16]), Rgb([0xEC, 0xEB, 0xD8]), Rgb([0xB6, 0xBF, 0x95]), Rgb([0x5A, 0x7A, 0x42]), Rgb([0x36, 0x42, 0x2C]), Rgb([0xC6, 0xF0, 0x3A]), Rgb([0xB5, 0x67, 0x3B])]),
                Palette::new("Sakura Blade",  Rgb([0x26, 0x24, 0x3D]), Rgb([0x5C, 0x3B, 0x52]), [Rgb([0x1C, 0x17, 0x24]), Rgb([0xFA, 0xF2, 0xF5]), Rgb([0xF2, 0xC6, 0xCE]), Rgb([0xD6, 0x45, 0x50]), Rgb([0x30, 0x3B, 0x66]), Rgb([0xFF, 0x8F, 0xAB]), Rgb([0xE6, 0xC2, 0x7A])]),
                Palette::new("Vintage Sepia", Rgb([0x33, 0x27, 0x1F]), Rgb([0x5E, 0x4B, 0x3B]), [Rgb([0x26, 0x1A, 0x12]), Rgb([0xF5, 0xEC, 0xD7]), Rgb([0xD9, 0xBA, 0x94]), Rgb([0x8F, 0x56, 0x3B]), Rgb([0x4A, 0x34, 0x26]), Rgb([0x4D, 0xA8, 0x8D]), Rgb([0xC9, 0x8A, 0x4B])]),
            ],
        }
    }
}

impl<T> Index<u8> for PaletteCollection<T> {
    type Output = Palette<T>;

    fn index(&self, index: u8) -> &Self::Output {
        self.palettes.index(index as usize)
    }
}

impl<T> IndexMut<u8> for PaletteCollection<T> {
    fn index_mut(&mut self, index: u8) -> &mut Self::Output {
        self.palettes.index_mut(index as usize)
    }
}

pub struct Palette<T> {
    pub name: &'static str,
    pub bg1: image::Rgb<T>,
    pub bg2: image::Rgb<T>,
    contents: [image::Rgb<T>; 7],
}

impl<T> Palette<T> {
    pub const fn new(
        name: &'static str,
        bg1: image::Rgb<T>,
        bg2: image::Rgb<T>,
        contents: [image::Rgb<T>; 7],
    ) -> Self {
        Self { name, bg1, bg2, contents }
    }

    /// Safe palette lookup returning `None` for `ColorIndex::Empty`.
    pub fn get(&self, index: ColorIndex) -> Option<&image::Rgb<T>> {
        let idx = index as usize;
        if idx == 0 {
            None
        } else {
            self.contents.get(idx - 1)
        }
    }
}

impl<T> Index<ColorIndex> for Palette<T> {
    type Output = image::Rgb<T>;

    /// fails if you try to index EmptyBrush
    fn index(&self, index: ColorIndex) -> &Self::Output {
        &self.contents[index as usize -1]
    }
}

impl Default for Palette<u8> {
    fn default() -> Self {
        use image::Rgb;
        Self::new(
            "Classic Hero",
            Rgb([0x2C, 0x3E, 0x58]),
            Rgb([0x5E, 0x43, 0x5A]),
            [
                Rgb([0x1D, 0x16, 0x26]),
                Rgb([0xFA, 0xF3, 0xE0]),
                Rgb([0xF2, 0xC2, 0x9B]),
                Rgb([0xD9, 0x4B, 0x43]),
                Rgb([0x36, 0x55, 0x8F]),
                Rgb([0x39, 0xD9, 0xA9]),
                Rgb([0xF0, 0xB4, 0x40]),
            ],
        )
    }
}