use mako_assets::GuiSheet;
use mako_protocol::play::ClientPacket;
use mako_protocol::play::serverbound::PluginMessage;
use mako_render::{Ui, rgb};

const CHANNEL: &str = "MC|Beacon";
const WHITE: u32 = 0xffffff;
pub const LEVELS: usize = 0;
pub const PRIMARY: usize = 1;
pub const SECONDARY: usize = 2;
const SIZE: i32 = 22;
const STATES_V: f32 = 219.0;
const ICON_V: f32 = 220.0;
const REGENERATION: i16 = 10;
const POWERS: [(i16, i16, (i32, i32)); 5] = [
    (1, 1, (53, 22)),
    (3, 1, (77, 22)),
    (11, 2, (53, 47)),
    (8, 2, (77, 47)),
    (5, 3, (65, 72)),
];
const SECONDARY_LEVEL: i16 = 4;
const REGENERATION_AT: (i32, i32) = (144, 47);
const UPGRADE_AT: (i32, i32) = (168, 47);
const CONFIRM_AT: (i32, i32) = (164, 107);
const CANCEL_AT: (i32, i32) = (190, 107);
pub const PAYMENTS: [(u16, i32); 4] = [(388, 42), (264, 64), (266, 86), (265, 108)];
pub const PAYMENT_Y: i32 = 109;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Primary(i16),
    Secondary(i16),
    Confirm,
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Button {
    pub action: Action,
    pub at: (i32, i32),
    pub enabled: bool,
    pub selected: bool,
    pub upgrade: bool,
}

impl Button {
    pub fn effect(&self) -> Option<i16> {
        match self.action {
            Action::Primary(id) | Action::Secondary(id) => Some(id),
            _ => None,
        }
    }
}

pub fn buttons(levels: i16, primary: i16, secondary: i16, paid: bool) -> Vec<Button> {
    let mut out: Vec<Button> = POWERS
        .into_iter()
        .map(|(id, level, at)| Button {
            action: Action::Primary(id),
            at,
            enabled: levels >= level,
            selected: primary == id,
            upgrade: false,
        })
        .collect();
    out.push(Button {
        action: Action::Secondary(REGENERATION),
        at: REGENERATION_AT,
        enabled: levels >= SECONDARY_LEVEL,
        selected: secondary == REGENERATION,
        upgrade: false,
    });
    if primary > 0 {
        out.push(Button {
            action: Action::Secondary(primary),
            at: UPGRADE_AT,
            enabled: levels >= SECONDARY_LEVEL,
            selected: secondary == primary,
            upgrade: true,
        });
    }
    out.push(Button {
        action: Action::Confirm,
        at: CONFIRM_AT,
        enabled: paid && primary > 0,
        selected: false,
        upgrade: false,
    });
    out.push(Button {
        action: Action::Cancel,
        at: CANCEL_AT,
        enabled: true,
        selected: false,
        upgrade: false,
    });
    out
}

pub fn hovered(buttons: &[Button], mouse: (i32, i32)) -> Option<Button> {
    buttons.iter().copied().find(|button| {
        (button.at.0..button.at.0 + SIZE).contains(&mouse.0)
            && (button.at.1..button.at.1 + SIZE).contains(&mouse.1)
    })
}

pub fn packet(primary: i16, secondary: i16) -> ClientPacket {
    let mut data = i32::from(primary).to_be_bytes().to_vec();
    data.extend_from_slice(&i32::from(secondary).to_be_bytes());
    ClientPacket::PluginMessage(PluginMessage {
        channel: CHANNEL.to_string(),
        data,
    })
}

pub fn draw_button(
    ui: &mut Ui,
    sheet: GuiSheet,
    button: &Button,
    hover: bool,
    (ox, oy): (i32, i32),
    icon: Option<[f32; 4]>,
) {
    let state = if !button.enabled {
        2
    } else if button.selected {
        1
    } else if hover {
        3
    } else {
        0
    };
    let (x, y) = ((ox + button.at.0) as f32, (oy + button.at.1) as f32);
    let size = SIZE as f32;
    let (sx, sy) = (sheet.x as f32, sheet.y as f32);
    ui.sprite(
        x,
        y,
        size,
        size,
        [sx + (state * SIZE) as f32, sy + STATES_V, size, size],
        rgb(WHITE),
    );
    let icon = icon.unwrap_or_else(|| {
        let u = if button.action == Action::Confirm {
            90.0
        } else {
            112.0
        };
        [sx + u, sy + ICON_V, 18.0, 18.0]
    });
    ui.sprite(x + 2.0, y + 2.0, 18.0, 18.0, icon, rgb(WHITE));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enabled(levels: i16, primary: i16) -> Vec<i16> {
        buttons(levels, primary, 0, false)
            .iter()
            .filter(|b| b.enabled)
            .filter_map(Button::effect)
            .collect()
    }

    #[test]
    fn powers_unlock_by_level_like_the_real_client() {
        assert_eq!(enabled(0, 0), Vec::<i16>::new());
        assert_eq!(enabled(1, 0), [1, 3]);
        assert_eq!(enabled(2, 0), [1, 3, 11, 8]);
        assert_eq!(enabled(3, 0), [1, 3, 11, 8, 5]);
        assert_eq!(enabled(4, 0), [1, 3, 11, 8, 5, 10]);
        assert_eq!(enabled(4, 5), [1, 3, 11, 8, 5, 10, 5]);
        assert_eq!(enabled(1, 1), [1, 3]);
    }

    #[test]
    fn done_needs_a_payment_and_a_primary_power() {
        let done = |primary, paid| {
            buttons(4, primary, 10, paid)
                .iter()
                .any(|b| b.action == Action::Confirm && b.enabled)
        };
        assert_eq!(
            (done(0, true), done(1, false), done(1, true)),
            (false, false, true)
        );
    }

    #[test]
    fn the_secondary_power_stays_when_the_primary_changes() {
        let list = buttons(4, 3, 8, true);
        assert!(
            list.iter()
                .all(|b| !b.selected || b.action == Action::Primary(3))
        );
        let ClientPacket::PluginMessage(message) = packet(3, 8) else {
            panic!("not a plugin message");
        };
        assert_eq!(message.channel, "MC|Beacon");
        assert_eq!(message.data, [0, 0, 0, 3, 0, 0, 0, 8]);
    }
}
