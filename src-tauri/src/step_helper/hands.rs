//! Notices the user's hands. The helper itself presses no key and moves no
//! mouse, so while it works every key, click and mouse move is the user's.

use std::time::Duration;

pub const LOOK_EVERY: Duration = Duration::from_millis(30);
/// A hand resting on the mouse can nudge it by a few pixels.
const NUDGE: i32 = 6;

/// What is held down now and where the mouse is; tests use made-up ones.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Input {
    pub keys: Vec<u8>,
    pub mouse: (i32, i32),
}

/// Compares with how it was when the helper started or went on.
pub struct Hands {
    mouse: (i32, i32),
    /// Still down from the shortcut that started it.
    held: Vec<u8>,
}

impl Hands {
    pub fn new(now: Input) -> Self {
        Self {
            mouse: now.mouse,
            held: now.keys,
        }
    }

    pub fn moved(&mut self, now: &Input) -> bool {
        self.held.retain(|key| now.keys.contains(key));
        let far = |a: i32, b: i32| (a - b).abs() > NUDGE;
        far(now.mouse.0, self.mouse.0)
            || far(now.mouse.1, self.mouse.1)
            || now.keys.iter().any(|key| !self.held.contains(key))
    }
}

#[cfg(windows)]
pub fn input() -> Input {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
    /// Belongs to no key; `target_window.rs` sends it to bring a window to
    /// the front.
    const NO_KEY: u8 = 0xE8;
    let mut at = POINT::default();
    let _ = unsafe { GetCursorPos(&mut at) };
    Input {
        keys: (1..255u8)
            .filter(|key| *key != NO_KEY && unsafe { GetAsyncKeyState(i32::from(*key)) } < 0)
            .collect(),
        mouse: (at.x, at.y),
    }
}

#[cfg(not(windows))]
pub fn input() -> Input {
    Input::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(keys: &[u8], mouse: (i32, i32)) -> Input {
        Input {
            keys: keys.to_vec(),
            mouse,
        }
    }

    #[test]
    fn any_key_click_or_mouse_move_counts() {
        let mut hands = Hands::new(input(&[], (500, 500)));
        assert!(!hands.moved(&input(&[], (503, 498))), "a nudge");
        assert!(hands.moved(&input(&[], (500, 520))));
        assert!(hands.moved(&input(&[0x41], (500, 500))), "a letter");
        assert!(hands.moved(&input(&[0x01], (500, 500))), "a click");
    }

    #[test]
    fn the_keys_that_started_it_count_once_they_were_let_go() {
        let mut hands = Hands::new(input(&[0x12, 0x44], (0, 0)));
        assert!(!hands.moved(&input(&[0x12, 0x44], (0, 0))));
        assert!(!hands.moved(&input(&[0x12], (0, 0))));
        assert!(hands.moved(&input(&[0x12, 0x44], (0, 0))), "pressed again");
    }
}
