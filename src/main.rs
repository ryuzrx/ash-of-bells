mod actors;
mod chats;
mod game;
mod gfx;
mod glyphs;
mod keys;
mod world;

use crossterm::{cursor, event::*, execute, style::ResetColor, terminal::*};
use game::{Game, Input, Key};
use gfx::Screen;
use std::io::{self, Write};
use std::time::{Duration, Instant};

static PUSHED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
const STEP: Duration = Duration::from_nanos(16_666_667);

fn key_of(c: KeyCode) -> Option<Key> {
    Some(match c {
        KeyCode::Left => Key::Left,
        KeyCode::Right => Key::Right,
        KeyCode::Up => Key::Jump,
        KeyCode::Enter => Key::Start,
        KeyCode::Char(c) => match c.to_ascii_lowercase() {
            'a' => Key::Left, 'd' => Key::Right, ' ' | 'w' => Key::Jump, 'j' => Key::Attack, 'k' => Key::Parry,
            'l' => Key::Dodge, 'e' => Key::Execute, 'f' => Key::Heal, 'i' => Key::Cast,
            _ => return None,
        },
        _ => return None,
    })
}

fn restore() {
    let mut o = io::stdout();
    if PUSHED.load(std::sync::atomic::Ordering::Relaxed) { let _ = execute!(o, PopKeyboardEnhancementFlags); }
    let _ = execute!(o, ResetColor, EnableLineWrap, cursor::Show, DisableFocusChange, LeaveAlternateScreen);
    let _ = disable_raw_mode();
}

fn apple_terminal() -> bool { std::env::var("TERM_PROGRAM").is_ok_and(|v| v == "Apple_Terminal") }
/// Apple's Terminal shows 24-bit colour only from macOS 26.
fn apple_256() -> bool {
    let v = std::process::Command::new("/usr/bin/sw_vers").arg("-productVersion").output();
    let major = v.ok().and_then(|o| String::from_utf8_lossy(&o.stdout).split('.').next().and_then(|s| s.trim().parse::<u32>().ok()));
    major.is_some_and(|m| m < 26)
}
fn new_screen(c: usize, r: usize, pure: bool, low: bool, apple: bool) -> Screen {
    let mut s = Screen::new(c, r, pure);
    if low { s.use_256(); }
    s.sync = !apple;
    s
}
/// Sends a frame. With `wait`, returns once the terminal has read all of it, so frames never pile up.
fn send(out: &mut io::Stdout, data: &str, wait: bool) -> io::Result<()> {
    out.write_all(data.as_bytes())?;
    out.flush()?;
    if wait { let _ = cursor::position(); }
    Ok(())
}

