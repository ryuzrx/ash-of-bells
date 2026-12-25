//! Clawd, the Clenched One: a block of living clay with four legs and tightly shut eyes.
use super::*;

pub const BOSS_HP: f32 = 700.;
pub const GATE: f32 = 1545.;
/// The figure was measured on a 600-wide picture; this scales it to the room.
const K: f32 = 0.264;
const CLAY: C = [0.86, 0.36, 0.22];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Bs { Asleep, Wake, Idle, Hop, Punch, Volley, Rain, Stun, Executed, Dead }

pub struct Shot { x: f32, y: f32, dir: f32, back: bool }
pub struct Drop { x: f32, t: f32 }
pub struct Brick { x: f32, y: f32, vx: f32, vy: f32, r: f32, heat: f32 }
pub struct Boss {
    pub x: f32, pub y: f32, pub st: Bs, t: f32, pub hp: f32, side: f32, cool: f32, flash: f32, phase: f32, done: bool, from: f32, to: f32, arm: f32, sq: f32, stride: f32,
    shots: Vec<Shot>, drops: Vec<Drop>, bricks: Vec<Brick>,
}
impl Boss {
    pub fn new() -> Boss {
        Boss { x: 1840., y: 0., st: Bs::Asleep, t: 0., hp: BOSS_HP, side: -1., cool: 50., flash: 0., phase: 0., done: false, from: 0., to: 0., arm: 0., sq: 1., stride: 0., shots: vec![], drops: vec![], bricks: vec![] }
    }
    pub fn awake(&self) -> bool { !matches!(self.st, Bs::Asleep | Bs::Dead) }
    pub fn weak(&self) -> bool { self.st == Bs::Stun && self.hp <= BOSS_HP * 0.25 }
    fn angry(&self) -> bool { self.hp < BOSS_HP * 0.55 }
}

