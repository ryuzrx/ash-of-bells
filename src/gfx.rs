//! Software renderer: vector shapes -> lit pixels -> best-fitting characters.
//! One terminal cell covers 2x4 pixels, which makes pixels roughly square.
use crate::glyphs::GLYPHS;

pub type V = (f32, f32);
pub type C = [f32; 3];

pub fn mul(c: C, k: f32) -> C { [c[0] * k, c[1] * k, c[2] * k] }
pub fn mix(a: C, b: C, t: f32) -> C { [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t] }
pub fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
pub fn smooth(t: f32) -> f32 { let t = t.clamp(0., 1.); t * t * (3. - 2. * t) }

pub fn hash(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374761393).wrapping_add((y as u32).wrapping_mul(668265263));
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.
}
pub fn noise(x: f32, y: f32) -> f32 {
    let (xi, yi) = (x.floor(), y.floor());
    let (u, v) = (smooth(x - xi), smooth(y - yi));
    let (i, j) = (xi as i32, yi as i32);
    lerp(lerp(hash(i, j), hash(i + 1, j), u), lerp(hash(i, j + 1), hash(i + 1, j + 1), u), v)
}
pub fn fbm(x: f32, y: f32) -> f32 {
    noise(x, y) * 0.55 + noise(x * 2.1, y * 2.1) * 0.3 + noise(x * 4.3, y * 4.3) * 0.15
}

pub fn inside(pts: &[V], x: f32, y: f32) -> bool {
    let mut hit = false;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let (p, q) = (pts[i], pts[j]);
        if (p.1 > y) != (q.1 > y) && x < (q.0 - p.0) * (y - p.1) / (q.1 - p.1) + p.0 { hit = !hit; }
        j = i;
    }
    hit
}

/// Surface colour, surface direction, emitted light and coverage.
#[derive(Clone, Copy)]
pub struct Px { pub c: C, pub n: V, pub e: f32, pub a: bool }
pub const CLEAR: Px = Px { c: [0.; 3], n: (0., 0.), e: 0., a: false };
pub fn px(c: C, nx: f32, ny: f32) -> Px { Px { c, n: (nx, ny), e: 0., a: true } }
pub fn glow(c: C, e: f32) -> Px { Px { c, n: (0., 0.), e, a: true } }

pub struct Img { pub w: usize, pub h: usize, pub p: Vec<Px>, pub bb: [i32; 4] }
impl Img {
    pub fn new(w: usize, h: usize) -> Self { Img { w, h, p: vec![CLEAR; w * h], bb: [i32::MAX, i32::MAX, 0, 0] } }
    pub fn pen(&mut self, s: f32, ox: f32, oy: f32, dir: f32) -> Pen<'_> { Pen { img: self, s, ox, oy, dir } }
}