/// Plays a fixed scene in this terminal at each quality level and saves the real speeds.
fn bench(path: &str, low: bool) -> io::Result<()> {
    let apple = apple_terminal();
    enable_raw_mode()?;
    let mut out = io::stdout();
    execute!(out, SetSize(240, 67), EnterAlternateScreen, cursor::Hide, DisableLineWrap)?;
    std::thread::sleep(Duration::from_millis(700));
    let (c, r) = size()?;
    let (c, r) = (c as usize, r as usize);
    let mut rep = format!("{c} x {r}, apple {apple}, 256 colours {low}, TERM_PROGRAM_VERSION {:?}, COLORTERM {:?}\n", std::env::var("TERM_PROGRAM_VERSION").ok(), std::env::var("COLORTERM").ok());
    // First, what drives the cost? Fill the screen with colour runs of different lengths.
    let line = |ms: &mut Vec<f32>| {
        let mean = ms.iter().sum::<f32>() / ms.len() as f32;
        let slow = ms.iter().filter(|m| **m > 40.).count();
        ms.sort_by(f32::total_cmp);
        format!("mean {mean:.1} ms, median {:.1}, worst {:.0}, {slow} of {} over 40 ms", ms[ms.len() / 2], ms[ms.len() - 1], ms.len())
    };
    for (name, run, part, kind) in [("runs of 1", 1, 1, 0), ("runs of 2", 2, 1, 0), ("runs of 4", 4, 1, 0), ("runs of 8", 8, 1, 0), ("one colour", 999, 1, 0), ("runs of 4, quarter of rows", 4, 4, 0), ("runs of 4 with backgrounds", 4, 1, 1), ("half blocks, runs of 4", 4, 1, 2)] {
        let mut ms = vec![];
        for f in 0..36usize {
            let mut d = String::new();
            for y in (0..r).step_by(part) {
                d += &format!("\x1b[{};1H\x1b[40m", y + 1);
                for x in 0..c {
                    if x % run == 0 {
                        let v = (x * 7 + y * 13 + f * 29) % 200 + 40;
                        d += &format!("\x1b[38;2;{};{};{}m", v, v / 2 + (f * 5) % 60, 90);
                        if kind > 0 { d += &format!("\x1b[48;2;{};{};{}m", v / 4, 20, 240 - v); }
                    }
                    d.push(if kind == 2 { '▀' } else { (33 + ((x * 31 + y * 17 + f * 7) % 90) as u8) as char });
                }
            }
            let t = Instant::now();
            send(&mut out, &d, true)?;
            ms.push(t.elapsed().as_secs_f32() * 1e3);
        }
        rep += &format!("{name}: {}\n", line(&mut ms));
    }
    for level in 0..6 {
        let (mut sc, mut g, mut inp) = (new_screen(c, r, false, low, apple), Game::new(c, r), Input::default());
        sc.level = level;
        g.title = false;
        for (name, n) in [("running", 90), ("fighting", 90)] {
            if name == "running" { inp.press(Key::Right); } else { inp.release(Key::Right); }
            let (mut ms, mut bytes) = (vec![], 0);
            for i in 0..n {
                if name == "fighting" && i % 9 == 0 { inp.press(Key::Attack); }
                g.step(&mut inp);
                let t = Instant::now();
                g.draw(&mut sc);
                let d = sc.encode();
                bytes += d.len();
                send(&mut out, d, true)?;
                ms.push(t.elapsed().as_secs_f32() * 1e3);
            }
            rep += &format!("level {level} {name}: {}, {:.0} KB per frame\n", line(&mut ms), bytes as f32 / n as f32 / 1e3);
        }
    }
    restore();
    print!("{rep}");
    std::fs::write(path, rep)
}

