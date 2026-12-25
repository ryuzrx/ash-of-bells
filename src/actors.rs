//! Jointed figures. A pose is a few numbers; everything else is worked out from it.
use crate::gfx::*;

/// hip x, hip y, lean, head tilt, hand x, hand y, sword angle, off-hand x, off-hand y, front foot x, y, back foot x, y
pub type Pose = [f32; 13];

/// Finds the elbow or knee between two ends.
fn joint(a: V, b: V, l1: f32, l2: f32, bend: f32) -> (V, V) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let full = (dx * dx + dy * dy).sqrt().max(0.01);
    let d = full.clamp((l1 - l2).abs() + 0.1, l1 + l2 - 0.05);
    let (ux, uy) = (dx / full, dy / full);
    let k = (l1 * l1 - l2 * l2 + d * d) / (2. * d);
    let h = (l1 * l1 - k * k).max(0.).sqrt() * bend;
    ((a.0 + ux * k - uy * h, a.1 + uy * k + ux * h), (a.0 + ux * d, a.1 + uy * d))
}

pub const IDLE: Pose = [0., -35., 0.06, 0.05, 11., 17., 0.95, 3., 15., 8., 0., -8., 0.];

pub fn keys(t: f32, k: &[(f32, Pose)]) -> Pose {
    if t <= k[0].0 { return k[0].1; }
    for w in k.windows(2) {
        if t < w[1].0 {
            let u = smooth((t - w[0].0) / (w[1].0 - w[0].0));
            return blend(&w[0].1, &w[1].1, u);
        }
    }
    k[k.len() - 1].1
}
pub fn blend(a: &Pose, b: &Pose, u: f32) -> Pose { std::array::from_fn(|i| lerp(a[i], b[i], u)) }

pub fn idle(t: f32) -> Pose {
    let b = (t * 0.045).sin();
    let mut p = IDLE;
    p[1] += b * 0.9; p[5] += b * 0.8; p[6] += b * 0.02; p[3] += b * 0.02;
    p
}
pub fn run(ph: f32) -> Pose {
    // A foot slides back while planted and lifts while it swings forward.
    let foot = |a: f32| (a.cos() * 17., (a.sin() * 11.).min(0.));
    let (f, b) = (foot(ph), foot(ph + std::f32::consts::PI));
    [2., -33. + (ph * 2.).sin() * 1.8, 0.36, -0.12, 3. - ph.cos() * 7., 16., 2.75 + ph.sin() * 0.1, 5. + ph.cos() * 11., 12., f.0 + 2., f.1, b.0 + 2., b.1]
}
pub fn air(vy: f32) -> Pose {
    let up: Pose = [1., -37., 0.16, 0.1, 9., 12., 2.6, 10., 4., 9., -15., -6., -5.];
    let down: Pose = [0., -37., -0.06, -0.15, 12., 2., 2.2, -8., 0., 7., -7., -10., -12.];
    blend(&up, &down, smooth(vy / 7. + 0.5))
}

pub struct Tips { pub hilt: V, pub tip: V, pub neck: V, pub head: V }

pub fn hero_tips(q: &Pose) -> Tips {
    let hip = (q[0], q[1]);
    let sh = (hip.0 + q[2].sin() * 23., hip.1 - q[2].cos() * 23.);
    let (_, hand) = joint((sh.0 + 1., sh.1 + 2.), (sh.0 + q[4], sh.1 + q[5]), 12., 12.5, 1.);
    let (s, c) = q[6].sin_cos();
    Tips { hilt: hand, tip: (hand.0 + c * 43., hand.1 + s * 43.), neck: sh, head: (sh.0 + (q[2] + q[3]).sin() * 9.5, sh.1 - (q[2] + q[3]).cos() * 9.5) }
}