impl Game {
    pub(super) fn boss_step(&mut self) {
        let (hx, hy, hdead) = (self.hero.x, self.hero.y, self.hero.st == Hs::Dead);
        let r = self.rnd();
        let b = &mut self.boss;
        b.t += 1.; b.flash *= 0.72; b.cool -= 1.;
        let d = hx - b.x;
        let dist = d.abs();
        let angry = b.angry();
        b.stride *= 0.8;
        let (mut arm, mut sq) = (0., 1. + (self.tick as f32 * 0.05).sin() * 0.015);
        match b.st {
            Bs::Asleep => {
                sq = 0.86;
                if hx > GATE + 60. && !hdead { b.st = Bs::Wake; b.t = 0.; self.met = true; self.say("The clay remembers its shape.", 150.); }
            }
            Bs::Wake => {
                sq = lerp(0.86, 1.08, smooth(b.t / 50.));
                if b.t == 54. { let x = b.x; self.shake = 15.; self.flash = 0.4; self.burst(x, FLOOR - 4., 60, 3, 0., 4.); }
                if self.boss.t > 95. { self.boss.st = Bs::Idle; self.boss.cool = 25.; }
            }
            Bs::Idle => {
                if d != 0. { b.side = d.signum(); }
                if hdead { self.boss.settle(0., 1.); return; }
                if dist > 104. { b.x += b.side * if angry { 1.15 } else { 0.8 }; b.phase += if angry { 0.28 } else { 0.2 }; b.stride += 0.2; }
                if b.cool <= 0. {
                    b.st = if angry && r > 0.78 { Bs::Rain } else if dist < 150. { if r < 0.5 { Bs::Punch } else if r < 0.68 { Bs::Hop } else { Bs::Volley } } else if r < 0.42 { Bs::Hop } else { Bs::Volley };
                    b.t = 0.; b.done = false; b.from = b.x;
                }
            }
            Bs::Hop => {
                let up = if angry { 28. } else { 36. };
                if b.t < up { sq = lerp(1., 0.7, smooth(b.t / up)); b.to = hx.clamp(GATE + 80., ROOM_W - 90.); b.from = b.x; }
                else if b.t < up + 46. {
                    let u = (b.t - up) / 46.;
                    b.x = lerp(b.from, b.to, smooth(u));
                    b.y = -(u * std::f32::consts::PI).sin() * 92.;
                    sq = 1.1;
                } else {
                    let since = b.t - up - 46.;
                    b.y = 0.;
                    sq = lerp(0.72, 1., smooth(since / 26.));
                    if since == 0. {
                        let x = b.x;
                        self.shake = 17.; self.flash = 0.25;
                        self.burst(x, FLOOR - 2., 60, 3, 0., 4.6);
                        for s in [-1., 1.] { self.waves.push(Wave { x: x + s * 62., dir: s, left: 260. }); }
                        if dist < 70. && hy > FLOOR - 60. { self.hurt_hero(30., x, false, NOBODY); }
                    } else if since > if angry { 42. } else { 62. } { b.rest(r); }
                }
            }
            Bs::Punch => {
                let at = if angry { 28. } else { 38. };
                if b.t < at { arm = -10. * smooth(b.t / at); if b.t < at - 10. && d != 0. { b.side = d.signum(); } }
                else { arm = if b.t < at + 9. { 96. } else { lerp(96., 0., smooth((b.t - at - 9.) / 24.)) }; b.arm = b.arm.max(40.); }
                if b.t >= at + 1. && b.t < at + 7. && !b.done && d * b.side > 0. && dist < 166. && hy > FLOOR - 62. {
                    b.done = true;
                    let x = b.x;
                    self.hurt_hero(22., x, true, BOSS);
                    if self.boss.st == Bs::Stun { return; }
                }
                let b = &mut self.boss;
                if b.t > at + 48. { b.rest(r); }
            }
            Bs::Volley => {
                let last = if angry { 112. } else { 92. };
                sq = 1. - 0.06 * ((b.t * 0.35).sin()).max(0.);
                if b.t >= 38. && b.t <= last && (b.t - 38.) % 18. == 0. {
                    if d != 0. { b.side = d.signum(); }
                    let high = ((b.t - 38.) / 18.) as i32 % 2 == 0;
                    let s = Shot { x: b.x + b.side * 40., y: FLOOR - if high { 50. } else { 12. }, dir: b.side, back: false };
                    let (x, y) = (s.x, s.y);
                    b.shots.push(s);
                    self.shake = 2.5;
                    self.burst(x, y, 8, 1, 0., 2.4);
                }
                if self.boss.t > last + 34. { self.boss.rest(r); }
            }
            Bs::Rain => {
                sq = if b.t < 30. { lerp(1., 0.8, smooth(b.t / 30.)) } else { 1. + 0.1 * (b.t * 0.5).sin() };
                if b.t >= 30. && b.t < 110. && b.t % 10. == 0. {
                    let x = if b.t % 20. == 0. { hx } else { hx + (r - 0.5) * 260. };
                    b.drops.push(Drop { x: x.clamp(GATE + 15., ROOM_W - 45.), t: 0. });
                    self.shake = self.shake.max(3.);
                }
                if self.boss.t > 170. { self.boss.rest(r); }
            }
            Bs::Stun => { sq = 0.9 + 0.03 * (b.t * 0.2).sin(); if b.t > 125. { b.rest(r); } }
            Bs::Executed => { sq = 0.88; if b.hp <= 0. { self.boss_die(); return; } }
            Bs::Dead => {}
        }
        self.boss.settle(arm, sq);
        self.boss_things();
    }

    /// Moves shots, falling blocks and broken bricks.
    fn boss_things(&mut self) {
        let mut hits = vec![];
        for (i, s) in self.boss.shots.iter_mut().enumerate() {
            s.x += s.dir * if s.back { 7. } else { 4.1 };
            if !s.back && (s.x - self.hero.x).abs() < 11. && s.y > self.hero.y - 68. && s.y < self.hero.y + 2. { hits.push((i, s.x)); }
        }
        for (i, x) in hits.into_iter().rev() {
            if self.hero.inv > 0. { continue; }
            if self.hurt_hero(14., x - self.boss.shots[i].dir * 20., true, NOBODY) { let s = &mut self.boss.shots[i]; s.back = true; s.dir = -s.dir; } else { self.boss.shots.remove(i); }
        }
        let bx = self.boss.x;
        let live = self.boss.hp > 0.;
        let back = self.boss.shots.iter().filter(|s| live && s.back && (s.x - bx).abs() < 50.).count();
        self.boss.shots.retain(|s| !(live && s.back && (s.x - bx).abs() < 50.) && s.x > GATE - 40. && s.x < ROOM_W);
        for _ in 0..back { self.stop = 6.; self.hurt_boss(24.); }
        let mut land = vec![];
        for d in &mut self.boss.drops { d.t += 1.; if d.t == 58. { land.push(d.x); } }
        self.boss.drops.retain(|d| d.t < 58.);
        for x in land {
            self.shake = self.shake.max(6.);
            self.burst(x, FLOOR - 3., 14, 3, 0., 3.);
            for s in [-1., 0., 1.] { self.boss.bricks.push(Brick { x: x + s * 5., y: FLOOR - 12., vx: s * 1.7, vy: -2.5, r: 4., heat: 0.5 }); }
            if (x - self.hero.x).abs() < 17. && self.hero.y > FLOOR - 50. { self.hurt_hero(16., x, false, NOBODY); }
        }
        for b in &mut self.boss.bricks {
            b.vy += 0.3; b.x += b.vx; b.y += b.vy; b.heat *= 0.985;
            let floor = FLOOR + 2. - b.r;
            if b.y > floor { b.y = floor; b.vy *= -0.35; b.vx *= 0.6; if b.vy.abs() < 0.6 { b.vy = 0.; } }
        }
        let n = self.boss.bricks.len();
        if n > 130 { self.boss.bricks.drain(..n - 130); }
    }

