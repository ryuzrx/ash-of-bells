//! Paints the ruined cathedral once per screen size, as four scrolling layers.
use crate::gfx::*;

pub const ROOM_W: f32 = 2130.;
/// The view shows this slice of a 268-unit tall room.
pub const VIEW_H: f32 = 214.;
pub const TOP: f32 = 44.;
const DEPTH: f32 = 268.;
pub const FLOOR: f32 = 230.;
pub const SHRINE_X: f32 = 130.;
const BAY: f32 = 190.;

pub struct Flame { pub x: f32, pub y: f32, pub r: f32, pub c: C, pub big: bool }
pub struct World { pub far: Img, pub mid: Img, pub main: Img, pub front: Img, pub flames: Vec<Flame>, pub s: f32 }

const FIRE: C = [1.5, 0.78, 0.3];

fn stone(x: f32, y: f32, base: C, bw: f32, bh: f32) -> Px {
    let row = (y / bh).floor();
    let sx = x + if row as i32 & 1 == 0 { 0. } else { bw * 0.5 };
    let col = (sx / bw).floor();
    let (u, v) = (sx - col * bw, y - row * bh);
    let id = hash(col as i32 * 7 + 3, row as i32 * 13);
    let edge = u.min(bw - u).min(v).min(bh - v);
    let grain = fbm(x * 0.35, y * 0.35);
    let stain = fbm(x * 0.03 + 9., y * 0.018);
    let mut k = (0.5 + id * 0.4) * (0.55 + grain * 0.8) * (0.55 + stain * 0.8);
    if edge < 0.9 { k *= 0.22; }
    // Cracks follow the ridge where two noise fields meet.
    let cr = (fbm(x * 0.045 + id * 3., y * 0.06) - 0.5).abs();
    if cr < 0.008 { k *= 0.2; }
    let n = if edge < 2.2 {
        (if u < 2.2 { -0.7 } else if bw - u < 2.2 { 0.7 } else { 0. }, if v < 2.2 { -0.7 } else if bh - v < 2.2 { 0.7 } else { 0. })
    } else { ((grain - 0.5) * 0.9, (noise(x * 0.4 + 40., y * 0.4) - 0.5) * 0.9) };
    px(mul(base, k), n.0, n.1)
}

fn pillar(p: &mut Pen, x: f32, top: f32, bot: f32, r: f32, c: C) {
    p.shape([x - r, top, x + r, bot], |lx, y| {
        let u = ((lx - x) / r).clamp(-1., 1.);
        let flute = ((u.asin() * 7.).cos().abs() * 0.6 + 0.4) * (0.55 + 0.6 * fbm(lx * 0.3, y * 0.12));
        let joint = if (y - top).rem_euclid(34.) < 1.2 { 0.3 } else { 1. };
        Some(px(mul(c, flute * joint), u * 0.95, 0.))
    });
    for (y, h, e) in [(top, 5., 7.), (top + 5., 4., 4.), (top + 9., 3., 6.), (bot - 14., 3., 4.), (bot - 11., 4., 3.), (bot - 7., 7., 7.)] {
        let w = r + e;
        p.shape([x - w, y, x + w, y + h], |lx, ly| {
            let v = (ly - y) / h;
            Some(px(mul(c, 0.7 + 0.5 * hash(lx as i32 / 3, ly as i32)), (lx - x) / w * 0.8, v * 1.6 - 0.8))
        });
    }
    // Carved leaves around the capital.
    for i in -3..=3 {
        let lx = x + i as f32 * r * 0.3;
        p.cap((lx, top + 24.), 1.4, (lx + i as f32 * 1.2, top + 13.), 2.8, mul(c, 1.15));
    }
}

/// Height of a pointed arch at horizontal offset `u` (-1..1).
fn arch(u: f32) -> f32 { let a = u.abs().min(1.); (1. - (a * 0.5 + 0.5).powi(2)).max(0.).sqrt() * 1.155 }

