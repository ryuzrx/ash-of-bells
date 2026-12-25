//! Rules, combat and drawing. Logic runs in fixed steps, 60 per second.
use crate::actors::*;
use crate::gfx::*;
use crate::world::*;

mod boss;
use boss::*;

/// Who struck the hero, when it isn't a numbered warden.
const BOSS: usize = usize::MAX;
const NOBODY: usize = usize::MAX - 1;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Key { Left, Right, Jump, Attack, Parry, Dodge, Execute, Heal, Cast, Start }

/// `held` is the current state of each key; `buf` remembers a press for a few steps.
#[derive(Default)]
pub struct Input { pub held: [bool; 10], pub buf: [u8; 10] }
impl Input {
    pub fn press(&mut self, k: Key) { self.held[k as usize] = true; self.buf[k as usize] = 12; }
    pub fn release(&mut self, k: Key) { self.held[k as usize] = false; }
    fn take(&mut self, k: Key) -> bool { std::mem::take(&mut self.buf[k as usize]) > 0 }
    fn on(&self, k: Key) -> bool { self.held[k as usize] }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hs { Free, Attack(u8), Dodge, Parry, Hurt, Heal, Cast, Execute, Dead }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ws { Guard, Walk, Slam, Sweep, Quake, Stun, Executed, Dying }

pub struct Hero {
    pub x: f32, pub y: f32, vx: f32, vy: f32, pub dir: f32, pub st: Hs, t: f32, ground: bool, phase: f32,
    pub hp: f32, pub fervour: f32, pub flasks: u8, pub guilt: Option<f32>, inv: f32, cape: Vec<(V, V)>, trail: Vec<(V, V)>, pose: Pose,
    hit: bool, target: usize, coyote: f32,
}
pub struct Warden {
    pub x: f32, home: f32, pub dir: f32, pub st: Ws, t: f32, pub hp: f32, cool: f32, flash: f32, phase: f32, bell: f32, bellv: f32, done: bool, seed: i32, awake: bool,
}
struct Bit { x: f32, y: f32, vx: f32, vy: f32, life: f32, kind: u8 }
struct Bolt { x: f32, y: f32, dir: f32, t: f32 }
struct Wave { x: f32, dir: f32, left: f32 }

pub const WARDEN_HP: f32 = 150.;
pub struct Game {
    pub world: World, pub hero: Hero, pub wardens: Vec<Warden>, bits: Vec<Bit>, bolts: Vec<Bolt>, waves: Vec<Wave>,
    pub tick: u64, stop: f32, shake: f32, cam: f32, view_w: f32, sprite: Img, rng: i32, flash: f32, note: (String, f32),
    pub boss: Boss, met: bool,
    pub title: bool, pub paused: bool, slow: f32,
}

fn new_warden(x: f32, seed: i32) -> Warden {
    Warden { x, home: x, dir: -1., st: Ws::Guard, t: 0., hp: WARDEN_HP, cool: 40., flash: 0., phase: 0., bell: 0., bellv: 0., done: false, seed, awake: false }
}

impl Game {
    pub fn new(cols: usize, rows: usize) -> Game {
        let s = (rows * 4) as f32 / VIEW_H;
        let view_w = (cols * 2) as f32 / s;
        let mut g = Game {
            world: World::paint(view_w, s, rows * 4), wardens: vec![new_warden(620., 1), new_warden(1130., 2)], bits: vec![], bolts: vec![], waves: vec![],
            hero: Hero { x: SHRINE_X + 70., y: FLOOR, vx: 0., vy: 0., dir: 1., st: Hs::Free, t: 0., ground: true, phase: 0., hp: 100., fervour: 40., flasks: 3, guilt: None, inv: 0., cape: vec![], trail: vec![], pose: IDLE, hit: false, target: 0, coyote: 0. },
            tick: 0, stop: 0., shake: 0., cam: 0., view_w, sprite: Img::new(cols * 2, rows * 4), rng: 7, flash: 0., note: (String::new(), 0.), boss: Boss::new(), met: false, title: true, paused: false, slow: 0.,
        };
        g.cam = g.cam_goal();
        g
    }
    /// Starts at the boss's door, for practice.
    pub fn at_boss(&mut self) { self.met = true; self.wardens.clear(); self.hero.x = GATE - 40.; self.cam = self.cam_goal(); }
    /// Repaints for a new terminal size and keeps the fight going.
    pub fn resize(&mut self, cols: usize, rows: usize) {
        let s = (rows * 4) as f32 / VIEW_H;
        self.view_w = (cols * 2) as f32 / s;
        self.world = World::paint(self.view_w, s, rows * 4);
        self.sprite = Img::new(cols * 2, rows * 4);
        self.cam = self.cam_goal();
    }
    fn cam_goal(&self) -> f32 {
        if ROOM_W <= self.view_w { return (ROOM_W - self.view_w) / 2.; }
        (self.hero.x + self.hero.dir * 26. - self.view_w / 2.).clamp(0., ROOM_W - self.view_w)
    }
    fn rnd(&mut self) -> f32 { self.rng = self.rng.wrapping_add(1); hash(self.rng, self.rng >> 8) }
    fn burst(&mut self, x: f32, y: f32, n: usize, kind: u8, dir: f32, power: f32) {
        for _ in 0..n {
            let (a, b, c) = (self.rnd(), self.rnd(), self.rnd());
            let ang = (a - 0.5) * 2.6 - 0.45;
            let v = power * (0.3 + b);
            let d = if dir == 0. { if c > 0.5 { 1. } else { -1. } } else { dir };
            self.bits.push(Bit { x, y, vx: ang.cos() * v * d, vy: ang.sin() * v, life: 25. + c * 50., kind });
        }
    }
    fn say(&mut self, s: &str, t: f32) { self.note = (s.into(), t); }

    pub fn step(&mut self, inp: &mut Input) {
        self.tick += 1;
        if self.title {
            if inp.take(Key::Start) || inp.take(Key::Attack) { self.title = false; self.say("Two bells still toll in this nave. Something waits beyond them.", 260.); }
            self.cape(); self.particles();
            return;
        }
        if self.paused { return; }
        self.flash *= 0.8;
        self.shake *= 0.86;
        self.note.1 -= 1.;
        if self.stop > 0. { self.stop -= 1.; return; }
        if self.slow > 0. { self.slow -= 1.; if self.tick % 3 != 0 { return; } }
        self.hero_step(inp);
        // Counted here so presses made during a freeze still register.
        for b in inp.buf.iter_mut() { *b = b.saturating_sub(1); }
        for i in 0..self.wardens.len() { self.warden_step(i); }
        self.boss_step();
        self.shots();
        self.cape();
        self.particles();
        let goal = self.cam_goal();
        self.cam += (goal - self.cam) * 0.085;
    }

    fn enter(&mut self, s: Hs) { self.hero.st = s; self.hero.t = 0.; self.hero.hit = false; }