fn play(pure: bool, low: bool, boss: bool, chats: bool) -> io::Result<()> {
    let apple = apple_terminal();
    enable_raw_mode()?;
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |i| { restore(); hook(i); }));
    let mut out = io::stdout();
    execute!(out, EnterAlternateScreen, cursor::Hide, DisableLineWrap, EnableFocusChange)?;
    // Modern terminals report key releases. Others fall back to timing.
    let releases = !apple && supports_keyboard_enhancement().unwrap_or(false);
    if releases {
        execute!(out, PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES | KeyboardEnhancementFlags::REPORT_EVENT_TYPES | KeyboardEnhancementFlags::REPORT_ALL_KEYS_AS_ESCAPE_CODES))?;
        PUSHED.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    let (c, r) = size()?;
    let (mut c, mut r) = (c.max(60) as usize, r.max(24) as usize);
    // `c` is the game's share of the columns; the chat panel takes the rest.
    let (mut panel, mut side) = (chats::Panel::new(chats), 0);
    let mut screen = new_screen(c, r, pure, low, apple);
    // Quality follows the measured cost of a frame, checked every half second.
    let (mut level, mut cost, mut checked, mut calm) = (if apple { 1 } else { 0 }, 10f32, Instant::now(), 0);
    let mut game = Game::new(c, r);
    if boss { game.at_boss(); }
    let mut inp = Input::default();
    // `watched` keys are followed by asking the Mac. `asking` turns on once that is seen to work.
    let (mut watched, mut asking) = ([None::<u16>; 10], false);
    let mut until: [Option<Instant>; 10] = [None; 10];
    let (mut last, mut owed) = (Instant::now(), Duration::ZERO);
    let (mut stats, mut frames, mut bytes, mut mark, mut line) = (false, 0u32, 0usize, Instant::now(), String::new());
    let mut resized = false;
    loop {
        while poll(Duration::ZERO)? {
            match read()? {
                Event::Key(k) => {
                    let down = k.kind != KeyEventKind::Release;
                    if k.kind == KeyEventKind::Press {
                        match k.code {
                            KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
                            KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => return Ok(()),
                            KeyCode::Char('p') => game.paused = !game.paused,
                            KeyCode::Char('t') => stats = !stats,
                            KeyCode::Tab => { panel.open = !panel.open; resized = true; }
                            KeyCode::Char(n @ '1'..='9') => panel.choose(n as usize - '1' as usize),
                            _ => {}
                        }
                    }
                    if let Some(key) = key_of(k.code) {
                        let i = key as usize;
                        if !down { inp.release(key); }
                        else if k.kind == KeyEventKind::Press {
                            if !releases {
                                let code = keys::mac_code(k.code);
                                let down = code.is_some_and(keys::is_down);
                                asking |= down;
                                if asking && watched[i].is_some() { continue; }
                                if down { watched[i] = code; until[i] = None; }
                                else {
                                    // Already up again means a quick tap; otherwise guess from key repeat.
                                    let ms = if asking { 40 } else if inp.held[i] { 110 } else { 420 };
                                    until[i] = Some(Instant::now() + Duration::from_millis(ms));
                                }
                                if !asking && key == Key::Left { inp.release(Key::Right); }
                                if !asking && key == Key::Right { inp.release(Key::Left); }
                            }
                            inp.press(key);
                        }
                    }
                }
                Event::Resize(..) => resized = true,
                Event::FocusLost => { inp.held = [false; 10]; watched = [None; 10]; if !game.title { game.paused = true; } }
                _ => {}
            }
        }
        if !releases {
            for i in 0..10 { if watched[i].is_some_and(|k| !keys::is_down(k)) { watched[i] = None; inp.held[i] = false; } }
            for i in 0..10 { if until[i].is_some_and(|t| t < Instant::now()) { until[i] = None; inp.held[i] = false; } }
        }
        if std::mem::take(&mut resized) {
            let (nc, nr) = size()?;
            let (nc, nr) = (nc.max(60) as usize, nr.max(24) as usize);
            side = panel.width(nc);
            let nc = nc - side;
            panel.redraw();
            if (nc, nr) != (c, r) {
                (c, r) = (nc, nr);
                screen = new_screen(c, r, pure, low, apple);
                game.resize(c, r);
                last = Instant::now();
            }
            execute!(out, Clear(ClearType::All))?;
        }
        let now = Instant::now();
        owed += now - last;
        last = now;
        // If the terminal falls behind, skip drawing rather than slow the game down.
        owed = owed.min(STEP * 5);
        if owed < STEP { std::thread::sleep(STEP - owed); continue; }
        while owed >= STEP { game.step(&mut inp); owed -= STEP; }
        let began = Instant::now();
        screen.level = level;
        game.draw(&mut screen);
        let rang = panel.update();
        panel.banner(&mut screen);
        if stats { let y = screen.rows as i32 - 1; screen.text(2, y, &line, [140, 220, 140]); }
        let data = screen.encode();
        bytes += data.len();
        send(&mut out, data, apple)?;
        if let Some(p) = panel.encode(c, side, r, &screen) { bytes += p.len(); send(&mut out, &p, apple)?; }
        // One soft bell when Claude finishes; terminals can turn it into a badge.
        if rang { send(&mut out, "\x07", false)?; }
        cost += (began.elapsed().as_secs_f32() * 1e3 - cost) * 0.12;
        if checked.elapsed().as_millis() >= 500 {
            checked = Instant::now();
            calm = if cost < 9. { calm + 1 } else { 0 };
            if cost > 15. && level < 5 { level += 1; } else if calm >= 8 && level > 0 { level -= 1; calm = 0; }
        }
        frames += 1;
        if mark.elapsed().as_secs_f32() >= 1. {
            let s = mark.elapsed().as_secs_f32();
            line = format!("{:.0} fps  {:.1} MB/s  {} x {}  quality {}/6  key holding: {}", frames as f32 / s, bytes as f32 / s / 1e6, c, r, 6 - level, if releases { "terminal" } else if asking { "mac" } else { "timed" });
            (frames, bytes, mark) = (0, 0, Instant::now());
        }
    }
}

/// Plays a scripted fight without a terminal and saves chosen frames, for testing.
/// Script items look like "120+d" (press), "180-d" (release), "200!" (save a frame).