/// Draws in local units. `dir` of -1 mirrors the drawing to face left.
pub struct Pen<'a> { pub img: &'a mut Img, pub s: f32, pub ox: f32, pub oy: f32, pub dir: f32 }
impl Pen<'_> {
    pub fn shape(&mut self, bb: [f32; 4], mut f: impl FnMut(f32, f32) -> Option<Px>) {
        let (xa, xb) = (self.ox + self.dir * bb[0], self.ox + self.dir * bb[2]);
        let x0 = ((xa.min(xb) * self.s).floor() as i32).max(0);
        let x1 = ((xa.max(xb) * self.s).ceil() as i32 + 1).min(self.img.w as i32);
        let y0 = (((self.oy + bb[1]) * self.s).floor() as i32).max(0);
        let y1 = (((self.oy + bb[3]) * self.s).ceil() as i32 + 1).min(self.img.h as i32);
        if x0 >= x1 || y0 >= y1 { return; }
        let b = &mut self.img.bb;
        *b = [b[0].min(x0), b[1].min(y0), b[2].max(x1), b[3].max(y1)];
        for y in y0..y1 {
            let ly = (y as f32 + 0.5) / self.s - self.oy;
            for x in x0..x1 {
                let lx = ((x as f32 + 0.5) / self.s - self.ox) * self.dir;
                if let Some(mut p) = f(lx, ly) {
                    p.n.0 *= self.dir;
                    self.img.p[y as usize * self.img.w + x as usize] = p;
                }
            }
        }
    }
    /// A limb: a line that tapers from radius `ra` to `rb`.
    pub fn cap(&mut self, a: V, ra: f32, b: V, rb: f32, c: C) { self.cap_px(a, ra, b, rb, px(c, 0., 0.)) }
    pub fn cap_px(&mut self, a: V, ra: f32, b: V, rb: f32, base: Px) {
        let m = 0.6 / self.s;
        let (ra, rb) = (ra.max(m), rb.max(m));
        let r = ra.max(rb);
        let d = (b.0 - a.0, b.1 - a.1);
        let l2 = (d.0 * d.0 + d.1 * d.1).max(1e-6);
        self.shape([a.0.min(b.0) - r, a.1.min(b.1) - r, a.0.max(b.0) + r, a.1.max(b.1) + r], |x, y| {
            let t = (((x - a.0) * d.0 + (y - a.1) * d.1) / l2).clamp(0., 1.);
            let (qx, qy) = (x - a.0 - d.0 * t, y - a.1 - d.1 * t);
            let r = ra + (rb - ra) * t;
            (qx * qx + qy * qy < r * r).then(|| Px { n: (qx / r, qy / r), ..base })
        });
    }
    pub fn ell(&mut self, c: V, rx: f32, ry: f32, col: C) { self.ell_px(c, rx, ry, px(col, 0., 0.)) }
    pub fn ell_px(&mut self, c: V, rx: f32, ry: f32, base: Px) {
        let m = 0.6 / self.s;
        let (rx, ry) = (rx.max(m), ry.max(m));
        self.shape([c.0 - rx, c.1 - ry, c.0 + rx, c.1 + ry], |x, y| {
            let (u, v) = ((x - c.0) / rx, (y - c.1) / ry);
            (u * u + v * v < 1.).then(|| Px { n: (u, v), ..base })
        });
    }
    pub fn poly(&mut self, pts: &[V], mut f: impl FnMut(f32, f32) -> Px) {
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for p in pts { b = [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]; }
        self.shape(b, |x, y| {
            inside(pts, x, y).then(|| f(x, y))
        });
    }
}

#[derive(Clone, Copy)]
pub struct Light { pub x: f32, pub y: f32, pub r: f32, pub c: C }

#[derive(Clone, Copy, PartialEq)]
pub struct Cell { pub ch: char, pub fg: [u8; 3], pub bg: [u8; 3] }
pub const BLANK: Cell = Cell { ch: ' ', fg: [0; 3], bg: [0; 3] };

pub struct Screen {
    pub cols: usize, pub rows: usize, pub w: usize, pub h: usize,
    pub g: Vec<Px>, pub lit: Vec<C>, sens: Vec<f32>,
    pub cells: Vec<Cell>, prev: Vec<Cell>, fresh: bool,
    table: Vec<u8>, tone: Vec<f32>, pub pure: bool,
    /// 0 is full quality. Higher levels send less data to slow terminals.
    pub level: usize,
    /// Palette lookup for terminals limited to 256 colours.
    palette: Option<Vec<u8>>,
    /// Whether the terminal can hold a frame back until it is complete.
    pub sync: bool, out: String,
}

fn build_table() -> Vec<u8> {
    let mut t = vec![0u8; 65536];
    for (k, slot) in t.iter_mut().enumerate() {
        let mut best = f32::MAX;
        for (gi, (_, z)) in GLYPHS.iter().enumerate() {
            let mut d = 0.;
            for (i, zi) in z.iter().enumerate() {
                let q = ((k >> (i * 2)) & 3) as f32 / 3. * 0.92 - zi;
                d += q * q;
            }
            if d < best { best = d; *slot = gi as u8; }
        }
    }
    t
}

impl Screen {
    pub fn new(cols: usize, rows: usize, pure: bool) -> Self {
        let (w, h) = (cols * 2, rows * 4);
        Screen {
            level: 0, palette: None, sync: true,
            cols, rows, w, h, pure, table: build_table(), tone: (0..2048).map(|i| 1. - (-1.9 * i as f32 / 512.).exp()).collect(), fresh: true, out: String::new(),
            g: vec![CLEAR; w * h], lit: vec![[0.; 3]; w * h], sens: vec![0.; w * h],
            cells: vec![BLANK; cols * rows], prev: vec![BLANK; cols * rows],
        }
    }
    pub fn use_256(&mut self) { self.palette = Some(build_palette()); }
    /// The cell as a 256-colour terminal would show it, for saved test frames.
    pub fn shown(&self, c: Cell) -> Cell {
        let Some(p) = &self.palette else { return c };
        let f = |v: [u8; 3]| {
            let n = p[slot(v)] - 16;
            if n >= 216 { [8 + (n - 216) * 10; 3] } else { [n / 36, n / 6 % 6, n % 6].map(|v| if v == 0 { 0 } else { 55 + v * 40 }) }
        };
        Cell { ch: c.ch, fg: f(c.fg), bg: f(c.bg) }
    }
    /// Escape codes for one pair of colours, in this terminal's palette.
    pub fn colours(&self, fg: [u8; 3], bg: [u8; 3]) -> String {
        match self.palette.as_deref() {
            Some(p) => format!("\x1b[38;5;{};48;5;{}m", p[slot(fg)], p[slot(bg)]),
            None => format!("\x1b[38;2;{};{};{};48;2;{};{};{}m", fg[0], fg[1], fg[2], bg[0], bg[1], bg[2]),
        }
    }
    pub fn clear(&mut self) { self.g.fill(CLEAR); self.lit.fill([0.; 3]); self.sens.fill(0.); }