    fn hero_step(&mut self, inp: &mut Input) {
        self.hero.t += 1.;
        self.hero.inv = (self.hero.inv - 1.).max(0.);
        let ax = inp.on(Key::Right) as i32 as f32 - inp.on(Key::Left) as i32 as f32;
        let t = self.hero.t;
        let old = self.hero.pose;
        let near_shrine = (self.hero.x - SHRINE_X).abs() < 48.;
        let victim = self.wardens.iter().position(|w| w.st == Ws::Stun && w.hp <= WARDEN_HP * 0.55 && (w.x - self.hero.x).abs() < 85.)
            .or_else(|| (self.boss.weak() && (self.boss.x - self.hero.x).abs() < 125.).then_some(BOSS));
        match self.hero.st {
            Hs::Free => {
                let h = &mut self.hero;
                h.vx += (ax * 2.35 - h.vx) * if h.ground { 0.28 } else { 0.12 };
                if ax != 0. { h.dir = ax; }
                h.coyote = if h.ground { 6. } else { h.coyote - 1. };
                if h.coyote > 0. && inp.take(Key::Jump) { h.vy = -6.5; h.ground = false; h.coyote = 0.; }
                // Letting go early gives a shorter jump.
                if h.vy < -2.5 && !inp.on(Key::Jump) { h.vy *= 0.72; }
                h.phase += h.vx.abs() * 0.09;
                let speed = h.vx.abs();
                let want = if !h.ground { air(h.vy) } else if speed > 0.5 { run(h.phase) } else { idle(self.tick as f32) };
                h.pose = blend(&old, &want, 0.34);
                if inp.take(Key::Execute) {
                    if let Some(i) = victim {
                        h.target = i; h.inv = 400.;
                        if i == BOSS { h.dir = (self.boss.x - h.x).signum(); self.boss.st = Bs::Executed; }
                        else { let w = &mut self.wardens[i]; w.st = Ws::Executed; w.t = 0.; h.dir = (w.x - h.x).signum(); w.dir = -h.dir; }
                        self.enter(Hs::Execute);
                        self.slow = 24.;
                    } else if near_shrine && h.ground {
                        h.hp = 100.; h.flasks = 3; h.fervour = h.fervour.max(40.);
                        self.wardens = vec![new_warden(620., 1), new_warden(1130., 2)];
                        self.waves.clear();
                        if self.boss.st != Bs::Dead { self.boss = Boss::new(); }
                        self.flash = 0.5;
                        self.say("The saint remembers you. The bells wake again.", 200.);
                        self.burst(SHRINE_X, FLOOR - 90., 50, 2, 0., 2.4);
                    }
                } else if inp.take(Key::Dodge) && h.ground { if ax != 0. { h.dir = ax; } h.inv = 20.; self.enter(Hs::Dodge); self.burst(self.hero.x, FLOOR - 1., 8, 3, 0., 1.4); }
                else if inp.take(Key::Parry) && h.ground { self.enter(Hs::Parry); }
                else if inp.take(Key::Attack) { self.enter(Hs::Attack(0)); }
                else if inp.take(Key::Heal) && h.ground && h.flasks > 0 && h.hp < 100. { self.enter(Hs::Heal); }
                else if inp.take(Key::Cast) { if h.fervour >= 35. { h.fervour -= 35.; self.enter(Hs::Cast); } else { self.say("Not enough fervour. Strike to earn it.", 90.); } }
            }
            Hs::Attack(n) => {
                const W: Pose = [-2., -33., -0.22, 0.15, -9., -6., -2.5, 13., 6., 11., 0., -11., 0.];
                const S: Pose = [6., -31., 0.42, -0.2, 21., 9., 0.62, -9., 12., 18., 0., -13., 0.];
                const W2: Pose = [1., -32., 0.5, -0.2, -3., 20., 2.6, 10., 12., 15., 0., -12., 0.];
                const S2: Pose = [6., -34., 0.05, 0.1, 21., -9., -0.75, -11., 12., 17., 0., -12., 0.];
                const W3: Pose = [-3., -36., -0.35, 0.2, -4., -20., -2.2, 4., -16., 12., -4., -11., 0.];
                const S3: Pose = [9., -25., 0.75, -0.4, 21., 14., 0.25, 12., 18., 22., 0., -17., 0.];
                let (w, s, hit0, hit1, end, dmg, reach) = [(W, S, 8., 13., 27., 9., 72.), (W2, S2, 7., 12., 27., 10., 72.), (W3, S3, 13., 18., 40., 17., 82.)][n as usize];
                let h = &mut self.hero;
                h.pose = keys(t, &[(0., old), (hit0 - 2., w), (hit1 - 1., s), (end - 8., s), (end, IDLE)]);
                if t < hit0 - 2. { h.pose = blend(&old, &w, 0.45); }
                if h.ground { h.vx *= 0.8; if t == hit0 { h.vx = h.dir * [2.4, 2.2, 3.6][n as usize]; } }
                if t >= hit0 && t <= hit1 && !h.hit { self.strike(dmg, reach, n == 2); }
                if t > hit1 + 2. && n < 2 && inp.buf[Key::Attack as usize] > 0 { inp.take(Key::Attack); if ax != 0. { self.hero.dir = ax; } self.enter(Hs::Attack(n + 1)); }
                else if t > hit1 && (inp.buf[Key::Dodge as usize] > 0 || (inp.buf[Key::Execute as usize] > 0 && victim.is_some())) && self.hero.ground { self.hero.st = Hs::Free; }
                else if t >= end { self.enter(Hs::Free); }
            }
            Hs::Dodge => {
                let h = &mut self.hero;
                const SL: Pose = [-4., -14., -0.75, 0.55, -10., 12., 3.0, 8., 14., 27., -1., -9., -2.];
                h.pose = blend(&old, &if t < 17. { SL } else { IDLE }, 0.32);
                h.vx = h.dir * lerp(5.6, 1.4, smooth(t / 22.));
                if t >= 22. { self.enter(Hs::Free); }
            }
            Hs::Parry => {
                const PA: Pose = [-2., -32., 0.1, 0., 13., -1., -1.35, 14., -10., 13., 0., -11., 0.];
                let h = &mut self.hero;
                h.vx *= 0.7;
                h.pose = blend(&old, &if t < 18. { PA } else { IDLE }, 0.5);
                if t >= 27. || (h.hit && t > 12.) { self.enter(Hs::Free); }
            }
            Hs::Hurt => {
                const HU: Pose = [-5., -31., -0.55, 0.5, 3., 18., 1.7, -8., 6., 12., 0., -7., 0.];
                let h = &mut self.hero;
                h.vx *= 0.92;
                h.pose = blend(&old, &HU, 0.35);
                if t >= 24. { self.enter(Hs::Free); }
            }
            Hs::Heal => {
                const HE: Pose = [0., -33., -0.12, -0.35, 9., 19., 1.2, 9., -6., 9., 0., -9., 0.];
                let h = &mut self.hero;
                h.vx *= 0.7;
                h.pose = blend(&old, &HE, 0.2);
                if t == 34. { h.hp = (h.hp + 45.).min(100.); h.flasks -= 1; let (x, y) = (h.x, h.y); self.burst(x, y - 60., 22, 2, 0., 1.8); }
                if t >= 48. { self.enter(Hs::Free); }
            }
            Hs::Cast => {
                const CA: Pose = [2., -34., 0.12, 0., -6., 16., 2.2, 22., -3., 13., 0., -11., 0.];
                let h = &mut self.hero;
                h.vx *= 0.7;
                h.pose = blend(&old, &CA, 0.3);
                if t == 14. { let b = Bolt { x: h.x + h.dir * 26., y: h.y - 58., dir: h.dir, t: 0. }; h.vx = -h.dir * 1.8; self.bolts.push(b); self.shake = 3.; }
                if t >= 32. { self.enter(Hs::Free); }
            }
            Hs::Execute => self.execute(t),
            Hs::Dead => {
                const KN: Pose = [-2., -17., 0.55, 0.6, 13., 20., 1.45, 7., 20., 9., 0., -15., 0.];
                let h = &mut self.hero;
                h.vx *= 0.8;
                h.pose = blend(&old, &KN, 0.07);
                if t > 200. {
                    let at = h.x;
                    let cape = std::mem::take(&mut h.cape);
                    self.hero = Hero { x: if self.met { GATE - 60. } else { SHRINE_X + 70. }, y: FLOOR, vx: 0., vy: 0., dir: 1., st: Hs::Free, t: 0., ground: true, phase: 0., hp: 100., fervour: 0., flasks: 3, guilt: Some(at), inv: 60., cape, trail: vec![], pose: KN, hit: false, target: 0, coyote: 0. };
                    self.hero.cape.clear();
                    // Once the boss has been met, you return to its door and the nave stays quiet.
                    self.wardens = if self.met { vec![] } else { vec![new_warden(620., 1), new_warden(1130., 2)] };
                    if self.boss.st != Bs::Dead { self.boss = Boss::new(); }
                    self.waves.clear(); self.bolts.clear();
                    self.cam = self.cam_goal();
                    self.say("Your guilt lies where you fell. Take it back.", 220.);
                }
            }
        }
        if self.hero.st != Hs::Execute {
            let h = &mut self.hero;
            h.vy += 0.33;
            h.x = (h.x + h.vx).clamp(if self.boss.awake() { GATE } else { 26. }, ROOM_W - 40.);
            h.y += h.vy;
            let was = h.ground;
            if h.y >= FLOOR { let v = h.vy; h.y = FLOOR; h.vy = 0.; h.ground = true; if !was && v > 3. { let x = h.x; self.burst(x, FLOOR - 1., 7, 3, 0., 1.2); } } else { h.ground = false; }
            // Bodies push apart, except during a slide.
            let (hx, st) = (self.hero.x, self.hero.st);
            if st != Hs::Dodge && self.hero.y > FLOOR - 70. {
                let d = hx - self.boss.x;
                if self.boss.st != Bs::Dead && self.boss.y > -60. && d.abs() < 64. { self.hero.x = (hx + if d >= 0. { 2.6 } else { -2.6 }).clamp(26., ROOM_W - 40.); }
                for w in &self.wardens { let d = hx - w.x; if w.hp > 0. && d.abs() < 26. { self.hero.x += if d >= 0. { 1.8 } else { -1.8 }; } }
            }
        }
        if let Some(g) = self.hero.guilt { if (g - self.hero.x).abs() < 16. && self.hero.st != Hs::Dead { self.hero.guilt = None; self.say("Guilt reclaimed. Your fervour is whole.", 150.); self.burst(g, FLOOR - 30., 30, 2, 0., 2.); } }
        let cap = self.max_fervour();
        self.hero.fervour = self.hero.fervour.min(cap);
        // Remember where the blade has been, for the sword trail.
        let q = hero_tips(&self.hero.pose);
        let h = &mut self.hero;
        let (hx, hy, d) = (h.x, h.y, h.dir);
        h.trail.push(((hx + q.hilt.0 * d, hy + q.hilt.1), (hx + q.tip.0 * d, hy + q.tip.1)));
        if h.trail.len() > 7 { h.trail.remove(0); }
        if !matches!(h.st, Hs::Attack(_) | Hs::Execute) { let l = h.trail.len(); h.trail.drain(..l - 1); }
    }
    pub fn max_fervour(&self) -> f32 { if self.hero.guilt.is_some() { 60. } else { 100. } }

