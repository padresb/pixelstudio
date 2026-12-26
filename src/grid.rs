//! Square icon editor. A cell stores opaque ARGB or zero for transparency.
use std::collections::VecDeque;
use std::fmt::Write;

const HISTORY: usize = 32;
const INK: u32 = 0xff00_0000;

#[derive(Debug, Clone)]
pub struct Grid {
    pub size: usize,
    pub mirror_x: bool,
    pub mirror_y: bool,
    pub mono: bool,
    pixels: Vec<u32>,
    before: Option<Vec<u32>>,
    history: VecDeque<Vec<u32>>,
}

impl Grid {
    pub fn new(size: usize) -> Self {
        let size = match size { 9 | 16 | 32 => size, _ => 16 };
        Self {
            size, mirror_x: false, mirror_y: false, mono: false,
            pixels: vec![0; size * size], before: None, history: VecDeque::new(),
        }
    }

    // A held touch copies at most one canvas, never the undo queue.
    pub fn draft(&self) -> Self {
        Self { pixels: self.pixels.clone(), size: self.size, mono: self.mono,
            mirror_x: self.mirror_x, mirror_y: self.mirror_y, before: None,
            history: VecDeque::new() }
    }

    fn displayed(&self, value: u32) -> u32 {
        if value == 0 { 0 } else if self.mono { INK } else { INK | value }
    }

    pub fn get(&self, x: usize, y: usize) -> u32 {
        if x >= self.size || y >= self.size { return 0; }
        self.displayed(self.pixels[y * self.size + x])
    }

    pub fn is_empty(&self) -> bool {
        self.pixels.iter().all(|&c| c == 0)
    }

    pub fn begin_stroke(&mut self) {
        self.end_stroke();
        self.before = Some(self.pixels.clone());
    }

    pub fn end_stroke(&mut self) -> bool {
        let Some(old) = self.before.take() else { return false };
        if old == self.pixels { return false; }
        if self.history.len() == HISTORY {
            self.history.pop_front();
        }
        self.history.push_back(old);
        true
    }

    pub fn cancel_stroke(&mut self) -> bool {
        let Some(old) = self.before.take() else { return false };
        let changed = old != self.pixels;
        self.pixels = old;
        changed
    }

    pub fn can_undo(&self) -> bool {
        !self.history.is_empty() || self.before.as_ref().is_some_and(|old| old != &self.pixels)
    }

    pub fn undo(&mut self) -> bool {
        if self.cancel_stroke() { return true; }
        let Some(old) = self.history.pop_back() else { return false };
        self.pixels = old;
        true
    }

    // A discrete tap is its own undo item. All segments between begin and end
    // share the original snapshot, including mirror copies.
    fn edit(&mut self, apply: impl FnOnce(&mut Self) -> bool) -> bool {
        let single = self.before.is_none();
        if single { self.begin_stroke(); }
        let changed = apply(self);
        if single { self.end_stroke(); }
        changed
    }

    pub fn clear(&mut self) -> bool {
        self.edit(|g| {
            let changed = !g.is_empty();
            g.pixels.fill(0);
            changed
        })
    }

    fn copies(&self, x: usize, y: usize) -> [usize; 4] {
        let mx = if self.mirror_x { self.size - 1 - x } else { x };
        let my = if self.mirror_y { self.size - 1 - y } else { y };
        [y * self.size + x, y * self.size + mx, my * self.size + x, my * self.size + mx]
    }

    pub fn paint(&mut self, x: usize, y: usize, color: u32) -> bool {
        self.line(x, y, x, y, color)
    }

    /// Bresenham interpolation keeps fast strokes continuous between touch events.
    pub fn line(&mut self, x0: usize, y0: usize, x1: usize, y1: usize, color: u32) -> bool {
        if x0.max(y0).max(x1).max(y1) >= self.size { return false; }
        let color = self.displayed(color);
        self.edit(|g| {
            let (mut x, mut y) = (x0 as i32, y0 as i32);
            let (end_x, end_y) = (x1 as i32, y1 as i32);
            let (dx, dy) = ((end_x - x).abs(), -(end_y - y).abs());
            let (sx, sy) = ((end_x - x).signum(), (end_y - y).signum());
            let mut error = dx + dy;
            let mut changed = false;
            loop {
                for i in g.copies(x as usize, y as usize) {
                    if g.displayed(g.pixels[i]) != color {
                        g.pixels[i] = color;
                        changed = true;
                    }
                }
                if x == end_x && y == end_y { break; }
                let twice = 2 * error;
                if twice >= dy { error += dy; x += sx; }
                if twice <= dx { error += dx; y += sy; }
            }
            changed
        })
    }