    pub(super) fn hurt_boss(&mut self, dmg: f32) {
        let was = self.boss.angry();
        let b = &mut self.boss;
        b.hp = (b.hp - dmg).max(0.); b.flash = 1.;
        let (x, y, hp) = (b.x, b.y, b.hp);
        let dir = self.hero.dir;
        self.burst(x - dir * 40., FLOOR + y - 50., 14, 0, dir, 4.);
        self.burst(x - dir * 48., FLOOR + y - 50., 9, 1, -dir, 3.4);
        for _ in 0..2 { let (a, c) = (self.rnd(), self.rnd()); self.boss.bricks.push(Brick { x: x - dir * 52., y: FLOOR + y - 30. - a * 50., vx: -dir * (0.6 + c * 2.2), vy: -2.5 * a, r: 1.6 + c * 2., heat: 0.7 }); }
        if hp <= 0. { self.boss_die(); }
        else if !was && self.boss.angry() { self.shake = 14.; self.flash = 0.4; self.say("Its eyes shut tighter.", 130.); }
    }
    pub(super) fn stun_boss(&mut self) { let b = &mut self.boss; b.st = Bs::Stun; b.t = 0.; b.y = 0.; b.arm = 0.; }

    fn boss_die(&mut self) {
        let b = &mut self.boss;
        b.st = Bs::Dead; b.t = 0.; b.hp = 0.; b.shots.clear(); b.drops.clear();
        let (x, y) = (b.x, b.y);
        self.waves.clear();
        self.slow = 60.; self.shake = 20.; self.flash = 1.;
        // The body breaks along its own seams.
        for i in 0..11 { for j in 0..9 {
            let (ix, iy) = (60. + i as f32 * 48., 60. + j as f32 * 48.);
            if !solid(ix, iy, &[(0., 0.); 4], -1.) { continue; }
            let (a, c) = (self.rnd(), self.rnd());
            let (bx, by) = ((ix - 300.) * K, (iy - 452.) * K);
            self.boss.bricks.push(Brick { x: x + bx, y: FLOOR + y + by, vx: bx * 0.045 + (a - 0.5) * 2., vy: -1.5 - c * 4.2, r: 6.1, heat: 1. });
        } }
        self.burst(x, FLOOR - 60., 170, 0, 0., 5.);
        self.burst(x, FLOOR - 60., 90, 2, 0., 5.);
        self.say("CLAWD, THE CLENCHED ONE, IS UNMADE", 420.);
    }