    fn strike(&mut self, dmg: f32, reach: f32, heavy: bool) {
        let d = (self.boss.x - self.hero.x) * self.hero.dir;
        if self.boss.hp > 0. && self.boss.st != Bs::Asleep && self.boss.st != Bs::Wake && (-40. ..reach + 48.).contains(&d) && self.boss.y > -70. {
            self.hero.hit = true;
            self.hero.fervour = (self.hero.fervour + 9.).min(self.max_fervour());
            self.stop = if heavy { 7. } else { 4. };
            self.shake = if heavy { 6. } else { 2.5 };
            self.hurt_boss(dmg * if self.boss.st == Bs::Stun { 2. } else { 1. });
        }
        for i in 0..self.wardens.len() {
            let w = &self.wardens[i];
            let d = (w.x - self.hero.x) * self.hero.dir;
            if w.hp <= 0. || !(-18. ..reach).contains(&d) { continue; }
            let boost = if w.st == Ws::Stun { 2. } else if w.dir == self.hero.dir { 1.4 } else { 1. };
            self.hero.hit = true;
            self.hero.fervour = (self.hero.fervour + 11.).min(self.max_fervour());
            self.stop = if heavy { 7. } else { 4. };
            self.shake = if heavy { 6. } else { 2.5 };
            self.hurt_warden(i, dmg * boost);
        }
    }
    fn hurt_warden(&mut self, i: usize, dmg: f32) {
        let dir = self.hero.dir;
        let w = &mut self.wardens[i];
        w.hp -= dmg; w.flash = 1.; w.bellv += dir * w.dir * -0.05; w.awake = true;
        let x = w.x;
        if w.hp <= 0. { w.hp = 0.; w.st = Ws::Dying; w.t = 0.; self.slow = 30.; self.shake = 8.; }
        let y = self.hero.y - 46.;
        self.burst(x - dir * 8., y, 22, 0, dir, 4.2);
        self.burst(x - dir * 14., y, 6, 1, -dir, 3.);
    }
    fn hurt_hero(&mut self, dmg: f32, from: f32, parryable: bool, i: usize) -> bool {
        let h = &mut self.hero;
        if h.inv > 0. || h.st == Hs::Dead { return false; }
        let facing = (from - h.x) * h.dir > -6.;
        if parryable && h.st == Hs::Parry && h.t <= 12. && facing {
            h.hit = true; h.inv = 25.;
            h.fervour += 18.;
            let (x, y, d) = (h.x + h.dir * 20., h.y - 56., h.dir);
            let low = if i == BOSS { self.stun_boss(); self.boss.weak() } else if i == NOBODY { true } else {
                let w = &mut self.wardens[i];
                w.st = Ws::Stun; w.t = 0.; w.bellv = 0.16;
                w.hp <= WARDEN_HP * 0.55
            };
            self.stop = 11.; self.shake = 7.; self.flash = 0.55;
            self.burst(x, y, 34, 1, 0., 5.);
            self.burst(x, y, 12, 1, d, 6.);
            if !low { self.say("Parried. Strike while it reels.", 80.); }
            return true;
        }
        h.hp -= dmg; h.inv = 45.; h.vx = if from > h.x { -4. } else { 4. }; h.vy = -2.2;
        let (x, y, d) = (h.x, h.y - 50., -(from - h.x).signum());
        self.stop = 6.; self.shake = 9.;
        self.burst(x, y, 24, 0, d, 3.6);
        if self.hero.hp <= 0. { self.hero.hp = 0.; self.enter(Hs::Dead); self.slow = 50.; } else { self.enter(Hs::Hurt); }
        false
    }

