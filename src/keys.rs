//! Apple's Terminal never says when a key goes up. On a Mac the system can be
//! asked whether a key is down, so the game asks about its own keys, and only
//! about ones the terminal has just reported as pressed.
use crossterm::event::KeyCode;

#[cfg(target_os = "macos")]
#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn CGEventSourceKeyState(state: i32, key: u16) -> bool;
}

#[cfg(target_os = "macos")]
pub fn is_down(key: u16) -> bool {
    // State 0 is the combined state of the login session.
    unsafe { CGEventSourceKeyState(0, key) }
}
#[cfg(not(target_os = "macos"))]
pub fn is_down(_: u16) -> bool { false }

/// The Mac's number for each physical key the game uses.
pub fn mac_code(c: KeyCode) -> Option<u16> {
    Some(match c {
        KeyCode::Left => 123, KeyCode::Right => 124, KeyCode::Up => 126, KeyCode::Enter => 36,
        KeyCode::Char(c) => match c.to_ascii_lowercase() {
            'a' => 0, 'd' => 2, 'f' => 3, 'w' => 13, 'e' => 14, 'i' => 34, 'l' => 37, 'j' => 38, 'k' => 40, ' ' => 49,
            _ => return None,
        },
        _ => return None,
    })
}