    pub(super) fn draw_boss(&mut self, sc: &mut Screen, camw: f32, oy: f32, lights: &mut Vec<Light>) {
        let s = self.world.s;
        let tk = self.tick as f32;
        let b = &self.boss;
        if (b.x - camw - self.view_w / 2.).abs() > self.view_w / 2. + 260. { return; }
        let to = |x: f32, y: f32| ((x - camw) * s, (y + oy) * s);
        // The gate of thorns that closes behind you.
        if b.awake() {
            let mut p = self.sprite.pen(s, GATE - 26. - camw, FLOOR + oy, 1.);
            for i in 0..9 { let h = i as f32 * 21.; let w = (h * 0.09 + tk * 0.04).sin() * 6.; let v = ((h + 21.) * 0.09 + tk * 0.04).sin() * 6.; for m in [-1., 1.] { p.cap((w * m, -h), 2.4, (v * m, -h - 21.), 2.2, [0.4, 0.06, 0.06]); p.cap((w * m, -h - 6.), 1.3, (w * m + 7. * m, -h - 13.), 0.4, [0.7, 0.5, 0.35]); } }
            sc.sprite(&mut self.sprite, [0.55; 3], 0.);
        }
        if b.st != Bs::Dead {
            let heat = match b.st {
                Bs::Hop => 0.9 * smooth(b.t / 26.), Bs::Punch => 0.9 * smooth(b.t / 26.) * (1. - smooth((b.t - 44.) / 20.)),
                Bs::Volley | Bs::Rain => smooth(b.t / 30.), Bs::Stun | Bs::Executed => 0.2, _ => 0.,
            };
            let red = matches!(b.st, Bs::Hop | Bs::Rain);
            let hot: C = if red { [1., 0.08, 0.04] } else { [1., 0.5, 0.12] };
            let wear = 1. - b.hp / BOSS_HP;
            let (tilt, wob) = if matches!(b.st, Bs::Stun | Bs::Executed) { (0.05 * (b.t * 0.12).sin(), true) } else { (0., false) };
            let (sy, sx) = (b.sq, 1. / b.sq.sqrt());
            let (arm, side, phase, stride, air) = (b.arm, b.side, b.phase, b.stride, b.y < -2.);
            let mut p = self.sprite.pen(s, b.x - camw, FLOOR + 3. + b.y + oy, 1.);
            // Halo of nails behind the head.
            for a in 0..15 {
                let r = std::f32::consts::PI * (1. + a as f32 / 14.);
                let (cx, cy) = (0., -78. * sy);
                let l = 82. + 7. * ((a % 2) as f32) + 2. * (tk * 0.05 + a as f32).sin();
                p.cap((cx + r.cos() * 56., cy + r.sin() * 34.), 1.7, (cx + r.cos() * l, cy + r.sin() * (l - 24.)), 0.5, [0.78, 0.56, 0.22]);
            }
            // The body, tested against the original picture's own outline.
            // Diagonal legs step together. Each swings toward `side` while lifted and back while planted.
            let legs: [V; 4] = std::array::from_fn(|i| {
                let a = phase + if i % 2 == 0 { 0. } else { std::f32::consts::PI };
                if air { (0., 18.) } else { (-a.cos() * 20. * side * stride, a.sin().max(0.) * 28. * stride) }
            });
            let (lo, hi) = (72. * sx + if side < 0. { arm.max(0.) } else { 0. }, 72. * sx + if side > 0. { arm.max(0.) } else { 0. });
            p.shape([-lo - 3., -113. * sy, hi + 3., 1.], |x, y| {
                let (x, y) = (x - y * tilt, y);
                let (ix, iy) = (x / (K * sx) + 300., y / (K * sy) + 452.);
                // Slide the reaching arm out from its resting place.
                let ext = arm / (K * sx);
                let inside_arm = (140. ..244.).contains(&iy) && if side > 0. { ix >= 516. && ix < 564. + ext } else { ix < 84. && ix >= 36. - ext };
                let on = inside_arm || solid(ix, iy, &legs, side * (arm != 0.) as i32 as f32);
                if !on { return None; }
                let ink = eye(ix, iy, wob);
                if ink { return Some(if heat > 0.15 { glow(mul(hot, heat), heat * 1.2) } else { px([0.012, 0.008, 0.01], 0., 0.) }); }
                // Carved seams on the same grid the picture is built from.
                let (gx, gy) = ((ix - 84.).rem_euclid(48.), (iy - 36.).rem_euclid(52.));
                let seam = gx < 3.4 || gy < 3.4;
                let id = hash(((ix - 84.) / 48.).floor() as i32, ((iy - 36.) / 52.).floor() as i32);
                let grain = fbm(ix * 0.05, iy * 0.05);
                let ridge = (fbm(ix * 0.014 + 3., iy * 0.014) - 0.5).abs();
                if ridge < 0.004 + wear * 0.02 {
                    return Some(if wear > 0.4 || heat > 0.3 { glow(mul(if red || wear > 0.45 { [1., 0.16, 0.05] } else { hot }, 0.5 + 0.5 * wear), 0.35 + 0.4 * wear.max(heat)) } else { px([0.2, 0.06, 0.04], 0., 0.) });
                }
                let edge = |v: f32, a: f32, b: f32| if v - a < 14. { -0.8 } else if b - v < 14. { 0.8 } else { 0. };
                let (nx, ny) = if iy < 348. && !inside_arm { (edge(ix, 84., 516.), edge(iy, 36., 348.)) } else { (0., edge(iy, 140., 244.)) };
                let shade = (0.78 + 0.16 * id) * (0.8 + 0.35 * grain) * if seam { 0.62 } else { 1. } * if iy > 348. { 0.82 } else { 1. };
                Some(px(mul(CLAY, shade), nx + (gx - 24.) * 0.006, ny))
            });
            // Glowing knuckles while it winds up a punch.
            if b.st == Bs::Punch { let kx = side * (68. * sx + arm); p.shape([kx.min(kx - side * 7.), -82. * sy, kx.max(kx - side * 7.), -55. * sy], |_, _| Some(glow(hot, heat.max(0.2)))); }
            // Candles melted onto its head.
            for (i, cx) in [-42., -27., -9., 12., 25., 44.].into_iter().enumerate() {
                let (cx, h) = (cx * sx, 6. + 8. * hash(i as i32, 61));
                let top = -110. * sy;
                let lean = top * tilt;
                p.cap((cx - lean, top + 2.), 2.6, (cx - lean, top - h), 2.1, [0.88, 0.8, 0.62]);
                p.cap((cx - lean + 1.6, top), 1.2, (cx - lean + 1.8, top + 7. + h * 0.6), 0.8, [0.9, 0.83, 0.66]);
                let f = (hash((self.tick / 6) as i32, i as i32 + 90) - 0.5) * 2.;
                if b.st != Bs::Asleep { p.cap_px((cx - lean, top - h - 2.), 1.7, (cx - lean + f, top - h - 7.), 0.6, glow([1., 0.62, 0.2], 1.1)); }
            }
            let dim = if b.st == Bs::Asleep { 0.42 } else { 1. };
            sc.sprite(&mut self.sprite, mul([0.6, 0.57, 0.62], dim), b.flash * 0.35);
            let (x, y) = to(b.x, FLOOR + b.y - 112.);
            if b.st != Bs::Asleep { lights.push(Light { x, y: y - 8. * s, r: 105. * s, c: [0.8, 0.42, 0.17] }); }
            if heat > 0.05 { let (x, y) = to(b.x + side * 40., FLOOR + b.y - 74.); lights.push(Light { x, y, r: 95. * s, c: mul(hot, heat * 1.5) }); }
        }
        for d in &b.drops {
            let mut p = self.sprite.pen(s, d.x - camw, FLOOR + oy, 1.);
            let u = d.t / 58.;
            if (d.t as i32 / 4) % 2 == 0 { p.shape([-15., 3., 15., 5.5], |_, _| Some(glow([1., 0.1, 0.05], 0.4 + 0.6 * u))); }
            if d.t > 38. { let y = lerp(-215., -8., ((d.t - 38.) / 20.).powi(2)); p.shape([-9., y - 9., 9., y + 9.], |x, ly| Some(if x.abs() > 7. || (ly - y).abs() > 7. { px(CLAY, x / 9., (ly - y) / 9.) } else { glow([0.95, 0.3, 0.12], 0.5) })); }
            flush(sc, &mut self.sprite);
        }
        for k in &b.bricks {
            let mut p = self.sprite.pen(s, k.x - camw, k.y + oy, 1.);
            let r = k.r;
            let heat = k.heat;
            p.shape([-r, -r, r, r], |x, y| Some(Px { c: mul(CLAY, 0.55 + 0.3 * hash(x as i32, y as i32)), n: (x / r, y / r), e: heat * 0.3, a: true }));
            if r > 3. { sc.sprite(&mut self.sprite, [0.4; 3], 0.); } else { flush(sc, &mut self.sprite); }
        }
        // Shots are its own shut eyes, thrown at you.
        for v in &b.shots {
            let mut p = self.sprite.pen(s, v.x - camw, v.y + oy, v.dir);
            let c = if v.back { [0.7, 0.9, 1.] } else { [1., 0.45, 0.12] };
            for t in 0..3 { let o = -(t as f32) * 9.; let k = 1. - t as f32 * 0.3; p.poly(&[(o - 7., -9.), (o + 8., -2.5), (o + 8., 2.5), (o - 7., 9.), (o - 7., 4.), (o + 1., 0.), (o - 7., -4.)], |_, _| glow(mul(c, k), k)); }
            flush(sc, &mut self.sprite);
            let (x, y) = to(v.x, v.y);
            lights.push(Light { x, y, r: 70. * s, c: mul(c, 1.4) });
        }
    }
}