    /// The finishing scene: leap, plunge the sword through the bell, split it, drop clear.
    fn execute(&mut self, t: f32) {
        const CR: Pose = [0., -26., 0.3, 0., -6., 14., 2.4, 8., 14., 12., 0., -12., 0.];
        const LE: Pose = [0., -32., -0.2, 0.2, 2., -22., -1.6, -3., -21., 8., -12., -7., -4.];
        const ST: Pose = [0., -25., 0.7, 0.2, 12., 17., 1.5, 9., 17., 11., -6., -12., -5.];
        const TW: Pose = [1., -27., 0.45, 0.3, 13., 13., 1.25, 12., 14., 11., -5., -12., -6.];
        let i = self.hero.target;
        let (wx, d) = (if i == BOSS { self.boss.x } else { self.wardens[i].x }, self.hero.dir);
        let perch = if i == BOSS { (wx - d * 22., FLOOR - 98.) } else { (wx - d * 36., FLOOR - 94.) };
        let h = &mut self.hero;
        h.ground = false; h.vx = 0.; h.vy = 0.;
        h.pose = keys(t, &[(0., h.pose), (10., CR), (26., LE), (40., LE), (45., ST), (62., ST), (70., TW), (78., ST), (84., TW), (94., LE), (116., IDLE)]);
        if t < 14. { h.x = lerp(h.x, wx - d * 48., 0.2); h.y = lerp(h.y, FLOOR, 0.4); }
        else if t < 45. {
            let u = (t - 14.) / 31.;
            h.x = lerp(wx - d * 48., perch.0, u);
            h.y = lerp(FLOOR, perch.1, u) - (u * std::f32::consts::PI).sin() * 34.;
        } else if t < 88. { h.x = perch.0; h.y = perch.1; }
        else {
            let u = ((t - 88.) / 24.).min(1.);
            h.x = lerp(perch.0, wx - d * 62., u).clamp(26., ROOM_W - 40.);
            h.y = lerp(perch.1, FLOOR, u * u) - (u * std::f32::consts::PI).sin() * 16.;
        }
        let (x, y) = (wx, FLOOR - 96.);
        if t == 45. { self.stop = 14.; self.shake = 14.; self.flash = 0.8; self.burst(x - d * 14., y, 110, 0, 0., 3.8); self.burst(x, y, 40, 1, 0., 6.); }
        if t > 45. && t < 86. && t % 3. == 0. { self.burst(x - d * 14., y + 8., 12, 0, if t % 2. == 0. { 1. } else { -1. }, 3.); }
        if t == 70. || t == 84. { self.stop = 5.; self.shake = 9.; self.burst(x - d * 14., y, 70, 0, 0., 3.6); }
        if t == 86. { self.flash = 1.; self.shake = 16.; self.stop = 8.; self.burst(x, y, 200, 0, 0., 4.6); self.burst(x, y, 60, 2, 0., 5.); if i == BOSS { self.boss.hp = 0.; } else { self.wardens[i].hp = 0.; } }
        if t >= 116. {
            self.hero.fervour = self.max_fervour(); self.hero.hp = (self.hero.hp + 20.).min(100.); self.hero.y = FLOOR; self.hero.inv = 20.; self.hero.ground = true;
            self.enter(Hs::Free);
        }
    }

    fn warden_step(&mut self, i: usize) {
        let (hx, hy, hdead) = (self.hero.x, self.hero.y, self.hero.st == Hs::Dead);
        let r = self.rnd();
        let w = &mut self.wardens[i];
        w.t += 1.; w.flash *= 0.72;
        w.bellv += -w.bell * 0.022; w.bellv *= 0.965; w.bell += w.bellv;
        w.cool -= 1.;
        let d = hx - w.x;
        let (dist, dir) = (d.abs(), w.dir);
        match w.st {
            Ws::Guard | Ws::Walk => {
                if !w.awake { if dist < 215. && !hdead { w.awake = true; w.t = 0.; w.bellv = 0.1; } return; }
                if hdead || (hx - w.home).abs() > 430. {
                    let back = w.home - w.x;
                    if back.abs() > 4. { w.dir = back.signum(); w.x += w.dir * 0.6; w.phase += 0.07; w.st = Ws::Walk; } else { w.st = Ws::Guard; }
                    return;
                }
                if d != 0. { w.dir = d.signum(); }
                if dist > 82. { w.x += w.dir * 0.8; w.phase += 0.085; w.st = Ws::Walk; } else { w.st = Ws::Guard; }
                if w.cool <= 0. && dist < 98. { w.st = if r < 0.42 { Ws::Slam } else if r < 0.76 { Ws::Sweep } else { Ws::Quake }; w.t = 0.; w.done = false; }
                else if w.cool <= 0. && dist < 190. && r < 0.008 { w.st = Ws::Quake; w.t = 0.; w.done = false; }
            }
            Ws::Slam | Ws::Sweep | Ws::Quake => {
                let (at, end, reach, dmg) = match w.st { Ws::Slam => (48., 104., 104., 26.), Ws::Sweep => (38., 86., 100., 20.), _ => (62., 124., 88., 30.) };
                if w.t < at - 14. && d != 0. { w.dir = d.signum(); }
                if w.t > at - 6. && w.t < at { w.x += dir * 2.2; }
                let (st, x) = (w.st, w.x);
                if w.t >= end { w.st = Ws::Guard; w.cool = 26. + r * 50.; w.t = 0.; return; }
                if w.t >= at && w.t < at + 6. && !w.done {
                    if w.t == at { w.bellv += 0.06; }
                    let front = d * dir;
                    let hit = (-12. ..reach).contains(&front) && hy > FLOOR - if st == Ws::Sweep { 60. } else { 46. };
                    if hit { w.done = true; self.hurt_hero(dmg, x, st != Ws::Quake, i); if self.wardens[i].st == Ws::Stun { return; } }
                    if self.wardens[i].t == at && st != Ws::Sweep {
                        self.shake = self.shake.max(if st == Ws::Quake { 13. } else { 7. });
                        self.burst(x + dir * 78., FLOOR - 2., 26, 3, 0., 3.4);
                        self.burst(x + dir * 78., FLOOR - 2., 10, 1, 0., 4.);
                        if st == Ws::Quake { for s in [-1., 1.] { self.waves.push(Wave { x: x + dir * 78., dir: s, left: 250. }); } self.flash = 0.3; }
                    }
                }
            }
            Ws::Stun => {
                if w.t % 26. == 0. { w.bellv += 0.04; }
                if w.t > 150. { w.st = Ws::Guard; w.cool = 20.; w.t = 0.; }
            }
            Ws::Executed => { if w.hp <= 0. { w.st = Ws::Dying; w.t = 0.; } }
            Ws::Dying => {
                if w.t == 34. { let x = w.x; self.shake = 7.; self.burst(x, FLOOR - 3., 30, 3, 0., 3.); }
                if self.wardens.iter().all(|w| w.st == Ws::Dying) && self.wardens[i].t == 130. { self.say("The bells are silent. The far door stands open.", 300.); }
            }
        }
    }