    /// Mirror the starting cell. Each region respects its own four-connected boundary.
    pub fn fill(&mut self, x: usize, y: usize, color: u32) -> bool {
        if x >= self.size || y >= self.size { return false; }
        let n = self.size;
        let color = self.displayed(color);
        self.edit(|g| {
            let mut stack = Vec::new();
            let mut changed = false;
            for seed in g.copies(x, y) {
                let target = g.displayed(g.pixels[seed]);
                if target == color { continue; }
                changed = true;
                g.pixels[seed] = color;
                stack.push(seed);
                while let Some(i) = stack.pop() {
                    let mut visit = |j: usize| {
                        if g.displayed(g.pixels[j]) == target {
                            g.pixels[j] = color;
                            stack.push(j);
                        }
                    };
                    if i % n > 0 { visit(i - 1); }
                    if i % n + 1 < n { visit(i + 1); }
                    if i >= n { visit(i - n); }
                    if i + n < n * n { visit(i + n); }
                }
            }
            changed
        })
    }

    /// Center in a square starting at (x, y), drawing one device pixel per inked cell.
    pub fn preview(&self, x: i32, y: i32, side: i32, mut draw: impl FnMut(i32, i32, u32)) {
        if side <= 0 { return; }
        let offset = (side - self.size as i32).div_euclid(2);
        for (i, &color) in self.pixels.iter().enumerate() {
            if color == 0 { continue; }
            let u = offset + (i % self.size) as i32;
            let v = offset + (i / self.size) as i32;
            if (0..side).contains(&u) && (0..side).contains(&v) {
                draw(x + u, y + v, self.displayed(color));
            }
        }
    }

    /// PXS1, side, flags, (run length u16, ARGB u32) runs, then CRC32.
    /// Fall back to literal pixels if compression would expand a detailed sprite.
    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = b"PXS1".to_vec();
        bytes.push(self.size as u8);
        bytes.push(self.mirror_x as u8 | (self.mirror_y as u8) << 1 | (self.mono as u8) << 2);
        let mut i = 0;
        while i < self.pixels.len() {
            let start = i;
            let c = self.pixels[i];
            while i < self.pixels.len() && self.pixels[i] == c { i += 1; }
            bytes.extend_from_slice(&((i - start) as u16).to_be_bytes());
            bytes.extend_from_slice(&c.to_be_bytes());
        }
        if bytes.len() > 6 + self.pixels.len() * 4 {
            bytes.truncate(6);
            bytes[5] |= 8;
            for c in &self.pixels { bytes.extend_from_slice(&c.to_be_bytes()); }
        }
        bytes.extend_from_slice(&crc32(&bytes).to_be_bytes());
        bytes
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < 10 || bytes.len() > 4106 || !bytes.starts_with(b"PXS1") { return None; }
        let (body, check) = bytes.split_at(bytes.len() - 4);
        if check != crc32(body).to_be_bytes() { return None; }
        let (size, flags) = (body[4] as usize, body[5]);
        if !matches!(size, 9 | 16 | 32) || flags & !15 != 0 { return None; }
        let mut g = Self::new(size);
        g.mirror_x = flags & 1 != 0;
        g.mirror_y = flags & 2 != 0;
        g.mono = flags & 4 != 0;
        let mut rest = &body[6..];
        let mut i = 0;
        while !rest.is_empty() {
            let count = if flags & 8 == 0 {
                let (len, next) = rest.split_first_chunk::<2>()?;
                rest = next;
                u16::from_be_bytes(*len) as usize
            } else { 1 };
            let (pixel, next) = rest.split_first_chunk::<4>()?;
            let c = u32::from_be_bytes(*pixel);
            if count == 0 || (c != 0 && c >> 24 != 255) { return None; }
            g.pixels.get_mut(i..i + count)?.fill(c);
            rest = next;
            i += count;
        }
        (i == g.pixels.len()).then_some(g)
    }

    pub fn rust(&self) -> String {
        let mut text = format!("// Bit 0 is the left edge. Set bits are opaque.\npub const SPRITE: [u32; {}] = [\n", self.size);
        let width = self.size.div_ceil(4);
        for row in self.pixels.chunks_exact(self.size) {
            let mask = row.iter().enumerate().fold(0u32, |bits, (x, &c)| bits | (((c != 0) as u32) << x));
            writeln!(text, "    0x{mask:0width$X},").unwrap();
        }
        text.push_str("];\n");
        text
    }

    pub fn ppm(&self, background: u32) -> Vec<u8> {
        let mut bytes = format!("P6\n{} {}\n255\n", self.size, self.size).into_bytes();
        for &c in &self.pixels {
            let rgb = if c == 0 { background } else { self.displayed(c) };
            bytes.extend_from_slice(&rgb.to_be_bytes()[1..]);
        }
        bytes
    }

    pub fn png(&self) -> Vec<u8> {
        let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
        let dim = (self.size as u32).to_be_bytes();
        let mut ihdr = [0u8; 13];
        ihdr[..4].copy_from_slice(&dim);
        ihdr[4..8].copy_from_slice(&dim);
        ihdr[8..10].copy_from_slice(&[8, 6]); // RGBA8
        chunk(&mut bytes, b"IHDR", &ihdr);
        // One uncompressed DEFLATE block suffices even for 32x32 RGBA.
        let len = (self.size * (1 + 4 * self.size)) as u16;
        let mut z = vec![0x78, 0x01, 0x01];
        z.extend_from_slice(&len.to_le_bytes());
        z.extend_from_slice(&(!len).to_le_bytes());
        for row in self.pixels.chunks_exact(self.size) {
            z.push(0); // PNG filter None
            for &c in row {
                let [a, r, g, b] = self.displayed(c).to_be_bytes();
                z.extend_from_slice(&[r, g, b, a]);
            }
        }
        let (mut a, mut b) = (1u32, 0u32);
        for &byte in &z[7..] {
            a = (a + u32::from(byte)) % 65521;
            b = (b + a) % 65521;
        }
        z.extend_from_slice(&((b << 16) | a).to_be_bytes());
        chunk(&mut bytes, b"IDAT", &z);
        chunk(&mut bytes, b"IEND", &[]);
        bytes
    }
}