impl Boss {
    fn rest(&mut self, r: f32) { self.st = Bs::Idle; self.t = 0.; self.y = 0.; self.cool = if self.angry() { 14. + r * 24. } else { 30. + r * 40. }; }
    fn settle(&mut self, arm: f32, sq: f32) { self.arm = lerp(self.arm, arm, 0.6); if self.arm.abs() < 0.5 { self.arm = 0.; } self.sq = lerp(self.sq, sq, 0.35); }
}

/// Whether a point of the 600-wide picture is part of the figure. `skip` leaves out one arm.
/// `legs` holds how far each leg is swung sideways and lifted.
fn solid(x: f32, y: f32, legs: &[V; 4], skip: f32) -> bool {
    if (84. ..516.).contains(&x) && (36. ..348.).contains(&y) { return true; }
    if (140. ..244.).contains(&y) { return ((36. ..84.).contains(&x) && skip >= 0.) || ((516. ..564.).contains(&x) && skip <= 0.); }
    [84., 180., 372., 468.].iter().zip(legs).any(|(l, (dx, lift))| (348. ..452. - lift).contains(&y) && (l + dx..l + dx + 48.).contains(&x))
}
/// The shut eyes, > and <. When stunned they become crosses.
fn eye(x: f32, y: f32, dazed: bool) -> bool {
    let x = if x > 300. { 601. - x } else { x };
    if !(120. ..200.).contains(&x) || !(120. ..212.).contains(&y) { return false; }
    if dazed { let (u, v) = (x - 160., y - 166.); return ((u - v).abs() < 15. || (u + v).abs() < 15.) && u.abs() < 34. && v.abs() < 38.; }
    inside(&[(128., 126.), (194., 153.), (194., 179.), (128., 206.), (128., 180.), (167., 166.), (128., 152.)], x, y)
}