    /// Copies a scrolling background layer. Layers are laid down back to front.
    pub fn layer(&mut self, im: &Img, dx: i32, dy: i32, amb: C, sens: f32) {
        for y in 0..self.h as i32 {
            let sy = y + dy;
            if sy < 0 || sy >= im.h as i32 { continue; }
            let (row, srow) = (y as usize * self.w, sy as usize * im.w);
            let x0 = (-dx).max(0);
            let x1 = (im.w as i32 - dx).min(self.w as i32);
            for x in x0..x1 {
                let p = im.p[srow + (x + dx) as usize];
                if p.a { let i = row + x as usize; self.g[i] = p; self.lit[i] = amb; self.sens[i] = sens; }
            }
        }
    }
    /// Copies a figure with a dark outline so it stands out, then empties the scratch image.
    pub fn sprite(&mut self, im: &mut Img, amb: C, flash: f32) {
        let b = im.bb;
        if b[0] < b[2] {
            let (w, h) = (im.w as i32, im.h as i32);
            let solid = |x: i32, y: i32| x >= 0 && y >= 0 && x < w && y < h && im.p[(y * w + x) as usize].a;
            for y in (b[1] - 2).max(0)..(b[3] + 2).min(h) {
                for x in (b[0] - 3).max(0)..(b[2] + 3).min(w) {
                    let i = (y * w + x) as usize;
                    let mut p = im.p[i];
                    if p.a {
                        if flash > 0. { p.c = mix(p.c, [1., 0.95, 0.85], flash); p.e = p.e.max(flash); }
                        // A bright rim along the top and leading edges separates the figure from the wall.
                        let rim = !solid(x, y - 1) || !solid(x - 1, y) || !solid(x + 1, y);
                        self.g[i] = p; self.lit[i] = if rim { mul(amb, 2.1) } else { amb }; self.sens[i] = 1.25;
                    } else {
                        let near = (1..=3).any(|d| solid(x - d, y) || solid(x + d, y)) || solid(x, y - 1) || solid(x, y + 1) || solid(x, y - 2) || solid(x, y + 2);
                        if near { self.g[i] = px([0.01, 0.008, 0.012], 0., 0.); self.lit[i] = [0.3; 3]; self.sens[i] = 0.; }
                    }
                }
            }
            for y in b[1].max(0)..b[3].min(h) { im.p[(y * w + b[0]) as usize..(y * w + b[2]) as usize].fill(CLEAR); }
        }
        im.bb = [i32::MAX, i32::MAX, 0, 0];
    }
    pub fn dot(&mut self, x: i32, y: i32, c: C, e: f32) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let i = y as usize * self.w + x as usize;
            self.g[i] = Px { c, n: (0., 0.), e, a: true }; self.lit[i] = [0.35; 3]; self.sens[i] = 1.;
        }
    }
    pub fn light(&mut self, l: Light) {
        let (x0, x1) = (((l.x - l.r) as i32).max(0), ((l.x + l.r) as i32).min(self.w as i32));
        let (y0, y1) = (((l.y - l.r) as i32).max(0), ((l.y + l.r) as i32).min(self.h as i32));
        let ir = 1. / (l.r * l.r);
        for y in y0..y1 {
            let dy = l.y - y as f32 - 0.5;
            for x in x0..x1 {
                let dx = l.x - x as f32 - 0.5;
                let q = (dx * dx + dy * dy) * ir;
                if q >= 1. { continue; }
                let i = y as usize * self.w + x as usize;
                let s = self.sens[i];
                if s == 0. { continue; }
                let f = (1. - q) * (1. - q);
                let d = (q.sqrt() * l.r).max(1.);
                let n = self.g[i].n;
                let nl = (0.55 + 0.75 * (n.0 * dx + n.1 * dy) / d).max(0.06);
                let k = f * nl * s;
                let t = &mut self.lit[i];
                t[0] += l.c[0] * k; t[1] += l.c[1] * k; t[2] += l.c[2] * k;
            }
        }
    }
    /// Turns lit pixels into characters. `haze` adds fog or beams at a cell position (0..1, 0..1).
    pub fn to_cells(&mut self, mut haze: impl FnMut(usize, usize) -> C, tint: C, dim: f32) {
        let plain = self.level >= 3;
        for cy in 0..self.rows {
            for cx in 0..self.cols {
                let hz = haze(cx, cy);
                let mut col = [[0f32; 3]; 8];
                let mut lum = [0f32; 8];
                let (mut em, mut mx) = (0f32, 0f32);
                for i in 0..8 {
                    let k = (cy * 4 + i / 2) * self.w + cx * 2 + i % 2;
                    let (p, l) = (&self.g[k], &self.lit[k]);
                    let mut c = [0.; 3];
                    for j in 0..3 {
                        let v = (p.c[j] * (l[j] + p.e * 1.8) + hz[j]) * tint[j] * dim;
                        c[j] = self.tone[((v * 512.) as usize).min(2047)];
                    }
                    em += p.e;
                    lum[i] = c[0] * 0.35 + c[1] * 0.5 + c[2] * 0.15;
                    mx = mx.max(lum[i]).max(c[0] * 0.55);
                    col[i] = c;
                }
                let cell = if mx < 0.012 { BLANK } else if em > 3.2 && !self.pure {
                    let half = |a: usize| {
                        let mut s = [0.; 3];
                        for c in &col[a..a + 4] { for j in 0..3 { s[j] += c[j] * 0.25; } }
                        enc(s)
                    };
                    Cell { ch: '▀', fg: half(0), bg: half(4) }
                } else {
                    let (mut avg, mut wsum, mut mean) = ([0f32; 3], 0f32, [0f32; 3]);
                    let dens = 0.45 + 0.55 * mx.sqrt();
                    let mut key = 0usize;
                    for i in 0..8 {
                        let r = lum[i] / mx;
                        let w = r * r + 0.001;
                        wsum += w;
                        for j in 0..3 { avg[j] += col[i][j] * w; mean[j] += col[i][j] * 0.125; }
                        key |= (((r * r * dens).min(1.) * 3. + 0.5) as usize) << (i * 2);
                    }
                    let ch = GLYPHS[self.table[key] as usize].0;
                    let mut fg = [0.; 3];
                    for j in 0..3 { fg[j] = (avg[j] / wsum * 1.28).min(1.); }
                    Cell { ch, fg: enc(fg), bg: if plain { [0; 3] } else { enc(mul(mean, 0.34)) } }
                };
                self.cells[cy * self.cols + cx] = cell;
            }
        }
        self.settle();
    }
    /// Trades fine colour for speed: shares colours along short runs, then ignores changes too small to see.
    fn settle(&mut self) {
        let run = [1, 1, 1, 1, 3, 6][self.level];
        let tol = [7, 12, 18, 24, 28, 32][self.level];
        if run > 1 {
            for row in self.cells.chunks_mut(self.cols) {
                for part in row.chunks_mut(run) {
                    let (mut sum, mut n) = ([0u32; 3], 0u32);
                    for c in part.iter().filter(|c| c.ch != ' ') {
                        let w = 1 + c.fg.iter().map(|v| *v as u32).sum::<u32>() / 8;
                        for j in 0..3 { sum[j] += c.fg[j] as u32 * w; }
                        n += w;
                    }
                    if n > 0 { for c in part.iter_mut() { c.fg = sum.map(|v| (v / n) as u8); } }
                }
            }
        }
        if self.fresh { return; }
        let near = |a: [u8; 3], b: [u8; 3]| (0..3).all(|j| (a[j] as i32 - b[j] as i32).abs() <= tol);
        for (c, old) in self.cells.iter_mut().zip(&self.prev) {
            if old.ch == c.ch && near(old.fg, c.fg) && near(old.bg, c.bg) { *c = *old; }
        }
    }
    pub fn text(&mut self, x: i32, y: i32, s: &str, fg: [u8; 3]) {
        for (i, ch) in s.chars().enumerate() { self.put(x + i as i32, y, ch, fg, None); }
    }
    pub fn center(&mut self, y: i32, s: &str, fg: [u8; 3]) {
        self.text(self.cols as i32 / 2 - s.chars().count() as i32 / 2, y, s, fg)
    }
    pub fn put(&mut self, x: i32, y: i32, ch: char, fg: [u8; 3], bg: Option<[u8; 3]>) {
        if x < 0 || y < 0 || x as usize >= self.cols || y as usize >= self.rows { return; }
        let c = &mut self.cells[y as usize * self.cols + x as usize];
        let dark = [c.bg[0] / 2, c.bg[1] / 2, c.bg[2] / 2];
        *c = Cell { ch, fg, bg: bg.unwrap_or(dark) };
    }
    /// Escape codes for everything that changed since the last frame.
    pub fn encode(&mut self) -> &str {
        use std::fmt::Write;
        let o = &mut self.out;
        o.clear();
        if self.sync { o.push_str("\x1b[?2026h"); }
        let (mut fg, mut bg): (Option<[u8; 3]>, Option<[u8; 3]>) = (None, None);
        // Neighbours with nearly the same colour share one colour code.
        let merge = [0, 8, 14, 22, 26, 32][self.level];
        let close = |a: Option<[u8; 3]>, b: [u8; 3]| a.is_some_and(|a| (0..3).all(|j| (a[j] as i32 - b[j] as i32).abs() <= merge));
        let pal = self.palette.as_deref();
        let mut at = usize::MAX;
        for i in 0..self.cells.len() {
            let c = self.cells[i];
            if !self.fresh && self.prev[i] == c { continue; }
            if at != i || i % self.cols == 0 { let _ = write!(o, "\x1b[{};{}H", i / self.cols + 1, i % self.cols + 1); }
            if c.ch != ' ' && !close(fg, c.fg) { match pal { Some(p) => { let _ = write!(o, "\x1b[38;5;{}m", p[slot(c.fg)]); } None => { let _ = write!(o, "\x1b[38;2;{};{};{}m", c.fg[0], c.fg[1], c.fg[2]); } } fg = Some(c.fg); }
            if !close(bg, c.bg) { match pal { Some(p) => { let _ = write!(o, "\x1b[48;5;{}m", p[slot(c.bg)]); } None => { let _ = write!(o, "\x1b[48;2;{};{};{}m", c.bg[0], c.bg[1], c.bg[2]); } } bg = Some(c.bg); }
            o.push(c.ch);
            at = i + 1;
        }
        if self.sync { o.push_str("\x1b[?2026l"); }
        self.prev.copy_from_slice(&self.cells);
        self.fresh = false;
        &self.out
    }
}
fn enc(c: C) -> [u8; 3] { [0, 1, 2].map(|j| ((c[j].clamp(0., 1.) * 63.).round() * 255. / 63.) as u8) }