fn chunk(bytes: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    bytes.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = bytes.len();
    bytes.extend_from_slice(kind);
    bytes.extend_from_slice(data);
    bytes.extend_from_slice(&crc32(&bytes[start..]).to_be_bytes());
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut c = !0u32;
    for &byte in bytes {
        c ^= u32::from(byte);
        for _ in 0..8 {
            c = if c & 1 == 1 { (c >> 1) ^ 0xedb88320 } else { c >> 1 };
        }
    }
    !c
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: u32 = 0xffff_3300;
    const BLUE: u32 = 0xff00_55cc;

    #[test]
    fn flood_stays_inside_four_connected_regions() {
        for n in [9, 16, 32] {
            let mut g = Grid::new(n);
            assert!(!g.fill(n, 0, RED));
            assert!(!g.paint(0, usize::MAX, RED));
            assert!(!g.can_undo());
            // A diagonal separates the two halves even at the corners.
            g.line(n - 1, n - 1, 0, 0, BLUE);
            assert!(g.fill(n - 1, 0, RED));
            assert!(!g.fill(n - 1, 0, RED));
            for y in 0..n {
                for x in 0..n {
                    let expected = if x == y { BLUE } else if x > y { RED } else { 0 };
                    assert_eq!(g.get(x, y), expected);
                }
            }
            assert!(g.undo());
            assert_eq!(g.get(n - 1, 0), 0);
            assert_eq!(g.get(0, 0), BLUE);
        }
    }

    #[test]
    fn mirrored_marks_and_fills_respect_axes_and_barriers() {
        let mut g = Grid::new(9);
        g.mirror_x = true;
        g.paint(0, 2, BLUE);
        assert_eq!(g.get(8, 2), BLUE);
        assert_eq!(g.get(0, 6), 0);
        g.mirror_y = true;
        g.paint(0, 2, 0);
        assert!(g.is_empty());
        g.line(4, 0, 4, 4, BLUE);
        g.line(0, 4, 4, 4, BLUE);
        g.fill(0, 0, RED);
        for y in 0..9 {
            for x in 0..9 {
                assert_eq!(g.get(x, y), if x == 4 || y == 4 { BLUE } else { RED });
            }
        }
        assert!(g.undo());
        assert_eq!(g.pixels.iter().filter(|&&p| p == BLUE).count(), 17);
        assert!(!g.pixels.contains(&RED));
    }

    #[test]
    fn a_drag_is_one_undo_item_and_cancellation_restores_the_original() {
        let mut g = Grid::new(16);
        g.paint(5, 5, BLUE);
        g.begin_stroke();
        g.line(0, 1, 15, 1, RED);
        g.line(15, 1, 15, 15, RED);
        assert!(g.end_stroke());
        let saved = g.pixels.clone();
        g.begin_stroke();
        g.clear();
        assert!(g.cancel_stroke());
        assert_eq!(g.pixels, saved);
        assert!(g.undo());
        assert_eq!(g.get(15, 1), 0);
        assert_eq!(g.get(5, 5), BLUE);
        assert!(g.undo() && g.is_empty() && !g.can_undo());
    }

    #[test]
    fn mono_display_and_preview_are_non_destructive() {
        let mut g = Grid::new(9);
        g.paint(0, 0, RED);
        g.paint(8, 8, BLUE);
        g.mono = true;
        let mut placed = Vec::new();
        g.preview(20, 40, 15, |x, y, c| placed.push((x, y, c)));
        assert_eq!(placed, [(23, 43, INK), (31, 51, INK)]);
        g.preview(0, 0, 4, |_, _, _| panic!("outside the preview"));
        assert!(!g.paint(0, 0, INK));
        g.mono = false;
        assert_eq!((g.get(0, 0), g.get(8, 8)), (RED, BLUE));
    }

    #[test]
    fn saved_grid_round_trips_compressed_and_literal_data() {
        let mut g = Grid::new(32);
        g.fill(0, 0, RED);
        g.mirror_y = true;
        g.mono = true;
        let packed = g.encode();
        assert!(packed.len() < 32);
        let saved = Grid::decode(&packed).unwrap();
        assert_eq!(saved.pixels, g.pixels);
        assert!(saved.mirror_y && saved.mono && !saved.mirror_x);
        assert!(!saved.can_undo());
        for (i, c) in g.pixels.iter_mut().enumerate() { *c = INK | i as u32; }
        let mut raw = g.encode();
        assert_eq!(raw.len(), 4106);
        assert_eq!(Grid::decode(&raw).unwrap().pixels, g.pixels);
        raw[100] ^= 1;
        assert!(Grid::decode(&raw).is_none());
        for n in 0..packed.len() { assert!(Grid::decode(&packed[..n]).is_none()); }
    }

    #[test]
    fn exported_rust_rows_recover_every_opaque_cell_including_bit_31() {
        for n in [9, 16, 32] {
            let mut g = Grid::new(n);
            g.line(0, n - 1, n - 1, 0, BLUE);
            g.paint(2, 1, RED);
            let rows: Vec<_> = g.rust().lines().filter_map(|line| {
                let hex = line.trim().strip_prefix("0x")?.strip_suffix(',')?;
                Some(u32::from_str_radix(hex, 16).unwrap())
            }).collect();
            assert_eq!(rows.len(), n);
            for (y, row) in rows.iter().enumerate() {
                for x in 0..n {
                    assert_eq!(row & (1 << x) != 0, g.get(x, y) != 0);
                }
            }
        }
    }

    #[test]
    fn portable_images_use_rgba_or_composite_onto_the_chosen_background() {
        assert_eq!(crc32(b"123456789"), 0xcbf43926);
        let mut g = Grid::new(9);
        g.paint(1, 0, RED);
        let png = g.png();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&png[16..26], &[0, 0, 0, 9, 0, 0, 0, 9, 8, 6]);
        assert_eq!(&png[37..41], b"IDAT");
        let len = u16::from_le_bytes([png[44], png[45]]);
        assert_eq!(len, 9 * (1 + 9 * 4));
        assert_eq!(&png[46..48], &(!len).to_le_bytes());
        assert_eq!(&png[48..57], &[0, 0, 0, 0, 0, 255, 51, 0, 255]);
        assert_eq!(&png[png.len() - 8..], b"IEND\xaeB`\x82");
        let ppm = g.ppm(BLUE);
        assert!(ppm.starts_with(b"P6\n9 9\n255\n\x00\x55\xcc\xff\x33\x00"));
        assert_eq!(ppm.len(), 11 + 9 * 9 * 3);
    }
}