/// The hero: a hooded wanderer with a cracked porcelain mask and an ember inside it.
/// `cape` holds points in the same local units, already mirrored to face right.
pub fn hero(p: &mut Pen, q: &Pose, cape: &[V], ember: f32) {
    let steel = [0.6, 0.63, 0.7];
    let cloth = [0.2, 0.17, 0.2];
    let leather = [0.36, 0.22, 0.14];
    let red = [0.72, 0.05, 0.07];
    let tips = hero_tips(q);
    let hip = (q[0], q[1]);
    let sh = tips.neck;
    // Cape, widening toward torn ends.
    for i in (0..cape.len() - 1).rev() {
        let u = i as f32 / cape.len() as f32;
        let (a, b) = (cape[i], cape[i + 1]);
        let w = |u: f32| 3.2 + u * 6.;
        let k = 0.55 + 0.45 * ((i * 2) as f32).sin().abs();
        p.cap(a, w(u), b, w(u + 0.1) * if i + 2 == cape.len() { 0.4 } else { 1. }, mul(red, k * (1. - u * 0.35)));
    }
    let leg = |p: &mut Pen, foot: V, k: f32, off: f32| {
        let h = (hip.0 + off, hip.1);
        let (kn, ft) = joint(h, (foot.0, foot.1 - 4.), 17., 17.5, -1.);
        p.cap(h, 5.2, kn, 4., mul(cloth, k * 1.3));
        p.cap(kn, 3.7, ft, 2.9, mul(leather, k));
        p.ell(kn, 3.9, 4.2, mul(steel, k * 0.9));
        p.cap((kn.0 * 0.6 + ft.0 * 0.4 + 1., kn.1 * 0.6 + ft.1 * 0.4), 2.7, (ft.0 + 1., ft.1), 2.5, mul(steel, k * 0.7));
        p.cap((ft.0 - 1.5, ft.1 + 1.5), 2.9, (ft.0 + 6.5, ft.1 + 2.8), 1.9, mul(leather, k * 1.1));
    };
    // Far arm.
    let s2 = (sh.0 - 2., sh.1 + 3.);
    let (el, ha) = joint(s2, (sh.0 + q[7], sh.1 + q[8]), 12., 12., 1.);
    p.cap(s2, 3.6, el, 3., mul(cloth, 0.9));
    p.cap(el, 3., ha, 2.5, mul(steel, 0.45));
    p.ell(ha, 2.6, 2.6, mul(leather, 0.8));
    leg(p, (q[11], q[12]), 0.6, -2.);
    leg(p, (q[9], q[10]), 1., 2.);
    // Coat skirt follows the feet.
    let sway = (q[9] + q[11]) * 0.22;
    let (fx, bx) = (q[9].max(q[11]) * 0.45, q[9].min(q[11]) * 0.62);
    let (hx, hy) = hip;
    p.poly(&[(hx - 7., hy - 5.), (hx + 7., hy - 5.), (hx + 8. + fx, hy + 13.), (hx + 4. + sway, hy + 17.), (hx + 1. + sway, hy + 12.), (hx - 5. + sway, hy + 20.), (hx - 9. + bx, hy + 16.)], |x, y| {
        let f = (x * 0.95 + y * 0.2).sin();
        px(mul([0.27, 0.2, 0.22], 0.8 + 0.45 * f), f * 0.7, -0.1)
    });
    // Torso: layered plates over cloth.
    let (dx, dy) = (sh.0 - hx, sh.1 - hy);
    let at = |t: f32| (hx + dx * t, hy + dy * t);
    p.cap(at(0.), 7., at(0.85), 8.6, cloth);
    for (t, r, k) in [(0.36, 7.3, 0.6), (0.58, 8., 0.75), (0.8, 8.8, 0.95)] { p.ell((at(t).0 + 1., at(t).1), r, 4.4, mul(steel, k)); }
    p.cap((at(0.92).0 - 6., at(0.92).1), 1.4, (hx + 6., hy - 5.), 1.4, leather);
    p.cap((hx - 7., hy - 3.), 2.3, (hx + 7., hy - 3.), 2.3, leather);
    p.ell((hx + 3., hy - 3.), 2.4, 2.6, [0.85, 0.62, 0.25]);
    // Small bell charms on the belt.
    for i in 0..3 { let bx = hx - 4. + i as f32 * 3.4 + sway * 0.3; p.cap((bx, hy), 0.6, (bx, hy + 4.), 1.5, [0.75, 0.55, 0.22]); }
    // Head: hood, shadow, mask, ember crack.
    let hd = tips.head;
    let ta = q[2] + q[3];
    let (sn, cs) = ta.sin_cos();
    let rot = |x: f32, y: f32| (hd.0 + x * cs - y * sn, hd.1 + x * sn + y * cs);
    p.cap(rot(-1.5, -1.5), 8.2, rot(-3., 8.), 7.6, mul(red, 0.62));
    p.poly(&[rot(-8., -5.), rot(-1., -12.5), rot(7.5, -5.), rot(-2., 0.)], |x, y| px(mul(red, 0.7 + 0.2 * (x + y).sin()), -0.3, -0.8));
    p.ell(rot(2.6, 0.6), 5.4, 7., [0.02, 0.01, 0.015]);
    p.ell(rot(3.6, 1.), 4.3, 6., [0.95, 0.9, 0.8]);
    p.cap(rot(4.9, -0.8), 1.05, rot(7., -0.4), 0.8, [0.01; 3]);
    p.cap_px(rot(3.5, -5.), 0.55, rot(5.2, -1.2), 0.5, glow([1., 0.4, 0.08], ember));
    p.cap_px(rot(5.2, -1.2), 0.5, rot(3.8, 3.5), 0.5, glow([1., 0.33, 0.06], ember));
    p.cap(rot(-6., 8.), 3.7, rot(5., 9.), 3.3, red);
    p.ell((sh.0 - 1., sh.1 + 3.5), 5.6, 5., mul(steel, 1.05));
    p.ell((sh.0 - 1., sh.1 + 2.2), 3.2, 1.4, [0.85, 0.65, 0.28]);
    // Sword, then the arm that holds it.
    let (h, t) = (tips.hilt, tips.tip);
    let (ux, uy) = ((t.0 - h.0) / 43., (t.1 - h.1) / 43.);
    let on = |k: f32, o: f32| (h.0 + ux * k - uy * o, h.1 + uy * k + ux * o);
    p.cap(on(5., 0.), 2.4, on(41., 0.), 1.2, [0.78, 0.82, 0.9]);
    p.cap(on(7., 0.), 0.7, on(33., 0.), 0.6, [0.25, 0.07, 0.07]);
    p.cap(on(4., -6.5), 1.5, on(4., 6.5), 1.5, [0.8, 0.58, 0.24]);
    p.cap(on(-6., 0.), 1.4, on(4., 0.), 1.3, leather);
    p.ell(on(-7., 0.), 2.1, 2.1, [0.8, 0.58, 0.24]);
    let s1 = (sh.0 + 1., sh.1 + 3.);
    let (el, _) = joint(s1, h, 12., 12.5, 1.);
    p.cap(s1, 4.2, el, 3.3, mul(cloth, 1.5));
    p.cap(el, 3.3, h, 2.7, mul(steel, 0.85));
    p.ell(el, 3.2, 3.2, steel);
    p.ell(h, 2.8, 2.8, leather);
}