    fn shots(&mut self) {
        let mut hits = vec![];
        for b in &mut self.bolts {
            b.t += 1.; b.x += b.dir * 6.2;
            for (i, w) in self.wardens.iter().enumerate() { if w.hp > 0. && (w.x - b.x).abs() < 20. { hits.push(i); b.t = 999.; } }
        }
        let mut burnt = 0;
        if self.boss.hp > 0. && self.boss.awake() { for b in &mut self.bolts { if (self.boss.x - b.x).abs() < 52. && b.t < 90. { b.t = 999.; burnt += 1; } } }
        self.bolts.retain(|b| b.t < 90.);
        for _ in 0..burnt { self.stop = 6.; self.shake = 6.; self.flash = 0.35; self.hurt_boss(28.); }
        for i in hits { self.stop = 6.; self.shake = 6.; self.flash = 0.35; self.hurt_warden(i, 28.); let x = self.wardens[i].x; self.burst(x, FLOOR - 60., 40, 2, 0., 4.); }
        let mut hurt = None;
        for w in &mut self.waves { w.x += w.dir * 3.7; w.left -= 3.7; if (w.x - self.hero.x).abs() < 9. && self.hero.y > FLOOR - 15. { hurt = Some(w.x); } }
        self.waves.retain(|w| w.left > 0.);
        if let Some(x) = hurt { self.hurt_hero(16., x, false, NOBODY); }
        let xs: Vec<f32> = self.waves.iter().map(|w| w.x).collect();
        for x in xs { self.burst(x, FLOOR - 2., 2, 3, 0., 2.2); }
    }

    fn cape(&mut self) {
        let h = &mut self.hero;
        let n = hero_tips(&h.pose).neck;
        let root = (h.x + (n.0 - 5.) * h.dir, h.y + n.1 + 3.);
        if h.cape.is_empty() { h.cape = (0..8).map(|i| { let p = (root.0 - h.dir * i as f32 * 1.5, root.1 + i as f32 * 6.); (p, p) }).collect(); }
        let wind = (self.tick as f32 * 0.03).sin() * 0.05 - h.dir * 0.05;
        for (p, o) in h.cape.iter_mut().skip(1) {
            let v = ((p.0 - o.0) * 0.9, (p.1 - o.1) * 0.9);
            *o = *p;
            p.0 += v.0 + wind; p.1 += v.1 + 0.26;
        }
        for _ in 0..4 {
            h.cape[0].0 = root;
            for i in 1..8 {
                let (a, b) = (h.cape[i - 1].0, h.cape[i].0);
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let l = (dx * dx + dy * dy).sqrt().max(0.01);
                h.cape[i].0 = (a.0 + dx / l * 6., (a.1 + dy / l * 6.).min(FLOOR - 1.));
                // Keep the cape behind the body.
                let front = (h.cape[i].0.0 - h.x) * h.dir;
                let lim = n.0 - 4.;
                if front > lim { h.cape[i].0.0 = h.x + lim * h.dir; }
            }
        }
    }

    fn particles(&mut self) {
        let mut stains = vec![];
        self.bits.retain_mut(|b| {
            b.life -= 1.;
            b.x += b.vx; b.y += b.vy;
            match b.kind { 2 => { b.vx *= 0.95; b.vy = b.vy * 0.95 - 0.03; } 4 => {} _ => { b.vy += 0.2; b.vx *= 0.985; } }
            if b.y > FLOOR + 1. + (b.life as i32 % 9) as f32 && b.kind != 4 { if b.kind == 0 { stains.push((b.x, b.y)); return false; } if b.kind == 1 { b.vy *= -0.45; b.y = FLOOR; } else { return false; } }
            b.life > 0.
        });
        for (x, y) in stains { self.world.stain(x, y, 0.75); }
        if self.tick % 5 == 0 && self.bits.len() < 900 {
            let (a, b, c) = (self.rnd(), self.rnd(), self.rnd());
            let x = self.cam + a * self.view_w;
            self.bits.push(Bit { x, y: 40. + b * 180., vx: 0.1 + c * 0.15, vy: 0.06 - c * 0.14, life: 170., kind: 4 });
        }
    }

    fn warden_pose(&self, w: &Warden) -> WPose {
        let br = ((self.tick as f32 + w.seed as f32 * 40.) * 0.035).sin();
        let mut base = W_IDLE;
        base[0] += br * 0.02; base[4] += br * 0.8; base[5] = w.bell;
        let mut walk = base;
        walk[6] = w.phase; walk[4] += (w.phase * 2.).sin() * 1.3; walk[5] += (w.phase).sin() * 0.09;
        let p = |a: f32, x: f32, y: f32, ang: f32, hip: f32| -> WPose { [a, x, y, ang, hip, w.bell, 0.] };
        match w.st {
            Ws::Guard => base,
            Ws::Walk => walk,
            Ws::Slam => wkeys(w.t, &[(0., base), (30., p(-0.18, -14., -24., -2.3, -46.)), (43., p(-0.22, -16., -26., -2.45, -47.)), (49., p(0.62, 33., 20., 0.3, -36.)), (72., p(0.6, 33., 21., 0.32, -36.)), (104., base)]),
            Ws::Sweep => wkeys(w.t, &[(0., base), (24., p(-0.1, -26., 12., 2.9, -43.)), (33., p(-0.14, -28., 11., 3.02, -43.)), (41., p(0.4, 36., 14., 0.02, -40.)), (54., p(0.42, 30., 8., -0.5, -40.)), (86., base)]),
            Ws::Quake => wkeys(w.t, &[(0., base), (38., p(-0.24, 6., -36., -1.65, -49.)), (57., p(-0.28, 4., -38., -1.75, -50.)), (63., p(0.72, 30., 22., 0.36, -33.)), (96., p(0.7, 30., 22., 0.36, -33.)), (124., base)]),
            Ws::Stun | Ws::Executed => {
                let s = (w.t * 0.13).sin();
                wkeys(w.t, &[(0., p(-0.3, 20., -10., -1.9, -42.)), (12., p(-0.34, 14., -4., -2.2, -40.)), (30., [0.42 + s * 0.05, 17., 34., 0.9, -34., w.bell + s * 0.12, 0.])])
            }
            Ws::Dying => p(0.45, 17., 34., 0.7, -34.),
        }
    }

