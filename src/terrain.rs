//! Terrain of the game (`.ter`): squares of 16 by 16 points, row by row.
//!
//! Version 6 came with 2.0.206. It is version 5 with four more bytes at the end of
//! each square: which layers of the ground it shows in another way.

use std::ops::Range;

use crate::bzn::{Spot, Trouble};

/// The version that 2.0.185 writes itself.
pub const OLD: u32 = 5;
const NEW: u32 = 6;
const HEAD: usize = 16;
/// Points in a row of a square.
const SIDE: usize = 16;
/// The most pixels in a row of a picture.
pub const SIZE: usize = 256;
/// Colours of the dots: what drives, what stands, the edge around them.
const DRIVES: u32 = 0xF0D060;
const STANDS: u32 = 0x00C8C8;
const EDGE: u32 = 0x14120C;

pub fn version(data: &[u8]) -> Option<u32> {
    let head = data.strip_prefix(b"TERR")?;
    Some(u32::from_le_bytes(head.get(..4)?.try_into().ok()?))
}

struct Terrain<'a> {
    data: &'a [u8],
    /// The left near corner in metres, and the size in squares.
    corner: (i32, i32),
    size: (usize, usize),
    /// Each square as version 5 has it.
    squares: Vec<Range<usize>>,
}

/// Pixels as red, green and blue in one number.
#[derive(Clone, PartialEq, Debug)]
pub struct Picture {
    pub w: usize,
    pub h: usize,
    pub pixels: Vec<u32>,
}

impl<'a> Terrain<'a> {
    fn read(data: &'a [u8]) -> Option<Terrain<'a>> {
        let version = version(data).filter(|v| [OLD, NEW].contains(v))?;
        let side = |n: usize| Some(i16::from_le_bytes(data.get(n..n + 2)?.try_into().ok()?) as i32);
        let (left, near, right, far) = (side(8)?, side(10)?, side(12)?, side(14)?);
        let size = (usize::try_from((right - left) >> 4).ok()?, usize::try_from((far - near) >> 4).ok()?);
        let mut squares = Vec::new();
        let mut at = HEAD;
        for _ in 0..size.0 * size.1 {
            // A bit for each part: whether every point has a value or all have the same.
            let parts = *data.get(at)?;
            let part = |n: usize, one: usize| if parts >> n & 1 == 1 { one * SIDE * SIDE } else { one };
            let len = 1 + part(0, 4) + part(1, 3) + (2..6).map(|n| part(n, 1)).sum::<usize>() + 4;
            squares.push(at..at + len);
            at += len + if version == NEW { 4 } else { 0 };
        }
        (at == data.len()).then_some(Terrain { data, corner: (left, near), size, squares })
    }

    /// The height of a point in the whole terrain, and its colour.
    fn point(&self, x: usize, z: usize) -> (f32, [u8; 3]) {
        let square = &self.data[self.squares[z / SIDE * self.size.0 + x / SIDE].clone()];
        let n = z % SIDE * SIDE + x % SIDE;
        let (heights, colours) = (square[0] & 1 == 1, square[0] & 2 == 2);
        let at = if heights { 1 + n * 4 } else { 1 };
        let height = f32::from_le_bytes(square[at..at + 4].try_into().unwrap_or_default());
        let at = 1 + if heights { 4 * SIDE * SIDE } else { 4 } + if colours { n * 3 } else { 0 };
        (height, [square[at], square[at + 1], square[at + 2]])
    }
}

/// The same terrain as 2.0.185 would have written it.
pub fn convert(data: &[u8]) -> Result<Vec<u8>, Trouble> {
    let terrain = Terrain::read(data).ok_or(Trouble::Terrain)?;
    let mut out = Vec::with_capacity(data.len());
    out.extend(b"TERR");
    out.extend(OLD.to_le_bytes());
    out.extend(&data[8..HEAD]);
    terrain.squares.iter().for_each(|s| out.extend(&data[s.clone()]));
    Ok(out)
}

/// The terrain from above with the light from the north west, and what stands on it.
pub fn picture(data: &[u8], spots: &[Spot]) -> Option<Picture> {
    let t = Terrain::read(data)?;
    let (wide, long) = (t.size.0 * SIDE, t.size.1 * SIDE);
    // Points of the terrain in a row of a pixel. There is a metre between two points.
    let step = wide.max(long).div_ceil(SIZE).max(1);
    let (w, h) = (wide / step, long / step);
    let mut points = Vec::with_capacity(w * h);
    for (z, x) in (0..h).rev().flat_map(|z| (0..w).map(move |x| (z, x))) {
        let (mut height, mut colour) = (0.0, [0.0; 3]);
        for (dx, dz) in (0..step * step).map(|n| (n % step, n / step)) {
            let (y, c) = t.point(x * step + dx, z * step + dz);
            height += y;
            (0..3).for_each(|i| colour[i] += c[i] as f32);
        }
        let all = (step * step) as f32;
        points.push((height / all, colour.map(|c| c / all)));
    }
    let shade = |(n, (height, colour)): (usize, &(f32, [f32; 3]))| {
        let from = |n: Option<usize>| n.map_or(*height, |n| points[n].0);
        let (left, above) = (from((n % w > 0).then(|| n - 1)), from(n.checked_sub(w)));
        let slope = (2.0 * height - left - above) / step as f32;
        // Steep slopes come near to the limits and never reach them.
        let light = 0.72 + 0.55 * slope / (1.0 + slope.abs());
        let [r, g, b] = colour.map(|c| (c * light).clamp(0.0, 255.0) as u32);
        r << 16 | g << 8 | b
    };
    let mut picture = Picture { w, h, pixels: points.iter().enumerate().map(shade).collect() };
    for s in spots {
        let at = |n: f32, corner: i32| ((n - corner as f32) / step as f32) as i32;
        let (x, y) = (at(s.x, t.corner.0), h as i32 - 1 - at(s.z, t.corner.1));
        picture.dot(x, y, if s.drives { DRIVES } else { STANDS });
    }
    Some(picture)
}

impl Picture {
    /// Three by three pixels with a dark edge, which does not cover other dots.
    fn dot(&mut self, x: i32, y: i32, colour: u32) {
        for (dx, dy) in (0..25).map(|n| (n % 5 - 2, n / 5 - 2)) {
            let (x, y) = (x + dx, y + dy);
            if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
                continue;
            }
            let at = &mut self.pixels[y as usize * self.w + x as usize];
            if dx.abs() < 2 && dy.abs() < 2 {
                *at = colour;
            } else if ![DRIVES, STANDS].contains(at) {
                *at = EDGE;
            }
        }
    }
}