/// lean, hand x, hand y, weapon angle, hip y, bell swing, stride
pub type WPose = [f32; 7];
pub const W_IDLE: WPose = [0.16, 24., 24., -1.05, -44., 0., 0.];
pub fn wblend(a: &WPose, b: &WPose, u: f32) -> WPose { std::array::from_fn(|i| lerp(a[i], b[i], u)) }
pub fn wkeys(t: f32, k: &[(f32, WPose)]) -> WPose {
    if t <= k[0].0 { return k[0].1; }
    for w in k.windows(2) { if t < w[1].0 { return wblend(&w[0].1, &w[1].1, smooth((t - w[0].0) / (w[1].0 - w[0].0))); } }
    k[k.len() - 1].1
}
pub const SHAFT: f32 = 62.;
pub fn warden_neck(q: &WPose) -> V { (q[0].sin() * 40., q[4] - q[0].cos() * 40.) }
pub fn warden_mace(q: &WPose) -> (V, V) {
    let n = warden_neck(q);
    let (_, h) = joint((n.0 - 2., n.1 + 6.), (n.0 + q[1], n.1 + q[2]), 21., 21., -1.);
    (h, (h.0 + q[3].cos() * SHAFT, h.1 + q[3].sin() * SHAFT))
}

/// The Bell Warden: a giant monk whose head is a cracked bronze bell.
/// `fall` runs 0 to 1 as it collapses. `heat` lights the crack before a heavy attack.
pub fn warden(p: &mut Pen, q: &WPose, heat: f32, danger: bool, split: f32, fall: f32, t: f32) {
    let robe = [0.3, 0.24, 0.21];
    let bronze = [0.62, 0.42, 0.18];
    let skin = [0.55, 0.45, 0.38];
    let iron = [0.4, 0.38, 0.4];
    let sq = 1. - fall * 0.8;
    let n0 = warden_neck(q);
    let n = (n0.0 + fall * 16., n0.1 * sq);
    let st = q[6];
    for (s, k) in [(-1., 0.6), (1., 1.)] {
        let x = s * 11. + st.sin() * s * 9.;
        let lift = (st.cos() * s).max(0.) * 5. * (1. - fall);
        p.cap((x - 2., -9. * sq - lift), 6., (x, -4. - lift), 5.4, mul(skin, k * 0.7));
        p.cap((x - 1., -3. - lift), 3.6, (x + 10., -2.6 - lift), 2.8, mul(skin, k));
    }
    let (hand, head) = warden_mace(q);
    let drop = |v: V| (v.0 + fall * 20., lerp(v.1, -5., fall));
    let (hand, head) = (drop(hand), drop(head));
    // Far arm steadies the shaft.
    let grip = (lerp(hand.0, head.0, 0.26), lerp(hand.1, head.1, 0.26));
    let s2 = (n.0 - 7., n.1 + 9.);
    let (el, h2) = joint(s2, grip, 22., 21., -1.);
    p.cap(s2, 8., el, 6., mul(robe, 0.7));
    p.cap(el, 5., h2, 3.8, mul(skin, 0.6));
    // Robe body.
    let sw = st.sin() * 3.;
    p.poly(&[(n.0 - 19., n.1 + 9.), (n.0 - 8., n.1), (n.0 + 12., n.1 + 1.), (n.0 + 18., n.1 + 14.), (17., -40. * sq), (23. + sw, -7.), (13. + sw, -4.), (7., -8.), (-2., -3.), (-11., -8.), (-19. + sw, -3.), (-27. + sw, -8.), (-22., -44. * sq)], |x, y| {
        let v = (y / (n.1 - 1.)).clamp(0., 1.);
        let f = ((x - n.0 * v) * 0.42 + (y * 0.05).sin() * 1.2).sin();
        let patch = if fbm(x * 0.09 + 7., y * 0.09) < 0.36 { 0.55 } else { 1. };
        let hem = if y > -13. { [0.3, 0.05, 0.05] } else { robe };
        px(mul(hem, patch * (0.75 + 0.45 * f)), f * 0.55 + (x - n.0 * v) / 40., -0.1)
    });
    // Rope belt and prayer papers nailed to the robe.
    let by = -46. * sq;
    p.cap((-20., by), 2., (18., by + 3.), 2., [0.6, 0.5, 0.32]);
    p.cap((9., by + 3.), 1.6, (11. + sw, by + 24. * sq), 1.2, [0.6, 0.5, 0.32]);
    for (i, (x, y, h)) in [(-11., -66., 17.), (1., -61., 14.), (-3., -34., 16.), (-15., -30., 13.)].into_iter().enumerate() {
        let (x, y) = (x + n.0 * (-y / 90.) * 0.8, y * sq);
        p.poly(&[(x, y), (x + 7., y + 1.), (x + 7.5 + sw * 0.3, y + h * sq), (x + 0.5, y + h * sq - 2.)], |lx, ly| {
            let line = (ly - y).rem_euclid(3.2) < 1.1 && hash(lx as i32, i as i32) > 0.25;
            px(if line { [0.25, 0.08, 0.07] } else { [0.82, 0.74, 0.56] }, 0.2, -0.2)
        });
    }
    // Yoke and chains that carry the bell.
    let sway = q[5];
    let top = (n.0 + 3., n.1 - 24. * sq);
    p.cap((n.0 - 15., n.1 + 5.), 5.5, (n.0 + 13., n.1 + 6.), 5.5, mul(robe, 1.2));
    p.cap((n.0 - 9., n.1 + 2.), 2.4, (top.0 - 3., top.1 - 4.), 2., [0.36, 0.24, 0.15]);
    p.cap((top.0 - 9., top.1 - 5.), 2.4, (top.0 + 11., top.1 - 4.), 2.2, [0.36, 0.24, 0.15]);
    // The bell, drawn in its own turned space so it can swing.
    let (sn, cs) = sway.sin_cos();
    let bell = |p: &mut Pen, side: f32| {
        let (ox, oy, a) = if split > 0. && side != 0. { (side * split * 15., split * split * 34., side * split * 1.3) } else { (0., 0., 0.) };
        let (s2, c2) = a.sin_cos();
        let (bx, by) = (top.0 + ox + fall * 10., (top.1 + oy).min(-14.));
        p.shape([bx - 27., by - 27., bx + 27., by + 37.], |x, y| {
            let (dx, dy) = (x - bx, y - by);
            let (dx, dy) = (dx * c2 + dy * s2, -dx * s2 + dy * c2);
            let (u, v) = (dx * cs + dy * sn, -dx * sn + dy * cs);
            if side != 0. && u * side < 0. { return None; }
            if !(-3. ..=28.).contains(&v) { return None; }
            let w = if v < 4. { 9.5 * (((v + 3.) / 7.).max(0.)).sqrt() } else { 9.5 + (v - 4.) * 0.17 + ((v - 17.).max(0.)).powi(2) * 0.045 };
            if u.abs() > w { return None; }
            let crack = (u - 2.5 - (v * 0.75).sin() * 1.7 - (v * 0.3).sin()).abs() < 0.55 + v * 0.045;
            if crack && v > 3. {
                let c = if danger { [1., 0.06, 0.03] } else { [1., 0.45, 0.1] };
                return Some(glow(mul(c, 0.5 + heat), 0.3 + heat));
            }
            // Two eye slits cut through the bronze.
            if (v - 11. - (u - 4.).abs() * 0.12).abs() < 1.2 && ((u - 6.6).abs() < 2. || (u + 2.).abs() < 2.) { return Some(glow([0.9, 0.3, 0.07], 0.25 + heat)); }
            let band = (v - 5.).abs() < 0.8 || (v - 18.5).abs() < 0.8 || (v - 25.).abs() < 1.;
            let green = fbm(u * 0.2 + 5., v * 0.16);
            let c = if green > 0.57 { [0.22, 0.42, 0.35] } else { bronze };
            Some(px(mul(c, if band { 1.6 } else { 0.62 + 0.6 * noise(u * 0.7, v * 0.7) }), u / w, if v > 22. { -0.5 } else { -0.15 }))
        });
        if side >= 0. && split < 0.1 { let c = (top.0 - sn * 30. + (t * 0.09).sin() * 1.5, top.1 + cs * 30.); p.cap((top.0, top.1 + 18.), 1., c, 2.6, mul(iron, 0.9)); }
    };
    if split > 0. { bell(p, -1.); bell(p, 1.); } else { bell(p, 0.); }
    // Weapon: an iron shaft with a barbed clapper.
    let (ux, uy) = ((head.0 - hand.0) / SHAFT, (head.1 - hand.1) / SHAFT);
    let on = |k: f32, o: f32| (hand.0 + ux * k - uy * o, hand.1 + uy * k + ux * o);
    p.cap(on(-18., 0.), 2., on(SHAFT - 6., 0.), 2.2, [0.33, 0.23, 0.16]);
    for k in 0..5 { p.cap(on(4. + k as f32 * 9., -2.4), 1., on(6. + k as f32 * 9., 2.4), 1., [0.5, 0.42, 0.3]); }
    for a in 0..7 { let r = a as f32 / 7. * 6.283 + q[3]; p.cap((head.0 + r.cos() * 7., head.1 + r.sin() * 7.), 2.2, (head.0 + r.cos() * 15., head.1 + r.sin() * 15.), 0.4, mul(iron, 1.3)); }
    p.ell(head, 9.5, 9.5, iron);
    p.cap(on(SHAFT - 11., -7.), 1.4, on(SHAFT - 11., 7.), 1.4, bronze);
    if heat > 0.05 { p.ell_px(head, 4.5, 4.5, glow(if danger { [1., 0.08, 0.04] } else { [1., 0.5, 0.14] }, heat)); }
    // Near arm.
    let s1 = (n.0 - 2., n.1 + 8.);
    let (el, h1) = joint(s1, hand, 21., 21., -1.);
    p.cap(s1, 9.5, el, 7.5, mul(robe, 1.35));
    p.cap(el, 5.8, h1, 4.4, skin);
    for k in 0..3 { let u = 0.3 + k as f32 * 0.22; let c = (lerp(el.0, h1.0, u), lerp(el.1, h1.1, u)); p.cap((c.0 - 3., c.1 - 4.), 0.9, (c.0 + 3., c.1 + 4.), 0.9, mul(iron, 1.1)); }
    p.ell(h1, 5., 4.8, skin);
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A foot on the ground must move back relative to the body, or the walk looks reversed.
    #[test]
    fn planted_feet_move_back() {
        for i in 0..200 {
            let (a, b) = (run(i as f32 * 0.05), run(i as f32 * 0.05 + 0.01));
            for (x, y) in [(9, 10), (11, 12)] {
                if a[y] == 0. && b[y] == 0. { assert!(b[x] <= a[x]); }
                if a[y] < -1. { assert!(b[x] >= a[x]); }
            }
        }
    }
}