    pub fn draw(&mut self, sc: &mut Screen) {
        let s = self.world.s;
        // The camera moves in whole cells, so still scenery keeps the same characters.
        let jx = if self.shake > 1. { ((hash(self.tick as i32, 1) - 0.5) * self.shake * 0.9) as i32 } else { 0 };
        let jy = if self.shake > 2.5 { ((hash(self.tick as i32, 2) - 0.5) * self.shake * 0.55) as i32 } else { 0 };
        let snap = |v: f32| ((v * s / 2.).round() as i32 + jx) * 2;
        let cam_px = snap(self.cam);
        let dy = jy * 4;
        let camw = cam_px as f32 / s;
        let oy = -dy as f32 / s - TOP;
        sc.clear();
        sc.layer(&self.world.far, snap(self.cam * 0.15), 0, [0.16, 0.18, 0.28], 0.05);
        sc.layer(&self.world.mid, snap(self.cam * 0.5), 0, [0.2, 0.23, 0.36], 0.14);
        sc.layer(&self.world.main, cam_px, dy, [0.08, 0.08, 0.13], 0.5);

        let tk = self.tick as f32;
        let mut lights: Vec<Light> = vec![];
        let to = |x: f32, y: f32| ((x - camw) * s, (y + oy) * s);
        // Flicker changes ten times a second, which is enough and keeps output small.
        let beat = (self.tick / 6) as i32;
        for (i, f) in self.world.flames.iter().enumerate() {
            let (x, y) = to(f.x, f.y);
            if x < -f.r * s || x > sc.w as f32 + f.r * s { continue; }
            let fl = 0.86 + 0.2 * hash(beat, i as i32);
            if f.r > 0. { lights.push(Light { x, y: y - 4. * s, r: f.r * s, c: mul(f.c, fl) }); }
            let mut p = self.sprite.pen(s, f.x - camw, f.y + oy, 1.);
            let sw = (hash(beat, i as i32 + 50) - 0.5) * 3.;
            if f.big {
                p.cap_px((0., 0.), 5., (sw, -13.), 1., glow([1., 0.32, 0.05], 1.));
                p.cap_px((0.5, 1.), 3.2, (sw * 0.6, -7.), 0.8, glow([1., 0.72, 0.25], 1.2));
                p.cap_px((sw * 1.7, -16.), 0.9, (sw * 2.2, -20. - fl * 3.), 0.4, glow([1., 0.28, 0.04], 0.9));
            } else {
                p.cap_px((0., 0.8), 1.3, (sw * 0.25, -3.4), 0.6, glow([1., 0.62, 0.2], 1.1));
            }
        }
        flush(sc, &mut self.sprite);

        self.draw_boss(sc, camw, oy, &mut lights);
        // Wardens.
        let mut marks = vec![];
        for i in 0..self.wardens.len() {
            let w = &self.wardens[i];
            if (w.x - camw - self.view_w / 2.).abs() > self.view_w / 2. + 110. { continue; }
            let q = self.warden_pose(w);
            let (heat, danger) = match w.st {
                Ws::Slam => (smooth(w.t / 40.) * (1. - smooth((w.t - 50.) / 14.)), false),
                Ws::Sweep => (smooth(w.t / 30.) * (1. - smooth((w.t - 42.) / 14.)), false),
                Ws::Quake => (smooth(w.t / 40.) * (1. - smooth((w.t - 66.) / 20.)), true),
                Ws::Stun | Ws::Executed => (0.25 + 0.2 * (w.t * 0.2).sin(), false),
                Ws::Dying => (0., false),
                _ => (0.12, false),
            };
            let (split, fall) = if w.st == Ws::Dying { (smooth(w.t / 26.) + 0.02, smooth((w.t - 6.) / 32.)) } else { (0., 0.) };
            let mut p = self.sprite.pen(s, w.x - camw, FLOOR + 3. + oy, w.dir);
            warden(&mut p, &q, heat, danger, split, fall, tk);
            sc.sprite(&mut self.sprite, [0.62, 0.58, 0.66], w.flash * 0.4);
            let n = warden_neck(&q);
            let (lx, ly) = to(w.x + n.0 * w.dir, FLOOR + n.1);
            if w.hp > 0. { lights.push(Light { x: lx, y: ly, r: (30. + heat * 55.) * s, c: mul(if danger { [2.2, 0.12, 0.08] } else { [1.4, 0.55, 0.15] }, 0.25 + heat * 0.8) }); }
            if w.awake && w.hp > 0. && w.st != Ws::Executed { marks.push((w.x, w.hp / WARDEN_HP, w.st)); }
            // Smear behind a fast swing.
            let on = match w.st { Ws::Slam => (43., 53.), Ws::Sweep => (33., 45.), Ws::Quake => (57., 67.), _ => (0., -1.) };
            if w.t >= on.0 && w.t <= on.1 {
                let mut pts = vec![];
                for k in 0..7 {
                    let g = Warden { t: (w.t - k as f32).max(on.0), ..*w };
                    let (h, m) = warden_mace(&self.warden_pose(&g));
                    pts.push((h, m));
                }
                let col = if danger { [0.9, 0.1, 0.05] } else { [0.85, 0.55, 0.25] };
                let mut p = self.sprite.pen(s, w.x - camw, FLOOR + 3. + oy, w.dir);
                smear(&mut p, &pts, col, 0.72);
                flush(sc, &mut self.sprite);
            }
        }
        // Guilt left behind.
        if let Some(g) = self.hero.guilt {
            let mut p = self.sprite.pen(s, g - camw, FLOOR - 26. + oy + (tk * 0.05).sin() * 3., 1.);
            for a in 0..8 { let r = a as f32 * 0.785 + tk * 0.02; p.cap_px((0., 0.), 1.2, (r.cos() * 9., r.sin() * 9.), 0.4, glow([0.25, 0.5, 1.], 0.9)); }
            p.ell_px((0., 0.), 3.6, 4.6, glow([0.75, 0.9, 1.], 1.));
            flush(sc, &mut self.sprite);
            let (x, y) = to(g, FLOOR - 26.);
            lights.push(Light { x, y, r: 60. * s, c: [0.3, 0.6, 1.3] });
        }
        // Hero.
        let h = &self.hero;
        let blink = h.inv > 0. && h.st != Hs::Execute && h.st != Hs::Dodge && h.st != Hs::Dead && h.st != Hs::Parry && (self.tick / 4) % 2 == 0 && h.hp < 100.;
        let cape: Vec<V> = h.cape.iter().map(|(p, _)| ((p.0 - h.x) * h.dir, p.1 - h.y)).collect();
        if h.trail.len() > 2 {
            let tr: Vec<(V, V)> = h.trail.iter().rev().map(|(a, b)| (((a.0 - h.x) * h.dir, a.1 - h.y), ((b.0 - h.x) * h.dir, b.1 - h.y))).collect();
            let fast = tr.windows(2).map(|w| (w[0].1.0 - w[1].1.0).hypot(w[0].1.1 - w[1].1.1)).fold(0., f32::max);
            if fast > 9. {
                let mut p = self.sprite.pen(s, h.x - camw, h.y + 3. + oy, h.dir);
                smear(&mut p, &tr, [0.95, 0.88, 0.8], 0.45);
                flush(sc, &mut self.sprite);
            }
        }
        let mut p = self.sprite.pen(s, h.x - camw, h.y + 3. + oy, h.dir);
        hero(&mut p, &h.pose, &cape, 0.8 + 0.3 * (tk * 0.1).sin());
        sc.sprite(&mut self.sprite, if blink { [0.9, 0.3, 0.3] } else { [0.72, 0.68, 0.76] }, 0.);
        let (hx, hy) = to(h.x, h.y - 55.);
        lights.push(Light { x: hx, y: hy, r: 58. * s, c: [0.34, 0.27, 0.25] });
        if h.st == Hs::Parry && h.t <= 12. { let mut p = self.sprite.pen(s, h.x - camw, h.y + oy, h.dir); let tp = hero_tips(&h.pose); p.cap_px((tp.hilt.0, tp.hilt.1), 0.8, tp.tip, 0.8, glow([0.8, 0.9, 1.], 1.)); flush(sc, &mut self.sprite); }

        // Bolts of burning scripture and floor shockwaves.
        for b in &self.bolts {
            let mut p = self.sprite.pen(s, b.x - camw, b.y + oy, b.dir);
            for k in 0..6 { let a = k as f32; p.cap_px((-a * 8., (b.t * 0.5 + a).sin() * 5.), 3.2 - a * 0.45, (-a * 8. - 8., (b.t * 0.5 + a + 1.).sin() * 5.), 2.6 - a * 0.4, glow([1., 0.55 - a * 0.07, 0.15], 1.)); }
            p.poly(&[(12., 0.), (0., -6.), (-5., 0.), (0., 6.)], |_, _| glow([1., 0.93, 0.7], 1.2));
            flush(sc, &mut self.sprite);
            let (x, y) = to(b.x, b.y);
            lights.push(Light { x, y, r: 115. * s, c: [2., 1., 0.35] });
        }
        for w in &self.waves {
            let mut p = self.sprite.pen(s, w.x - camw, FLOOR + oy, w.dir);
            for k in 0..5 { let kx = -(k as f32) * 6.; let ht = (17. - k as f32 * 3.) * (0.7 + 0.5 * hash(self.tick as i32 / 2, k)); p.poly(&[(kx - 4., 3.), (kx + 5., 3.), (kx + 3., -ht)], |_, y| glow(if y > -5. { [1., 0.5, 0.2] } else { [0.95, 0.1, 0.05] }, 0.9)); }
            flush(sc, &mut self.sprite);
            let (x, y) = to(w.x, FLOOR - 8.);
            lights.push(Light { x, y, r: 62. * s, c: [1.7, 0.25, 0.1] });
        }
        for b in &self.bits {
            let (x, y) = to(b.x, b.y);
            let (c, e) = match b.kind { 0 => ([0.62, 0.015, 0.03], 0.35), 1 => ([1., 0.75, 0.35], 1.), 2 => ([1., 0.62, 0.25], 0.9), 3 => ([0.42, 0.36, 0.31], 0.1), _ => ([0.55, 0.45, 0.32], 0.12) };
            let (x, y) = (x as i32, y as i32);
            sc.dot(x, y, c, e);
            if b.kind < 3 { let (vx, vy) = (b.vx.signum() as i32, b.vy.signum() as i32); sc.dot(x - vx, y, c, e); sc.dot(x, y - vy, c, e); if b.life > 40. { sc.dot(x - vx, y - vy, c, e); } }
        }
        for l in lights { sc.light(l); }
        sc.layer(&self.world.front, snap(self.cam * 1.35), 0, [0.6; 3], 0.2);

        // Moonbeams from the rose window, ground fog, and full-screen flashes.
        let (rows, cols) = (sc.rows as f32, sc.cols as f32);
        let win = self.world.far.w as f32 * 0.5 - snap(self.cam * 0.15) as f32;
        let win = win / 2. / cols;
        let fog_t = (self.tick / 6) as f32 * 0.035;
        let fl = self.flash;
        let dead = if self.hero.st == Hs::Dead { (self.hero.t / 160.).min(0.85) } else { 0. };
        let low = if self.hero.hp < 30. { 0.12 } else { 0. };
        let tint = [1. - dead * 0.35, 1. - dead * 0.9 - low, 1. - dead * 0.85 - low];
        let aspect = cols / rows * 0.5;
        sc.to_cells(|cx, cy| {
            let (u, v) = (cx as f32 / cols, cy as f32 / rows);
            let mut c = [fl * 0.35, fl * 0.3, fl * 0.24];
            let ax = (u - win) * aspect + (v - 0.3) * 0.5;
            if v > 0.3 {
                let ray = (1. - (ax / 0.27).abs()).max(0.) * (0.45 + 0.55 * noise(ax * 26. + 7., 1.)) * (1.15 - v);
                c = [c[0] + ray * 0.055, c[1] + ray * 0.075, c[2] + ray * 0.135];
            }
            if v > 0.6 {
                let f = ((v - 0.6) * 2.4).min(1.) * noise(u * aspect * 9. + fog_t + camw * 0.012, v * 9.).powi(2);
                c = [c[0] + f * 0.035, c[1] + f * 0.036, c[2] + f * 0.05];
            }
            c
        }, tint, if self.title { 0.5 } else { 1. - dead * 0.5 });
        self.hud(sc, &marks, camw);
    }

