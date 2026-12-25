//! The side panel: your Claude Code chats on this computer, so you know when to stop playing.
//!
//! Everything here only reads. Live status comes from `claude agents --json`. Titles and messages come from
//! the transcript files, whose format can change between Claude Code versions, so unknown lines are skipped.
use crate::gfx::{Cell, Screen};
use serde_json::Value;
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant, SystemTime};
use unicode_width::UnicodeWidthChar;

const SHOWN: usize = 9;
type Rgb = [u8; 3];
const INK: Rgb = [16, 12, 14];
const BONE: Rgb = [222, 208, 180];
const GOLD: Rgb = [205, 150, 66];
const DIM: Rgb = [128, 114, 100];
const CLAY: Rgb = [236, 140, 100];
const GREEN: Rgb = [130, 210, 130];
const RED: Rgb = [255, 96, 76];

#[derive(Clone, PartialEq, Debug)]
pub enum State { Working, NeedsYou, Done, Quiet }

#[derive(Clone, PartialEq, Debug)]
pub struct Chat { pub id: String, pub title: String, pub folder: String, pub state: State, pub when: SystemTime, pub said: Vec<(bool, String)> }

/// What one transcript says by itself.
#[derive(Clone, Default, Debug)]
struct Log { named: String, titled: String, first: String, cwd: String, said: Vec<(bool, String)>, ended: bool }

fn root() -> Option<PathBuf> {
    std::env::var_os("CLAUDE_CONFIG_DIR").filter(|d| !d.is_empty()).map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".claude")))
}

/// Keeps only characters that fill exactly one cell, so chat text can never send commands to the terminal.
fn clean(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() {
        if c.is_whitespace() { if !o.ends_with(' ') && !o.is_empty() { o.push(' '); } }
        else if c.width() == Some(1) { o.push(c); }
        else if c.width() == Some(2) { o.push('*'); }
    }
    o.truncate(o.trim_end().len());
    o
}

fn words(content: &Value) -> String {
    match content {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join(" "),
        _ => String::new(),
    }
}