pub fn saint(p: &mut Pen, x: f32, y: f32, k: f32, c: C, headless: bool) {
    p.poly(&[(x - 11. * k, y), (x - 8. * k, y - 34. * k), (x - 9. * k, y - 47. * k), (x + 9. * k, y - 47. * k), (x + 8. * k, y - 34. * k), (x + 11. * k, y)], |lx, ly| {
        let u = (lx - x) / (11. * k);
        let fold = (u * 11. + (ly - y) * 0.03).sin();
        px(mul(c, 0.7 + 0.35 * fold), u * 0.7 + fold * 0.4, -0.1)
    });
    for s in [-1., 1.] {
        p.cap((x + s * 9. * k, y - 44. * k), 3.6 * k, (x + s * 10. * k, y - 31. * k), 3.2 * k, c);
        p.cap((x + s * 10. * k, y - 31. * k), 3. * k, (x + s * 1.2 * k, y - 37. * k), 2.2 * k, mul(c, 1.1));
    }
    p.cap((x, y - 36. * k), 2. * k, (x, y - 43. * k), 1.2 * k, mul(c, 1.3));
    if headless { p.ell((x, y - 48. * k), 4. * k, 2. * k, mul(c, 0.5)); return; }
    p.ell((x, y - 54. * k), 7. * k, 8.5 * k, c);
    p.ell((x, y - 52.5 * k), 4.3 * k, 6. * k, mul(c, 0.14));
    p.ell((x, y - 52. * k), 3. * k, 4.6 * k, mul(c, 0.9));
    for s in [-1., 1.] { p.cap((x + s * 1.4 * k, y - 53. * k), 0.7 * k, (x + s * 1.5 * k, y - 48.5 * k), 0.4 * k, mul(c, 0.08)); }
}

fn candle(p: &mut Pen, x: f32, y: f32, h: f32) {
    p.cap((x, y), 2., (x, y - h), 1.8, [0.85, 0.75, 0.55]);
    p.cap((x + 1.4, y - h + 1.), 0.8, (x + 1.6, y - h * 0.4), 0.7, [0.95, 0.88, 0.7]);
    p.ell((x, y + 0.5), 3.4, 1.4, [0.7, 0.6, 0.45]);
}