    fn hud(&mut self, sc: &mut Screen, marks: &[(f32, f32, Ws)], camw: f32) {
        const BONE: [u8; 3] = [222, 208, 180];
        const GOLD: [u8; 3] = [205, 150, 66];
        const DIM: [u8; 3] = [120, 106, 92];
        let s = self.world.s;
        let (cols, rows) = (sc.cols as i32, sc.rows as i32);
        if self.title { self.title_screen(sc); return; }
        let bar = |sc: &mut Screen, x: i32, y: i32, w: i32, v: f32, a: [u8; 3], b: [u8; 3]| {
            for i in 0..w {
                let on = (i as f32 + 0.5) / (w as f32) < v;
                sc.put(x + i, y, if on { if i % 2 == 0 { '=' } else { '#' } } else { '-' }, if on { a } else { [70, 56, 50] }, Some(if on { b } else { [14, 9, 10] }));
            }
        };
        let w = (cols / 5).clamp(18, 46);
        for (i, l) in [r"   /^\   ", r"  /   \  ", r" | (|) | ", r"  \ ! /  ", r"   \_/   "].iter().enumerate() { sc.text(2, 1 + i as i32, l, GOLD); }
        sc.put(6, 3, '|', [255, 120, 40], None);
        sc.text(12, 1, "<|", GOLD); sc.text(14 + w, 1, "|>", GOLD);
        bar(sc, 14, 1, w, self.hero.hp / 100., [255, 110, 96], [120, 12, 20]);
        let fw = w * 3 / 4;
        sc.text(12, 3, "<|", GOLD); sc.text(14 + fw, 3, "|>", GOLD);
        bar(sc, 14, 3, fw, self.hero.fervour / 100., [150, 200, 255], [22, 54, 122]);
        if self.hero.guilt.is_some() { for i in (fw * 6 / 10)..fw { sc.put(14 + i, 3, if i % 2 == 0 { 'x' } else { '%' }, [90, 130, 220], Some([10, 14, 34])); } }
        for i in 0..3 { let on = i < self.hero.flasks as i32; sc.text(14 + i * 4, 5, if on { "(&)" } else { "( )" }, if on { [220, 50, 56] } else { DIM }); }
        // Enemy health and prompts float over their heads.
        for (x, hp, st) in marks {
            let cx = ((x - camw) * s / 2.) as i32;
            let cy = ((FLOOR - TOP - 142.) * s / 4.) as i32;
            bar(sc, cx - 10, cy, 20, *hp, [240, 170, 80], [110, 50, 14]);
            if *st == Ws::Stun && *hp <= 0.55 { sc.text(cx - 9, cy - 2, "[ E ]  EXECUTE", if self.tick / 8 % 2 == 0 { [255, 70, 50] } else { [255, 215, 170] }); }
            if *st == Ws::Quake { sc.text(cx - 1, cy - 2, "!!!", [255, 40, 30]); }
        }
        if self.boss.awake() {
            let w = (cols / 2).min(110);
            let (x, y) = ((cols - w) / 2, rows - 5);
            sc.center(y - 2, "C L A W D ,   T H E   C L E N C H E D   O N E", [236, 150, 110]);
            sc.text(x - 2, y, "<|", GOLD); sc.text(x + w, y, "|>", GOLD);
            bar(sc, x, y, w, self.boss.hp / BOSS_HP, [255, 158, 118], [140, 48, 24]);
            if self.boss.weak() { let cx = ((self.boss.x - camw) * s / 2.) as i32; sc.text(cx - 8, ((FLOOR - TOP - 152.) * s / 4.) as i32, " [ E ]  EXECUTE ", if self.tick / 8 % 2 == 0 { [255, 70, 50] } else { [255, 215, 170] }); }
        }
        if (self.hero.x - SHRINE_X).abs() < 48. && self.hero.st == Hs::Free { let cx = ((SHRINE_X - camw) * s / 2.) as i32; sc.text(cx - 8, ((FLOOR - TOP - 126.) * s / 4.) as i32, "[ E ]  KNEEL", BONE); }
        if self.note.1 > 0. { let y = if self.boss.awake() { rows / 6 } else { rows - 5 }; let t = format!("  {}  ", self.note.0); sc.center(y, &t, BONE); }
        if self.hero.st == Hs::Dead && self.hero.t > 40. { sc.center(rows / 2 - 1, "Y O U   A R E   A S H", [230, 60, 50]); }
        sc.text(2, rows - 2, "A/D move  SPACE jump  J strike  K parry  L slide  I scripture  F flask  E execute  P pause  TAB Claude chats  Q quit", DIM);
        if self.paused { sc.center(rows / 2, "   P A U S E D   ", BONE); }
    }