/// A person's message inside the wrapper that Claude projects put around it, or nothing.
fn typed(body: &str) -> String {
    body.split("<message ").skip(1).filter_map(|m| {
        let (tag, rest) = m.split_once('>')?;
        if !tag.contains("from=\"human\"") { return None; }
        let text = rest.split_once("</message>")?.0;
        Some(text.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&"))
    }).last().unwrap_or_default()
}

fn absorb(log: &mut Log, line: &str) {
    let Ok(v) = serde_json::from_str::<Value>(line) else { return };
    let text = |k: &str| clean(v[k].as_str().unwrap_or(""));
    if log.cwd.is_empty() { log.cwd = text("cwd"); }
    match v["type"].as_str().unwrap_or("") {
        "custom-title" => log.named = text("customTitle"),
        "ai-title" => log.titled = text("aiTitle"),
        "system" if v["subtype"] == "turn_duration" => log.ended = true,
        kind @ ("user" | "assistant") => {
            if v["isSidechain"] == true || v["isMeta"] == true { return; }
            let me = kind == "user";
            let body = words(&v["message"]["content"]);
            log.ended = if me { body.starts_with("[Request interrupted") } else { matches!(v["message"]["stop_reason"].as_str(), Some("end_turn" | "stop_sequence")) };
            // Text in angle brackets was added by Claude Code. Only a person's message inside it was typed.
            let body = if me && body.trim_start().starts_with('<') { typed(&body) } else { body };
            if body.trim().is_empty() { return; }
            let body: String = clean(&body).chars().take(1500).collect();
            if me && log.first.is_empty() { log.first = body.clone(); }
            log.said.push((me, body));
            if log.said.len() > 12 { log.said.remove(0); }
        }
        _ => {}
    }
}

/// Reads the start of a transcript for its first prompt and the end for its latest messages.
fn read_log(path: &Path) -> std::io::Result<Log> {
    let mut f = std::fs::File::open(path)?;
    let len = f.metadata()?.len();
    let mut log = Log::default();
    let mut part = |from: u64, n: u64| -> std::io::Result<String> {
        let mut b = vec![];
        f.seek(SeekFrom::Start(from))?;
        (&mut f).take(n).read_to_end(&mut b)?;
        Ok(String::from_utf8_lossy(&b).into_owned())
    };
    const HEAD: u64 = 256 << 10;
    let head = part(0, HEAD)?;
    for l in head.lines() { absorb(&mut log, l); }
    if len <= HEAD { return Ok(log); }
    // One tool result can be huge, so look further back until some conversation shows up.
    for back in [512u64 << 10, 8 << 20] {
        let from = len.saturating_sub(back);
        let tail = part(from, back)?;
        let mut t = Log { cwd: log.cwd.clone(), named: log.named.clone(), titled: log.titled.clone(), first: log.first.clone(), ..Log::default() };
        for l in tail.lines().skip((from > 0) as usize) { absorb(&mut t, l); }
        let found = t.said.len() >= 2;
        if found || back >= len || back == 8 << 20 { return Ok(t); }
    }
    Ok(log)
}

/// Asks Claude Code which sessions are running. None when it can't say.
fn live() -> Option<HashMap<String, (State, String, String)>> {
    let mut child = Command::new("claude").args(["agents", "--json", "--all"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut pipe = child.stdout.take()?;
    let reader = std::thread::spawn(move || { let mut s = String::new(); let _ = pipe.read_to_string(&mut s); s });
    let t = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if t.elapsed() < Duration::from_secs(15) => std::thread::sleep(Duration::from_millis(40)),
            _ => { let _ = child.kill(); let _ = child.wait(); return None; }
        }
    }
    parse_live(&reader.join().ok()?)
}
fn parse_live(s: &str) -> Option<HashMap<String, (State, String, String)>> {
    let v: Value = serde_json::from_str(s).ok()?;
    Some(v.as_array()?.iter().filter_map(|e| {
        let get = |k: &str| e[k].as_str().unwrap_or("");
        let state = match (get("state"), get("status")) {
            ("blocked", _) | (_, "waiting") => State::NeedsYou,
            ("done", _) => State::Done,
            ("failed" | "stopped", _) => State::Quiet,
            ("working", _) | (_, "busy") => State::Working,
            (_, "idle") => State::Done,
            _ => State::Quiet,
        };
        Some((e["sessionId"].as_str()?.to_string(), (state, clean(get("name")), clean(get("cwd")))))
    }).collect())
}

fn scan(root: &Path, live: &HashMap<String, (State, String, String)>, cache: &mut HashMap<PathBuf, (SystemTime, u64, Log)>) -> Vec<Chat> {
    let mut files = vec![];
    for dir in std::fs::read_dir(root.join("projects")).into_iter().flatten().flatten() {
        for f in std::fs::read_dir(dir.path()).into_iter().flatten().flatten() {
            let p = f.path();
            let plain = p.extension().is_some_and(|e| e == "jsonl") && !p.file_stem().is_some_and(|s| s.to_string_lossy().contains(".orphaned-"));
            if let (true, Ok(m)) = (plain, f.metadata()) { files.push((m.modified().unwrap_or(SystemTime::UNIX_EPOCH), m.len(), p)); }
        }
    }
    files.sort_by(|a, b| b.0.cmp(&a.0));
    let mut chats = vec![];
    for (when, len, path) in files {
        if chats.len() == SHOWN { break; }
        if !cache.get(&path).is_some_and(|c| c.0 == when && c.1 == len) {
            let Ok(log) = read_log(&path) else { continue };
            cache.insert(path.clone(), (when, len, log));
        }
        let log = &cache[&path].2;
        if log.said.is_empty() { continue; }
        let id = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let now = live.get(&id);
        // Chats Claude Code doesn't list, such as the desktop app's, are judged by their transcript.
        let within = |s| when.elapsed().map_or(true, |a| a < Duration::from_secs(s));
        let state = now.map_or(if log.ended && within(300) { State::Done } else if !log.ended && within(900) { State::Working } else { State::Quiet }, |n| n.0.clone());
        let title = [&log.named, &log.titled, &log.first].into_iter().find(|t| !t.is_empty()).cloned().or(now.map(|n| n.1.clone())).filter(|t| !t.is_empty()).unwrap_or_else(|| "Untitled chat".into());
        let folder = log.cwd.rsplit('/').next().unwrap_or("").to_string();
        chats.push(Chat { id, title, folder, state, when, said: log.said.clone() });
    }
    chats
}

/// The chats that just finished or stopped to ask something.
fn news(old: &[Chat], new: &[Chat]) -> Option<(State, String)> {
    new.iter().find(|c| matches!(c.state, State::Done | State::NeedsYou) && old.iter().any(|o| o.id == c.id && o.state == State::Working)).map(|c| (c.state.clone(), c.title.clone()))
}

pub struct Panel {
    pub open: bool, chats: Vec<Chat>, pick: Option<String>, from: Option<Receiver<Vec<Chat>>>, loaded: bool, alert: Option<(State, String, Instant)>, drawn: Vec<Cell>, checked: Instant,
}
impl Panel {
    /// Starts watching in the background, so reading files never slows the game.
    pub fn new(watch: bool) -> Panel {
        let from = root().filter(|_| watch).map(|root| {
            let (tx, rx) = channel();
            std::thread::spawn(move || {
                let (mut cache, mut states, mut asked) = (HashMap::new(), HashMap::new(), None::<Instant>);
                loop {
                    if tx.send(scan(&root, &states, &mut cache)).is_err() { return; }
                    // Starting `claude` costs some processor time, so ask less often than files are checked.
                    if asked.is_none_or(|t| t.elapsed() > Duration::from_secs(6)) {
                        if let Some(s) = live() { states = s; }
                        asked = Some(Instant::now());
                    } else { std::thread::sleep(Duration::from_millis(1500)); }
                }
            });
            rx
        });
        Panel { open: false, chats: vec![], pick: None, from, loaded: false, alert: None, drawn: vec![], checked: Instant::now() }
    }
    /// Panel width in columns. The game takes the rest.
    pub fn width(&self, cols: usize) -> usize { if !self.open { 0 } else { (cols * 26 / 100).clamp(30, 64).min(cols.saturating_sub(60)) } }
    pub fn choose(&mut self, n: usize) { if let Some(c) = self.chats.get(n) { self.pick = Some(c.id.clone()); self.drawn.clear(); } }
    pub fn redraw(&mut self) { self.drawn.clear(); }
    /// Takes in new results. True when Claude just finished or needs an answer.
    pub fn update(&mut self) -> bool {
        let mut rang = false;
        while let Some(new) = self.from.as_ref().and_then(|r| r.try_recv().ok()) {
            if let Some((s, t)) = news(&self.chats, &new) { self.alert = Some((s, t, Instant::now())); rang = true; }
            (self.chats, self.loaded) = (new, true);
        }
        if self.alert.as_ref().is_some_and(|a| a.2.elapsed() > Duration::from_secs(9)) { self.alert = None; }
        rang
    }
    /// A banner over the game, shown even while the panel is closed.
    pub fn banner(&self, sc: &mut Screen) {
        let Some((state, title, at)) = &self.alert else { return };
        let (head, col) = if *state == State::NeedsYou { ("CLAUDE NEEDS YOU", RED) } else { ("CLAUDE IS DONE", GREEN) };
        let title = cut(title, sc.cols.saturating_sub(40).min(60));
        let s = format!("  {head}  |  {title}  ");
        let (w, x) = (s.chars().count() as i32, (sc.cols as i32 - s.chars().count() as i32) / 2);
        let edge = if at.elapsed().as_millis() / 400 % 2 == 0 { col } else { GOLD };
        for y in 8..11 { for i in 0..w { sc.put(x + i, y, if y == 9 { ' ' } else { '=' }, edge, Some(INK)); } }
        for (i, c) in s.chars().enumerate() { sc.put(x + i as i32, 9, c, if i < head.len() + 3 { col } else { BONE }, Some(INK)); }
    }
    fn paint(&self, w: usize, h: usize) -> Vec<Cell> {
        let mut g = vec![Cell { ch: ' ', fg: BONE, bg: INK }; w * h];
        let mut put = |x: usize, y: usize, s: &str, fg: Rgb, bg: Rgb| for (i, ch) in s.chars().enumerate() { if x + i < w && y < h { g[y * w + x + i] = Cell { ch, fg, bg }; } };
        for y in 0..h { put(0, y, "|", GOLD, INK); }
        put(3, 1, "C L A U D E   C H A T S", CLAY, INK);
        put(3, 2, &"-".repeat(w.saturating_sub(5)), GOLD, INK);
        if self.chats.is_empty() {
            let s = if self.from.is_none() { "Chats are turned off." } else if self.loaded { "No Claude Code chats found on this computer yet." } else { "Looking for your chats..." };
            for (i, l) in wrap(s, w - 6).iter().enumerate() { put(3, 4 + i, l, DIM, INK); }
        }
        let room = w.saturating_sub(5);
        let pick = self.pick.as_ref().and_then(|p| self.chats.iter().position(|c| c.id == *p)).unwrap_or(0);
        let list = self.chats.len().min(h.saturating_sub(16) / 3);
        let mut y = 4;
        for (i, c) in self.chats.iter().take(list).enumerate() {
            let bg = if i == pick { [46, 28, 26] } else { INK };
            for k in 0..2 { put(2, y + k, &" ".repeat(w.saturating_sub(3)), BONE, bg); }
            let (mark, name, col) = match c.state { State::Working => ('*', "working", CLAY), State::NeedsYou => ('!', "needs you", RED), State::Done => ('+', "your turn", GREEN), State::Quiet => ('.', "", DIM) };
            put(3, y, &format!("{} {mark} ", i + 1), col, bg);
            put(7, y, &cut(&c.title, room.saturating_sub(5)), if c.state == State::Quiet { [176, 164, 144] } else { BONE }, bg);
            let mut sub = ago(c.when);
            if !name.is_empty() { sub = format!("{name}, {sub}"); }
            put(7, y + 1, &sub, if name.is_empty() { DIM } else { col }, bg);
            let used = 9 + sub.chars().count();
            let left = (w - 1).saturating_sub(used + 1);
            if left > 5 { put(used, y + 1, &cut(&c.folder, left), DIM, bg); }
            y += 3;
        }
        // The rest of the panel shows the newest messages of the chosen chat that fit.
        if let Some(c) = self.chats.get(pick) {
            put(3, y, &"-".repeat(room), GOLD, INK);
            let (top, bottom) = (y + 2, h.saturating_sub(4));
            let mut lines: Vec<(String, Rgb)> = vec![];
            for (me, s) in &c.said {
                lines.push(((if *me { "YOU" } else { "CLAUDE" }).into(), if *me { GOLD } else { CLAY }));
                let mut l = wrap(s, room);
                if l.len() > 12 { l.truncate(12); l[11] = cut(&(l[11].clone() + " ..."), room); }
                lines.extend(l.into_iter().map(|l| (l, if *me { [196, 178, 146] } else { BONE })));
                lines.push((String::new(), BONE));
            }
            let space = bottom.saturating_sub(top);
            for (i, (l, col)) in lines.iter().skip(lines.len().saturating_sub(space)).take(space).enumerate() { put(3, top + i, l, *col, INK); }
        }
        put(3, h - 2, "1-9 pick   TAB close", DIM, INK);
        g
    }
    /// Escape codes that draw the panel to the right of the game, only when something in it changed.
    pub fn encode(&mut self, x0: usize, w: usize, h: usize, look: &Screen) -> Option<String> {
        use std::fmt::Write;
        if w == 0 || (!self.drawn.is_empty() && self.checked.elapsed() < Duration::from_millis(400)) { return None; }
        self.checked = Instant::now();
        let g = self.paint(w, h);
        if g == self.drawn { return None; }
        let (mut o, mut was) = (String::new(), None);
        let whole = self.drawn.len() != g.len();
        for y in 0..h {
            let row = y * w..(y + 1) * w;
            if !whole && self.drawn[row.clone()] == g[row.clone()] { continue; }
            let _ = write!(o, "\x1b[{};{}H", y + 1, x0 + 1);
            for c in &g[row] {
                if was != Some((c.fg, c.bg)) { o.push_str(&look.colours(c.fg, c.bg)); was = Some((c.fg, c.bg)); }
                o.push(c.ch);
            }
        }
        self.drawn = g;
        Some(o)
    }
    /// The panel's cells, for the scripted test mode.
    pub fn cells(&self, w: usize, h: usize) -> Vec<Cell> { self.paint(w, h) }
    /// Waits for the first full reading, for the scripted test mode.
    pub fn wait(&mut self) { if let Some(r) = &self.from { for _ in 0..2 { if let Ok(c) = r.recv() { self.chats = c; self.loaded = true; } } } }
}

fn cut(s: &str, n: usize) -> String {
    if s.chars().count() <= n { return s.into(); }
    if n < 4 { return s.chars().take(n).collect(); }
    s.chars().take(n - 3).collect::<String>().trim_end().to_string() + "..."
}
fn wrap(s: &str, w: usize) -> Vec<String> {
    let w = w.max(1);
    let (mut out, mut line, mut n) = (vec![], String::new(), 0);
    for word in s.split_whitespace() {
        let mut word: Vec<char> = word.chars().collect();
        if n > 0 && n + 1 + word.len() > w { out.push(std::mem::take(&mut line)); n = 0; }
        if n > 0 { line.push(' '); n += 1; }
        while word.len() > w { let rest = word.split_off(w); out.push(word.iter().collect()); word = rest; }
        line.extend(&word); n += word.len();
    }
    if n > 0 { out.push(line); }
    out
}
fn ago(t: SystemTime) -> String {
    let s = t.elapsed().map_or(0, |d| d.as_secs());
    match s { 0..=59 => "just now".into(), 60..=3599 => format!("{}m ago", s / 60), 3600..=86399 => format!("{}h ago", s / 3600), _ => format!("{}d ago", s / 86400) }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn log(lines: &[&str]) -> Log { let mut l = Log::default(); for s in lines { absorb(&mut l, s); } l }

    #[test]
    fn reads_a_conversation() {
        let l = log(&[
            r#"{"type":"user","cwd":"/w/shop","message":{"content":"fix the cart"}}"#,
            r#"{"type":"assistant","message":{"stop_reason":"tool_use","content":[{"type":"tool_use","name":"Bash"}]}}"#,
            r#"{"type":"user","message":{"content":[{"type":"tool_result","content":"secret"}]}}"#,
            r#"{"type":"user","isMeta":true,"message":{"content":"hidden"}}"#,
            r#"{"type":"user","message":{"content":"<command-name>/clear</command-name>"}}"#,
            "half a li",
            r#"{"type":"ai-title","aiTitle":"Fix the cart"}"#,
            r#"{"type":"assistant","message":{"stop_reason":"end_turn","content":[{"type":"text","text":"Done.\n\nIt works."}]}}"#,
        ]);
        assert_eq!(l.said, vec![(true, "fix the cart".into()), (false, "Done. It works.".into())]);
        assert_eq!((l.titled.as_str(), l.cwd.as_str(), l.ended), ("Fix the cart", "/w/shop", true));
    }
    #[test]
    fn finds_messages_from_projects() {
        let l = log(&[
            r#"{"type":"user","message":{"content":"<wake reason=\"mention\">\n<message trigger=\"true\" from=\"human\" id=\"x\">make it 2 &gt; 1</message><system-note>no</system-note></wake>"}}"#,
            r#"{"type":"user","message":{"content":"<wake><message from=\"bot\">skip me</message></wake>"}}"#,
        ]);
        assert_eq!((l.first.as_str(), l.said.len()), ("make it 2 > 1", 1));
    }
    #[test]
    fn a_running_tool_is_not_finished() {
        assert!(!log(&[r#"{"type":"assistant","message":{"stop_reason":"end_turn","content":"hi"}}"#, r#"{"type":"user","message":{"content":[{"type":"tool_result"}]}}"#]).ended);
    }
    #[test]
    fn chat_text_cannot_control_the_terminal() {
        assert_eq!(clean("a\x1b[2J\x07b\u{200b}\u{9b}c 漢"), "a[2Jbc *");
        assert!(wrap(&"x".repeat(50), 20).iter().all(|l| l.chars().count() <= 20));
    }
    #[test]
    fn live_states() {
        let m = parse_live(r#"[{"sessionId":"a","status":"busy"},{"sessionId":"b","status":"waiting","waitingFor":"permission prompt"},{"sessionId":"c","status":"idle"},{"sessionId":"d","state":"blocked"},{"kind":"x"}]"#).unwrap();
        assert_eq!([&m["a"].0, &m["b"].0, &m["c"].0, &m["d"].0], [&State::Working, &State::NeedsYou, &State::Done, &State::NeedsYou]);
        assert!(parse_live("oops").is_none());
    }
    #[test]
    fn alerts_only_when_work_ends() {
        let c = |s: State| vec![Chat { id: "a".into(), title: "t".into(), folder: String::new(), state: s, when: SystemTime::now(), said: vec![] }];
        assert!(news(&c(State::Working), &c(State::Done)).is_some());
        assert!(news(&c(State::Working), &c(State::NeedsYou)).is_some());
        assert!(news(&c(State::Quiet), &c(State::Done)).is_none() && news(&[], &c(State::Done)).is_none());
    }
}
