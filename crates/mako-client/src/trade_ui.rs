use mako_assets::GuiSheet;
use mako_inventory::Window;
use mako_inventory::merchant::Trade;
use mako_protocol::codec::{read_bool, read_i32, read_u8};
use mako_protocol::play::ClientPacket;
use mako_protocol::play::serverbound::PluginMessage;
use mako_protocol::slot::read_slot;
use mako_render::{Ui, rgb};
use mako_world::ItemStack;

use crate::chat::Translations;

pub const LIST_CHANNEL: &str = "MC|TrList";
const SELECT_CHANNEL: &str = "MC|TrSel";
const WHITE: u32 = 0xffffff;
const BUTTON: (i32, i32) = (12, 19);
const PREVIOUS: (i32, i32) = (17, 23);
const NEXT: (i32, i32) = (147, 23);
const BUTTON_U: f32 = 176.0;
const CROSS: (i32, i32) = (28, 21);
const CROSS_U: f32 = 212.0;
const CROSSES: [(i32, i32); 2] = [(83, 21), (83, 51)];
pub const ITEMS: [(i32, i32); 3] = [(36, 24), (62, 24), (120, 24)];

pub fn read_list(mut data: &[u8]) -> Option<(i32, Vec<Trade>)> {
    let r = &mut data;
    let window_id = read_i32(r).ok()?;
    let count = read_u8(r).ok()?;
    let mut trades = Vec::new();
    for _ in 0..count {
        let first = read_slot(r).ok()?;
        let result = read_slot(r).ok()?;
        let second = if read_bool(r).ok()? {
            read_slot(r).ok()?
        } else {
            None
        };
        let disabled = read_bool(r).ok()?;
        let uses = read_i32(r).ok()?;
        let max_uses = read_i32(r).ok()?;
        trades.push(Trade {
            first: first?,
            second,
            result: result?,
            disabled,
            uses,
            max_uses,
        });
    }
    Some((window_id, trades))
}

pub fn select_packet(index: usize) -> ClientPacket {
    ClientPacket::PluginMessage(PluginMessage {
        channel: SELECT_CHANNEL.to_string(),
        data: (index as i32).to_be_bytes().to_vec(),
    })
}

fn inside(mouse: (i32, i32), at: (i32, i32), size: (i32, i32)) -> bool {
    (at.0..at.0 + size.0).contains(&mouse.0) && (at.1..at.1 + size.1).contains(&mouse.1)
}

fn region(mouse: (i32, i32), at: (i32, i32), size: (i32, i32)) -> bool {
    inside(mouse, (at.0 - 1, at.1 - 1), (size.0 + 2, size.1 + 2))
}

pub fn button_at(mouse: (i32, i32)) -> Option<bool> {
    if inside(mouse, NEXT, BUTTON) {
        Some(true)
    } else if inside(mouse, PREVIOUS, BUTTON) {
        Some(false)
    } else {
        None
    }
}

pub fn draw_buttons(ui: &mut Ui, sheet: GuiSheet, window: &Window, mouse: (i32, i32)) {
    let (ox, oy) = window.origin;
    let hovered = button_at(mouse);
    for (forward, (x, y), v) in [(true, NEXT, 0.0), (false, PREVIOUS, BUTTON.1 as f32)] {
        let state = if !window.merchant.can_step(forward) {
            2
        } else {
            i32::from(hovered == Some(forward))
        };
        ui.sprite(
            (ox + x) as f32,
            (oy + y) as f32,
            BUTTON.0 as f32,
            BUTTON.1 as f32,
            [
                sheet.x as f32 + BUTTON_U + (state * BUTTON.0) as f32,
                sheet.y as f32 + v,
                BUTTON.0 as f32,
                BUTTON.1 as f32,
            ],
            rgb(WHITE),
        );
    }
    if window.merchant.current().is_some_and(Trade::is_disabled) {
        for (x, y) in CROSSES {
            ui.sprite(
                (ox + x) as f32,
                (oy + y) as f32,
                CROSS.0 as f32,
                CROSS.1 as f32,
                [
                    sheet.x as f32 + CROSS_U,
                    sheet.y as f32,
                    CROSS.0 as f32,
                    CROSS.1 as f32,
                ],
                rgb(WHITE),
            );
        }
    }
}