    fn title_screen(&self, sc: &mut Screen) {
        // Five-by-seven letters, one row of bits per line, drawn large.
        const L: [(char, [u8; 7]); 8] = [
            ('A', [4, 10, 17, 17, 31, 17, 17]), ('S', [15, 16, 16, 14, 1, 1, 30]), ('H', [17, 17, 17, 31, 17, 17, 17]), ('O', [14, 17, 17, 17, 17, 17, 14]),
            ('F', [31, 16, 16, 30, 16, 16, 16]), ('B', [30, 17, 17, 30, 17, 17, 30]), ('E', [31, 16, 16, 30, 16, 16, 31]), ('L', [16, 16, 16, 16, 16, 16, 31]),
        ];
        let name = "ASH OF BELLS";
        let wide = if sc.cols >= 150 { 2 } else { 1 };
        let y = sc.rows as i32 / 7;
        let x0 = (sc.cols as i32 - name.len() as i32 * 6 * wide) / 2;
        for (n, c) in name.chars().enumerate() {
            let Some((_, bits)) = L.iter().find(|l| l.0 == c) else { continue };
            for (r, row) in bits.iter().enumerate() {
                for b in 0..5 {
                    if row >> (4 - b) & 1 == 0 { continue; }
                    for k in 0..wide {
                        let (px, py) = (x0 + (n as i32 * 6 + b) * wide + k, y + r as i32);
                        let worn = hash(px, py) as f64;
                        let ch = if worn < 0.08 { '%' } else if r == 0 { 'M' } else if r == 6 { 'W' } else { '#' };
                        let f = r as u8 * 17;
                        sc.put(px, py, ch, [255, 214 - f, 140 - f], Some([112 - f / 2, 46 - f / 4, 16]));
                    }
                }
            }
        }
        sc.center(y + 9, "  a pilgrimage in ink, iron and candlelight  ", [214, 194, 160]);
        if self.tick / 34 % 3 != 2 { sc.center(y + 12, "-+-  press ENTER  -+-", [235, 90, 60]); }
        if sc.cols < 150 || sc.rows < 44 {
            sc.center(y + 14, &format!("  Screen is {} x {}. Go full screen or shrink the font (Cmd and -) for more detail.  ", sc.cols, sc.rows), [150, 140, 125]);
        }
    }
}

fn flush(sc: &mut Screen, im: &mut Img) {
    let b = im.bb;
    if b[0] < b[2] {
        for y in b[1]..b[3] { for x in b[0]..b[2] {
            let i = y as usize * im.w + x as usize;
            let p = im.p[i];
            if p.a { sc.g[i] = p; sc.lit[i] = [0.4; 3]; im.p[i] = CLEAR; }
        } }
    }
    im.bb = [i32::MAX, i32::MAX, 0, 0];
}

/// Draws the area a weapon swept through, brightest at its newest edge.
fn smear(p: &mut Pen, tr: &[(V, V)], c: C, from: f32) {
    let n = tr.len() - 1;
    for k in (0..n).rev() {
        let (a, b) = (tr[k], tr[k + 1]);
        let i = |q: (V, V), t: f32| (lerp(q.0.0, q.1.0, t), lerp(q.0.1, q.1.1, t));
        let u = 1. - k as f32 / n as f32;
        let f = from + (1. - u) * (1. - from) * 0.8;
        // Older parts break up into sparks instead of staying solid.
        let (o, d) = (a.0, (a.1.0 - a.0.0, a.1.1 - a.0.1));
        let len = d.0.hypot(d.1).max(1.);
        p.shape(bounds(&[i(a, f), i(a, 1.03), i(b, 1.03), i(b, f)]), |x, y| {
            let q = [i(a, f), i(a, 1.03), i(b, 1.03), i(b, f)];
            if !inside(&q, x, y) { return None; }
            let out = (x - o.0).hypot(y - o.1) / len;
            let streak = hash((out * len * 0.7) as i32, k as i32 / 2);
            (streak < u * (0.35 + 0.65 * ((out - f) / (1.03 - f)).clamp(0., 1.))).then(|| glow(mul(c, u * u * (0.5 + 0.5 * out)), 0.2 + u * 0.6))
        });
    }
}

fn bounds(q: &[V]) -> [f32; 4] {
    q.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)])
}