fn script(cols: usize, rows: usize, items: &[String], pure: bool, low: bool, level: usize, boss: bool) {
    let mut ev: Vec<(u64, char, String)> = items.iter().map(|s| {
        let i = s.find(['+', '-', '!']).expect("script item needs + - or !");
        (s[..i].parse().expect("tick"), s.as_bytes()[i] as char, s[i + 1..].to_string())
    }).collect();
    ev.sort_by_key(|e| e.0);
    let end = ev.last().map_or(0, |e| e.0);
    let t0 = Instant::now();
    // With --chats, the saved frames include the side panel.
    let (mut panel, full) = (chats::Panel::new(std::env::args().any(|a| a == "--chats")), cols);
    if std::env::args().any(|a| a == "--chats") { panel.open = true; panel.wait(); }
    let side = panel.width(cols);
    let cols = cols - side;
    let (mut sc, mut g, mut inp) = (new_screen(cols, rows, pure, low, false), Game::new(cols, rows), Input::default());
    sc.level = level;
    if boss { g.at_boss(); }
    eprintln!("setup {:?}", t0.elapsed());
    let (mut spent, mut bytes, mut peak) = (Duration::ZERO, 0, 0);
    let mut k = 0;
    for t in 1..=end {
        let mut save = None;
        while k < ev.len() && ev[k].0 == t {
            let e = &ev[k];
            let code = if e.2 == "enter" { KeyCode::Enter } else if e.2 == "space" { KeyCode::Char(' ') } else { KeyCode::Char(e.2.chars().next().unwrap_or('?')) };
            match (e.1, key_of(code)) { ('+', Some(key)) => inp.press(key), ('-', Some(key)) => inp.release(key), _ => save = Some(e.2.clone()) }
            k += 1;
        }
        if std::env::args().any(|a| a == "--bot") && !g.title { g.bot(&mut inp); }
        g.step(&mut inp);
        let a = Instant::now();
        g.draw(&mut sc);
        let n = sc.encode().len();
        spent += a.elapsed();
        bytes += n; if t > 1 { peak = peak.max(n); }
        if let Some(name) = save {
            let mut f = format!("{full} {rows}\n");
            let extra = panel.cells(side, rows);
            let all = (0..rows).flat_map(|y| sc.cells[y * cols..(y + 1) * cols].iter().chain(&extra[y * side..(y + 1) * side]));
            for c in all { let c = sc.shown(*c); f += &format!("{} {} {} {} {} {} {}\n", c.ch as u32, c.fg[0], c.fg[1], c.fg[2], c.bg[0], c.bg[1], c.bg[2]); }
            std::fs::write(format!("shot_{name}.txt"), f).expect("write frame");
            eprintln!("t{t} {name}: hero {:.0},{:.0} {:?} hp {:.0} fervour {:.0} | {}", g.hero.x, g.hero.y, g.hero.st, g.hero.hp, g.hero.fervour, g.wardens.iter().map(|w| format!("{:.0} {:?} {:.0}", w.x, w.st, w.hp)).collect::<Vec<_>>().join(" / ") + &format!(" | boss {:.0} {:?} {:.0}", g.boss.x, g.boss.st, g.boss.hp));
        }
    }
    eprintln!("{end} frames: {:.2} ms each to draw, {:.0} KB average, {:.0} KB peak", spent.as_secs_f64() * 1e3 / end as f64, bytes as f64 / end as f64 / 1e3, peak as f64 / 1e3);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let pure = args.iter().any(|a| a == "--pure");
    if let Some(i) = args.iter().position(|a| a == "--script") {
        script(args[i + 1].parse().expect("columns"), args[i + 2].parse().expect("rows"), &args[i + 3..].iter().filter(|a| !a.starts_with("--")).cloned().collect::<Vec<_>>(), pure, args.iter().any(|a| a == "--256"), (1..6).find(|n| args.contains(&format!("--level{n}"))).unwrap_or(0), args.iter().any(|a| a == "--boss"));
        return;
    }
    let low = args.iter().any(|a| a == "--256") || (apple_terminal() && apple_256());
    if let Some(i) = args.iter().position(|a| a == "--bench") {
        if let Err(e) = bench(args.get(i + 1).map_or("bench.txt", |s| s), low) { restore(); eprintln!("Speed test stopped: {e}"); std::process::exit(1); }
        return;
    }
    let r = play(pure, low, args.iter().any(|a| a == "--boss"), !args.iter().any(|a| a == "--no-chats"));
    restore();
    if let Err(e) = r { eprintln!("The game stopped: {e}"); std::process::exit(1); }
}