impl World {
    pub fn paint(view_w: f32, s: f32, ph: usize) -> World {
        let size = |w: f32| (w * s).ceil() as usize + 2;
        let mut flames = vec![];
        // Farthest: moonlit wall with a rose window and lancets.
        let span = |par: f32| view_w + (ROOM_W - view_w).max(0.) * par + 8.;
        let fw = span(0.15);
        let mut far = Img::new(size(fw), ph);
        {
            let mut p = far.pen(s, 0., -TOP, 1.);
            p.shape([0., 0., fw, DEPTH], |x, y| { let mut q = stone(x, y, [0.2, 0.24, 0.36], 15., 9.); q.e = 0.07; Some(q) });
            let (cx, cy, r) = (fw * 0.5, 104., 54.);
            p.shape([cx - r - 7., cy - r - 7., cx + r + 7., cy + r + 7.], |x, y| {
                let (dx, dy) = (x - cx, y - cy);
                let d = (dx * dx + dy * dy).sqrt();
                if d > r + 7. { return None; }
                if d > r { return Some(Px { c: mul([0.32, 0.36, 0.5], 0.6 + 0.4 * hash(((dy.atan2(dx)) * 14.) as i32, 1)), n: (dx / d, dy / d), e: 0.2, a: true }); }
                let a = dy.atan2(dx) / std::f32::consts::TAU + 0.5;
                let ring = if d < 13. { 0 } else if d < 38. { 1 } else { 2 };
                let n = [1., 12., 24.][ring];
                let seg = (a * n).fract();
                let sid = (a * n) as i32;
                let arc = (seg - 0.5).abs() * 2.;
                let edge = [13., 38., r][ring] - d;
                let width = d * std::f32::consts::TAU / n;
                let lead = (ring > 0 && (1. - arc) * width * 0.5 < 1.3) || edge < 1.6 || (ring > 0 && edge < arc * arc * 7.) || (ring == 0 && ((dx.abs() < 1.) || dy.abs() < 1.));
                if lead { return Some(Px { c: [0.03, 0.03, 0.05], n: (0., 0.), e: 0.1, a: true }); }
                let pal: [C; 6] = [[0.75, 0.07, 0.08], [0.12, 0.2, 0.75], [0.85, 0.5, 0.1], [0.5, 0.06, 0.2], [0.1, 0.4, 0.5], [0.75, 0.12, 0.06]];
                let c = if ring == 0 { [1., 0.72, 0.3] } else { pal[(hash(sid, ring as i32 * 31) * 5.99) as usize] };
                let broken = fbm(x * 0.05 + 3., y * 0.05) < 0.27;
                Some(glow(if broken { [0.09, 0.13, 0.25] } else { mul(c, 0.7 + 0.5 * noise(x * 0.3, y * 0.3)) }, if broken { 0.35 } else { 0.62 }))
            });
            let mut x = 24.;
            while x < fw {
                if (x - cx).abs() > r + 24. {
                    p.shape([x - 13., 44., x + 13., 196.], |lx, y| {
                        let u = (lx - x) / 13.;
                        if y < 44. + 30. * (1. - arch(u)) { return None; }
                        if u.abs() > 0.82 || u.abs() < 0.07 || (y - 44.).rem_euclid(19.) < 1.3 { return Some(px([0.05, 0.06, 0.09], u, 0.)); }
                        let k = 0.55 + 0.7 * noise(lx * 0.12, y * 0.1);
                        Some(glow(mul([0.16, 0.26, 0.5], k * (1.2 - (y - 44.) / 190.)), 0.5))
                    });
                }
                x += 52.;
            }
        }
        // Middle: a second arcade lost in shadow.
        let mw = span(0.5);
        let mut mid = Img::new(size(mw), ph);
        {
            let mut p = mid.pen(s, 0., -TOP, 1.);
            let bay = 118.;
            p.shape([0., 0., mw, DEPTH], |x, y| {
                let u = (x.rem_euclid(bay) - bay * 0.5) / (bay * 0.41);
                let open = u.abs() < 1. && y > 96. - 56. * arch(u);
                let rail = y > 196.;
                if open && !rail { return None; }
                if rail && y < 199. { return Some(px([0.4, 0.42, 0.5], 0., -0.9)); }
                if rail && y < 214. { let b = (x.rem_euclid(9.) - 4.5) / 3.; if b.abs() > 1. { return None; } return Some(px([0.3, 0.32, 0.4], b, 0.)); }
                let mut q = stone(x, y, [0.34, 0.36, 0.46], 17., 10.);
                if u.abs() < 1.1 && y > 90. - 61. * arch(u / 1.1) && !rail { q.c = mul(q.c, 1.5); q.n = (-u, -0.5); }
                Some(q)
            });
            let mut x = 0.;
            while x < mw + bay { pillar(&mut p, x, 86., 198., 8., [0.36, 0.38, 0.48]); x += bay; }
            let mut i = 0;
            let mut x = 59.;
            while x < mw {
                let len = 40. + hash(i, 5) * 60.;
                let mut y = 40.;
                while y < 40. + len { p.cap((x, y), 1.1, (x, y + 2.), 1.1, [0.25, 0.26, 0.32]); y += 4.6; }
                // A hanging iron cage with bones inside.
                if i % 2 == 0 {
                    for k in -2..=2 { p.cap((x, y), 0.8, (x + k as f32 * 4., y + 7.), 0.8, [0.3, 0.3, 0.36]); p.cap((x + k as f32 * 4., y + 7.), 0.8, (x + k as f32 * 4., y + 34.), 0.8, [0.3, 0.3, 0.36]); }
                    p.cap((x - 8., y + 34.), 1.2, (x + 8., y + 34.), 1.2, [0.3, 0.3, 0.36]);
                    p.ell((x + 1., y + 17.), 3.4, 3.8, [0.55, 0.5, 0.42]);
                    p.ell((x + 2.2, y + 17.), 0.9, 1.1, [0.02; 3]);
                    for r in 0..3 { p.cap((x - 3., y + 23. + r as f32 * 3.), 0.6, (x + 4., y + 23.5 + r as f32 * 3.), 0.6, [0.5, 0.45, 0.38]); }
                }
                i += 1;
                x += bay;
            }
        }
        // The walkable room.
        let mut main = Img::new(size(ROOM_W), ph);
        {
            let mut p = main.pen(s, 0., -TOP, 1.);
            let base = [0.56, 0.47, 0.4];
            p.shape([0., 0., ROOM_W, FLOOR], |x, y| {
                let i = (x / BAY).floor();
                let u = (x - i * BAY - BAY * 0.5) / (BAY * 0.36);
                let solid = x < BAY || (i as i32) % 4 == 3 || x > ROOM_W - 40.;
                if !solid && u.abs() < 1. && y > 118. - 84. * arch(u) && y < FLOOR - 26. + 8. * noise(x * 0.09, 2.) { return None; }
                let mut q = stone(x, y, base, 24., 13.);
                if !solid && y < 124. {
                    for (k, m) in [(1.07, 1.7), (1.14, 0.45), (1.2, 1.35)] {
                        if u.abs() < k && y > 118. - 84. * k * arch(u / k) { q.c = mul([base[0] * 0.8, base[1] * 0.8, base[2] * 0.8], m * (0.5 + 0.5 * hash((u * 12.) as i32, (y / 9.) as i32))); q.n = (-u * 0.8, 0.6); break; }
                    }
                }
                if y < 24. { q.c = mul(q.c, y / 24.); }
                Some(q)
            });
            // Saints in niches on the solid bays.
            let mut i = 0;
            while (i as f32) * BAY < ROOM_W {
                let c = i as f32 * BAY + BAY * 0.5;
                if i == 0 || i % 4 == 3 {
                    for (k, off) in [(0, -38.), (1, 38.)] {
                        let x = c + off;
                        p.shape([x - 21., 92., x + 21., 192.], |lx, y| {
                            let u = (lx - x) / 21.;
                            if y < 92. + 30. * (1. - arch(u)) { return None; }
                            if u.abs() > 0.86 { return Some(px([0.62, 0.52, 0.42], -u, 0.)); }
                            Some(px(mul([0.13, 0.11, 0.11], 0.6 + 0.6 * fbm(lx * 0.2, y * 0.2)), -u, 0.))
                        });
                        p.shape([x - 24., 190., x + 24., 197.], |lx, y| Some(px(mul([0.66, 0.56, 0.45], 0.7 + 0.4 * hash(lx as i32, y as i32)), 0., if y < 192. { -0.9 } else { 0.4 })));
                        saint(&mut p, x, 190., 1.12, [0.62, 0.57, 0.5], (i + k) % 3 == 1);
                    }
                }
                i += 1;
            }
            // Pillars, wall torches and torn banners.
            let mut i = 0;
            while i as f32 * BAY <= ROOM_W {
                let x = i as f32 * BAY;
                pillar(&mut p, x, 100., FLOOR, 13., [0.62, 0.53, 0.44]);
                if i > 0 {
                    p.cap((x, 150.), 1.6, (x + 9., 154.), 1.6, [0.2, 0.17, 0.15]);
                    p.poly(&[(x - 7., 137.), (x + 7., 137.), (x + 3., 152.), (x - 3., 152.)], |lx, ly| px(mul([0.32, 0.25, 0.2], 0.7 + 0.5 * ((ly * 1.3).sin() * 0.5 + 0.5)), (lx - x) / 7., -0.2));
                    flames.push(Flame { x, y: 134., r: 125., c: FIRE, big: true });
                }
                if i % 2 == 1 {
                    let (bx, len) = (x + BAY * 0.5, 74. + 20. * hash(i, 77));
                    p.shape([bx - 17., 30., bx + 17., 30. + len + 22.], |lx, y| {
                        let u = (lx - bx) / 17.;
                        let tear = 30. + len + 18. * noise(lx * 0.28, i as f32 * 9.) - 10. * u.abs();
                        if y > tear || fbm(lx * 0.13, y * 0.09 + i as f32) < 0.27 { return None; }
                        let fold = (u * 8. + y * 0.02).sin();
                        let (dx, dy) = (u * 17., y - 76.);
                        // A cracked bell, the room's emblem.
                        let bell = (dy > -13. && dy < 9. && dx.abs() < 5. + (dy + 13.) * 0.12 + ((dy - 2.).max(0.)).powi(2) * 0.09 && (dy + 13.) > dx.abs() * dx.abs() * 0.14) || (dx.hypot(dy - 12.) < 2.6);
                        let crack = (dx - (dy * 0.9).sin() * 1.2).abs() < 0.8 && dy > -4. && dy < 9.;
                        let trim = u.abs() > 0.84;
                        let c = if (bell && !crack) || trim { [0.72, 0.5, 0.2] } else { [0.5, 0.05, 0.06] };
                        Some(px(mul(c, 0.72 + 0.35 * fold), fold * 0.6, 0.))
                    });
                    p.cap((bx - 20., 30.), 1.6, (bx + 20., 30.), 1.6, [0.4, 0.28, 0.14]);
                }
                i += 1;
            }
            // Rubble, skulls and candle clusters along the wall.
            for i in 0..210 {
                let x = hash(i, 900) * ROOM_W;
                let z = 1. + hash(i, 901) * 3.4;
                p.ell((x, FLOOR - z * 0.4), z * 1.3, z, mul([0.5, 0.43, 0.37], 0.6 + 0.6 * hash(i, 902)));
            }
            for i in 0..36 {
                let x = 220. + hash(i, 910) * (ROOM_W - 260.);
                let k = 0.8 + 0.3 * hash(i, 911);
                p.ell((x, FLOOR - 3.6 * k), 4. * k, 3.9 * k, [0.7, 0.63, 0.5]);
                p.ell((x + 2. * k, FLOOR - 1.2 * k), 2.4 * k, 1.6 * k, [0.6, 0.53, 0.42]);
                p.ell((x + 1.6 * k, FLOOR - 3.8 * k), 1.1 * k, 1.2 * k, [0.02; 3]);
                p.cap((x - 5., FLOOR - 0.6), 0.9, (x - 14., FLOOR - 1.6), 0.9, [0.6, 0.54, 0.43]);
            }
            for cx in [300., 520., 700., 985., 1210., 1420., 1590., 1760., 1950., 2075.] {
                for k in 0..7 {
                    let x = cx + (k as f32 - 3.) * 5.2;
                    let h = 5. + 13. * hash(k, cx as i32);
                    candle(&mut p, x, FLOOR - 1., h);
                    flames.push(Flame { x, y: FLOOR - h - 3., r: if k == 3 { 72. } else { 0. }, c: mul(FIRE, 0.62), big: false });
                }
            }
            // The shrine: a kneeling saint holding a bell above an altar.
            let x = SHRINE_X;
            for (y, w, h) in [(FLOOR - 6., 46., 6.), (FLOOR - 12., 38., 6.), (FLOOR - 34., 30., 22.), (FLOOR - 38., 34., 4.)] {
                p.shape([x - w, y, x + w, y + h], |lx, ly| {
                    let v = (ly - y) / h;
                    let carve = if h > 20. { let a = (lx - x).rem_euclid(12.) - 6.; if a.abs() < 4. && v > 0.2 && v < 0.85 { 0.35 } else { 1. } } else { 1. };
                    Some(px(mul([0.68, 0.6, 0.48], carve * (0.6 + 0.6 * fbm(lx * 0.4, ly * 0.4))), (lx - x) / w * 0.5, if v < 0.2 { -0.9 } else { 0.1 }))
                });
            }
            p.shape([x - 13., FLOOR - 39., x + 13., FLOOR - 12.], |lx, ly| {
                let w = (lx * 0.9).sin();
                (ly < FLOOR - 16. + 3. * w).then(|| px(mul([0.52, 0.06, 0.07], 0.8 + 0.3 * w), w * 0.6, 0.))
            });
            saint(&mut p, x, FLOOR - 38., 1., [0.78, 0.7, 0.55], false);
            for a in 0..14 {
                let t = a as f32 / 14. * std::f32::consts::TAU;
                p.cap((x + t.cos() * 12., FLOOR - 92. + t.sin() * 12.), 0.8, (x + t.cos() * 18., FLOOR - 92. + t.sin() * 18.), 0.5, [0.8, 0.6, 0.25]);
            }
            for (k, dx) in [-29., -23., -17., 17., 23., 29.].into_iter().enumerate() {
                let h = 7. + 6. * hash(k as i32, 44);
                candle(&mut p, x + dx, FLOOR - 39., h);
                flames.push(Flame { x: x + dx, y: FLOOR - 41. - h, r: if k % 3 == 1 { 95. } else { 0. }, c: mul(FIRE, 0.75), big: false });
            }
            // Floor slabs, worn at the edge, over packed bones.
            p.shape([0., FLOOR - 2., ROOM_W, DEPTH], |x, y| {
                let d = y - FLOOR;
                if d < 12. {
                    let persp = (x - ROOM_W * 0.5) * (1. - d * 0.004);
                    let id = (persp / 31.).floor() as i32;
                    let seam = persp.rem_euclid(31.) < 1.4 || (d - 5.).abs() < 0.6;
                    let k = (0.6 + 0.45 * hash(id, (d > 5.) as i32)) * (0.55 + 0.75 * fbm(x * 0.25, y * 0.5)) * if seam { 0.2 } else { 1. };
                    return Some(px(mul([0.6, 0.52, 0.45], k), (noise(x * 0.3, y) - 0.5) * 0.7, -0.85));
                }
                if d < 17. { return Some(px(mul([0.5, 0.42, 0.36], 0.45 + 0.6 * hash(x as i32 / 9, 3)), 0., (d - 13.) / 4.)); }
                let mut q = stone(x, y, [0.2, 0.17, 0.16], 27., 12.);
                q.c = mul(q.c, (1. - (d - 17.) / 26.).max(0.15));
                Some(q)
            });
        }
        // Nearest: dark railings and candle stands that slide past.
        let nw = span(1.35);
        let mut front = Img::new(size(nw), ph);
        {
            let mut p = front.pen(s, 0., -TOP, 1.);
            let c = [0.035, 0.03, 0.035];
            let mut i = 0;
            let mut x = 260.;
            while x < nw {
                if i % 2 == 0 {
                    p.cap((x - 60., 252.), 2.2, (x + 60., 252.), 2.2, c);
                    for k in -5..=5 {
                        let bx = x + k as f32 * 11.;
                        p.cap((bx, DEPTH), 1.5, (bx, 240.), 1.3, c);
                        p.poly(&[(bx, 230.), (bx + 3., 238.), (bx, 243.), (bx - 3., 238.)], |_, _| px(c, 0., 0.));
                    }
                } else {
                    p.cap((x, 0.), 1.5, (x + 5., 60.), 1.5, c);
                    for a in 0..18 { let t = a as f32 / 18. * 6.283; p.cap((x + 5. + t.cos() * 34., 68. + t.sin() * 7.), 1.9, (x + 5. + (t + 0.36).cos() * 34., 68. + (t + 0.36).sin() * 7.), 1.9, c); }
                    for k in [-34., -17., 0., 17., 34.] { p.cap((x + 5. + k, 66.), 1.8, (x + 5. + k, 58.), 1.6, c); p.cap((x + 5., 50.), 0.8, (x + 5. + k, 66.), 0.8, c); }
                }
                i += 1;
                x += 330. + 120. * hash(i, 12);
            }
        }
        World { far, mid, main, front, flames, s }
    }

    /// Leaves a lasting blood stain on the room itself.
    pub fn stain(&mut self, x: f32, y: f32, k: f32) {
        let (ix, iy) = ((x * self.s) as i32, ((y - TOP) * self.s) as i32);
        for dx in -1..=1 {
            let (a, b) = (ix + dx, iy);
            if a < 0 || b < 0 || a as usize >= self.main.w || b as usize >= self.main.h { continue; }
            let p = &mut self.main.p[b as usize * self.main.w + a as usize];
            if p.a { p.c = mix(p.c, [0.5, 0.012, 0.02], k); }
        }
    }
}