fn slot(c: [u8; 3]) -> usize { (c[0] as usize >> 3) << 10 | (c[1] as usize >> 3) << 5 | c[2] as usize >> 3 }
/// Nearest of the 240 fixed terminal colours for every 15-bit colour.
fn build_palette() -> Vec<u8> {
    let mut pal = vec![];
    for i in 0..216 { pal.push([i / 36, i / 6 % 6, i % 6].map(|v| if v == 0 { 0. } else { 55. + v as f32 * 40. })); }
    for i in 0..24 { pal.push([8. + i as f32 * 10.; 3]); }
    // Compare in a brightened scale, where dark steps look as far apart as they do to the eye.
    let g = |v: f32| (v / 255.).powf(0.6);
    let pal: Vec<C> = pal.into_iter().map(|p| p.map(g)).collect();
    (0..32768usize).map(|k| {
        let c = [k >> 10, k >> 5 & 31, k & 31].map(|v| g(v as f32 * 255. / 31.));
        let d = |p: &C| {
            let (r, gr, b) = (p[0] - c[0], p[1] - c[1], p[2] - c[2]);
            // Losing the hue looks worse than a small change in brightness.
            let hue = (r - gr).powi(2) + (gr - b).powi(2);
            r * r * 0.35 + gr * gr * 0.5 + b * b * 0.2 + hue * 0.35
        };
        let best = (0..240).min_by(|&a, &b| d(&pal[a]).total_cmp(&d(&pal[b]))).unwrap_or(0);
        best as u8 + 16
    }).collect()
}