/// A simple player used by the test mode to check that the boss can be beaten.
impl Game {
    pub fn bot(&mut self, inp: &mut Input) {
        if self.hero.st == Hs::Dead || self.boss.st == Bs::Dead { inp.held = [false; 10]; return; }
        let (hx, b) = (self.hero.x, &self.boss);
        let d = b.x - hx;
        for k in [Key::Left, Key::Right, Key::Jump] { inp.release(k); }
        let shot = b.shots.iter().any(|s| !s.back && (s.x - hx).abs() < 46. && (s.x - hx) * s.dir < 0.);
        let punch = b.st == Bs::Punch && b.t > if b.angry() { 22. } else { 32. } && b.t < 40.;
        let wave = self.waves.iter().any(|w| (w.x - hx) * w.dir < 0. && (w.x - hx).abs() < 46.);
        let falling = b.drops.iter().find(|q| q.t > 20. && (q.x - hx).abs() < 26.);
        if wave { inp.press(Key::Jump); }
        else if (shot || punch) && self.hero.st == Hs::Free { if d * self.hero.dir < 0. { inp.press(if d > 0. { Key::Right } else { Key::Left }); } else { inp.press(Key::Parry); } }
        else if let Some(q) = falling { inp.press(if q.x > hx { Key::Left } else { Key::Right }); }
        else if b.st == Bs::Hop && b.t > 24. && b.t < 82. { inp.press(if d > 0. { Key::Left } else { Key::Right }); if (b.to - hx).abs() < 80. && b.t > 50. { inp.press(Key::Dodge); } }
        else if b.weak() && d.abs() < 120. { inp.press(Key::Execute); }
        else if self.hero.hp < 45. && self.hero.flasks > 0 && matches!(b.st, Bs::Idle | Bs::Stun) { inp.press(Key::Heal); }
        else if d.abs() > 108. || b.st == Bs::Asleep { inp.press(if d > 0. { Key::Right } else { Key::Left }); }
        else if d * self.hero.dir < 0. { inp.press(if d > 0. { Key::Right } else { Key::Left }); }
        else if !(b.st == Bs::Punch && b.t < 44.) { inp.press(Key::Attack); }
    }
}
