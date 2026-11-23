use serde_json::Value;

pub const ESCAPE: i32 = 1;
pub const BACKSPACE: i32 = 14;
pub const LEFT_CONTROL: i32 = 29;
pub const KEY_C: i32 = 46;
pub const KEY_V: i32 = 47;
pub const KEY_B: i32 = 48;
pub const RIGHT_SHIFT: i32 = 54;
pub const LEFT_ALT: i32 = 56;
pub const DELETE: i32 = 211;
pub const MOUSE_BASE: i32 = -100;
pub const MOUSE_BUTTONS: i32 = 16;

const LEGACY: [(&str, i32); 5] = [
    ("Left Alt", LEFT_ALT),
    ("C", KEY_C),
    ("V", KEY_V),
    ("Mouse 4", MOUSE_BASE + 3),
    ("Mouse 5", MOUSE_BASE + 4),
];

pub fn valid_code(code: i32) -> bool {
    (1..=255).contains(&code) || (MOUSE_BASE..MOUSE_BASE + MOUSE_BUTTONS).contains(&code)
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyBind {
    first: i32,
    second: i32,
}

impl KeyBind {
    pub const NONE: Self = Self {
        first: 0,
        second: 0,
    };

    pub const fn single(code: i32) -> Self {
        Self {
            first: code,
            second: 0,
        }
    }

    pub fn combo(first: i32, second: i32) -> Self {
        if first == second || second == 0 {
            Self::single(first)
        } else if first == 0 {
            Self::single(second)
        } else {
            Self { first, second }
        }
    }

    pub fn is_empty(self) -> bool {
        self.first == 0
    }

    pub fn trigger(self) -> i32 {
        if self.second != 0 {
            self.second
        } else {
            self.first
        }
    }

    pub fn modifier(self) -> Option<i32> {
        (self.second != 0).then_some(self.first)
    }

    pub fn codes(self) -> impl Iterator<Item = i32> {
        [self.first, self.second].into_iter().filter(|&c| c != 0)
    }

    pub fn pressed(self, code: i32, held: impl Fn(i32) -> bool) -> bool {
        !self.is_empty() && code == self.trigger() && self.modifier().is_none_or(held)
    }

    pub fn involves(self, code: i32) -> bool {
        code != 0 && self.codes().any(|c| c == code)
    }

    pub fn same_as(self, other: Self) -> bool {
        !self.is_empty() && self.trigger() == other.trigger() && self.modifier() == other.modifier()
    }

    pub fn to_json(self) -> Value {
        Value::from(self.codes().collect::<Vec<_>>())
    }

    pub fn from_json(value: &Value) -> Option<Self> {
        if let Some(name) = value.as_str() {
            return LEGACY
                .iter()
                .find(|(legacy, _)| *legacy == name)
                .map(|&(_, code)| Self::single(code));
        }
        let codes = value.as_array()?;
        if codes.len() > 2 {
            return None;
        }
        let mut parsed = [0; 2];
        for (slot, code) in parsed.iter_mut().zip(codes) {
            let code = i32::try_from(code.as_i64()?).ok()?;
            if !valid_code(code) {
                return None;
            }
            *slot = code;
        }
        Some(Self::combo(parsed[0], parsed[1]))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capture {
    Waiting,
    Cancel,
    Clear,
    Set(KeyBind),
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct KeyCapture {
    pending: Option<i32>,
}

impl KeyCapture {
    pub fn pending(self) -> Option<i32> {
        self.pending
    }

    pub fn press(&mut self, code: i32) -> Capture {
        if code == ESCAPE {
            self.pending = None;
            return Capture::Cancel;
        }
        if !valid_code(code) {
            return Capture::Waiting;
        }
        match self.pending {
            None if matches!(code, BACKSPACE | DELETE) => Capture::Clear,
            None => {
                self.pending = Some(code);
                Capture::Waiting
            }
            Some(first) if first == code => Capture::Waiting,
            Some(first) => {
                self.pending = None;
                Capture::Set(KeyBind::combo(first, code))
            }
        }
    }

    pub fn release(&mut self, code: i32) -> Capture {
        if self.pending == Some(code) {
            self.pending = None;
            Capture::Set(KeyBind::single(code))
        } else {
            Capture::Waiting
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_single_key_is_set_on_release() {
        let mut capture = KeyCapture::default();
        assert_eq!(capture.press(KEY_C), Capture::Waiting);
        assert_eq!(capture.pending(), Some(KEY_C));
        assert_eq!(capture.release(KEY_C), Capture::Set(KeyBind::single(KEY_C)));
        assert_eq!(capture.pending(), None);
    }

    #[test]
    fn a_second_key_while_the_first_is_held_makes_a_combo() {
        let mut capture = KeyCapture::default();
        capture.press(LEFT_CONTROL);
        assert_eq!(capture.press(LEFT_CONTROL), Capture::Waiting);
        let bind = KeyBind::combo(LEFT_CONTROL, KEY_C);
        assert_eq!(capture.press(KEY_C), Capture::Set(bind));
        assert_eq!(capture.release(LEFT_CONTROL), Capture::Waiting);
        assert_eq!(bind.modifier(), Some(LEFT_CONTROL));
        assert_eq!(bind.trigger(), KEY_C);
        let mouse = MOUSE_BASE + 3;
        capture.press(KEY_V);
        assert_eq!(
            capture.press(mouse),
            Capture::Set(KeyBind::combo(KEY_V, mouse))
        );
    }

    #[test]
    fn escape_cancels_and_backspace_or_delete_clear() {
        let mut capture = KeyCapture::default();
        assert_eq!(capture.press(ESCAPE), Capture::Cancel);
        capture.press(LEFT_ALT);
        assert_eq!(capture.press(ESCAPE), Capture::Cancel);
        assert_eq!(capture.release(LEFT_ALT), Capture::Waiting);
        assert_eq!(capture.press(BACKSPACE), Capture::Clear);
        assert_eq!(capture.press(DELETE), Capture::Clear);
        capture.press(LEFT_ALT);
        assert_eq!(
            capture.press(DELETE),
            Capture::Set(KeyBind::combo(LEFT_ALT, DELETE))
        );
        assert_eq!(capture.press(0), Capture::Waiting);
        assert_eq!(capture.press(MOUSE_BASE - 1), Capture::Waiting);
    }

    #[test]
    fn combos_need_the_modifier_held() {
        let bind = KeyBind::combo(LEFT_CONTROL, KEY_C);
        assert!(bind.pressed(KEY_C, |c| c == LEFT_CONTROL));
        assert!(!bind.pressed(KEY_C, |_| false));
        assert!(!bind.pressed(LEFT_CONTROL, |_| true));
        assert!(bind.involves(LEFT_CONTROL) && bind.involves(KEY_C));
        assert!(!KeyBind::NONE.pressed(0, |_| true));
        assert!(KeyBind::single(KEY_C).pressed(KEY_C, |_| false));
        assert!(bind.same_as(KeyBind::combo(LEFT_CONTROL, KEY_C)));
        assert!(!bind.same_as(KeyBind::single(KEY_C)));
        assert!(!KeyBind::NONE.same_as(KeyBind::NONE));
        assert_eq!(KeyBind::combo(KEY_C, KEY_C), KeyBind::single(KEY_C));
    }

    #[test]
    fn binds_round_trip_and_read_the_old_names() {
        for bind in [
            KeyBind::NONE,
            KeyBind::single(RIGHT_SHIFT),
            KeyBind::combo(LEFT_CONTROL, MOUSE_BASE + 4),
        ] {
            assert_eq!(KeyBind::from_json(&bind.to_json()), Some(bind));
        }
        let old = |name: &str| KeyBind::from_json(&Value::from(name));
        assert_eq!(old("Left Alt"), Some(KeyBind::single(LEFT_ALT)));
        assert_eq!(old("Mouse 4"), Some(KeyBind::single(MOUSE_BASE + 3)));
        assert_eq!(old("F13"), None);
        for bad in ["[1,2,3]", "[999]", "[-101]", "[\"x\"]", "3", "{}"] {
            let value: Value = serde_json::from_str(bad).unwrap();
            assert_eq!(KeyBind::from_json(&value), None, "{bad}");
        }
    }
}