pub fn shown(trade: &Trade) -> [Option<&ItemStack>; 3] {
    [
        Some(&trade.first),
        trade.second.as_ref(),
        Some(&trade.result),
    ]
}

pub fn hovered_item(trade: &Trade, mouse: (i32, i32)) -> Option<(usize, &ItemStack)> {
    ITEMS
        .into_iter()
        .zip(shown(trade))
        .enumerate()
        .find_map(|(i, (at, stack))| Some((i, stack?)).filter(|_| region(mouse, at, (16, 16))))
}

pub fn locked_text(trade: &Trade, mouse: (i32, i32), lang: &Translations) -> Option<String> {
    (trade.is_disabled() && CROSSES.into_iter().any(|at| region(mouse, at, CROSS))).then(|| {
        lang.get("merchant.deprecated")
            .unwrap_or("Trade something else to unlock!")
            .to_string()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = "00000005020184050000000129030000000000000000000000000701840c0000000114010000\
        0001015401000000000000000200000007";

    fn bytes(text: &str) -> Vec<u8> {
        let hex: String = text.split_whitespace().collect();
        (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn a_trade_list_from_the_server_is_read() {
        let (window, trades) = read_list(&bytes(LIST)).unwrap();
        assert_eq!(window, 5);
        assert_eq!(trades.len(), 2);
        assert_eq!((trades[0].first.item, trades[0].first.count), (388, 5));
        assert_eq!((trades[0].result.item, trades[0].result.count), (297, 3));
        assert!(trades[0].second.is_none());
        let second = trades[1].second.as_ref().unwrap();
        assert_eq!((second.item, second.count), (340, 1));
        assert_eq!((trades[1].uses, trades[1].max_uses), (2, 7));
    }

    #[test]
    fn a_cut_or_empty_trade_list_is_refused() {
        let full = bytes(LIST);
        for end in 0..full.len() {
            assert!(read_list(&full[..end]).is_none(), "{end}");
        }
        assert!(read_list(&bytes("0000000501ffffffff0000000000000000000000")).is_none());
        assert_eq!(read_list(&bytes("0000000500")), Some((5, Vec::new())));
    }

    #[test]
    fn hover_zones_match_the_real_client() {
        let buttons = |x: i32| button_at((x, 32));
        assert_eq!(
            (buttons(146), buttons(147), buttons(158), buttons(159)),
            (None, Some(true), Some(true), None)
        );
        let at = |y: i32| button_at((153, y));
        assert_eq!(
            (at(22), at(23), at(41), at(42)),
            (None, Some(true), Some(true), None)
        );
        let (_, mut trades) = read_list(&bytes(LIST)).unwrap();
        let mut trade = trades.remove(1);
        let item = |x: i32| hovered_item(&trade, (x, 32)).map(|(i, _)| i);
        let edges = [34, 35, 52, 53, 60, 61, 78, 79, 118, 119, 136, 137];
        assert_eq!(
            edges.map(item),
            [
                None,
                Some(0),
                Some(0),
                None,
                None,
                Some(1),
                Some(1),
                None,
                None,
                Some(2),
                Some(2),
                None
            ]
        );
        let lang = Translations::default();
        assert!(locked_text(&trade, (95, 32), &lang).is_none());
        trade.disabled = true;
        let cross = |x: i32, y: i32| locked_text(&trade, (x, y), &lang).is_some();
        assert_eq!(
            [81, 82, 111, 112].map(|x| cross(x, 32)),
            [false, true, true, false]
        );
        assert_eq!(
            [19, 20, 42, 43].map(|y| cross(95, y)),
            [false, true, true, false]
        );
        assert_eq!(
            [49, 50, 72, 73].map(|y| cross(95, y)),
            [false, true, true, false]
        );
    }
}
