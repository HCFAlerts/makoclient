use mako_protocol::v774::entities::serverbound::{PlayerAction, UseItem, UseItemOn};
use mako_protocol::v774::play::BlockPos;
use mako_protocol::v774::play::serverbound::{SetHeldSlot, SwingArm};

use crate::raycast::{BlockHit, Direction};

pub const MAIN_HAND: i32 = 0;
pub const HOTBAR_SLOTS: i16 = 9;

const ACTION_START_DESTROY: i32 = 0;
const ACTION_CANCEL_DESTROY: i32 = 1;
const ACTION_STOP_DESTROY: i32 = 2;
const CREATIVE_BREAK_DELAY_TICKS: u8 = 5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InteractionPacket {
    Swing(SwingArm),
    Action(PlayerAction),
    UseItemOn(UseItemOn),
    UseItem(UseItem),
    HeldSlot(SetHeldSlot),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Interactor {
    sequence: i32,
    digging: Option<(BlockPos, Direction)>,
    break_delay: u8,
    selected_slot: i16,
}

impl Default for Interactor {
    fn default() -> Self {
        Self::new()
    }
}

impl Interactor {
    pub fn new() -> Self {
        Self {
            sequence: 0,
            digging: None,
            break_delay: 0,
            selected_slot: 0,
        }
    }

    pub fn selected_slot(&self) -> i16 {
        self.selected_slot
    }

    pub fn digging(&self) -> Option<BlockPos> {
        self.digging.map(|(pos, _)| pos)
    }

    fn next_sequence(&mut self) -> i32 {
        self.sequence += 1;
        self.sequence
    }

    fn swing(&self) -> InteractionPacket {
        InteractionPacket::Swing(SwingArm { hand: MAIN_HAND })
    }

    fn action(&mut self, status: i32, pos: BlockPos, face: Direction) -> InteractionPacket {
        let sequence = self.next_sequence();
        InteractionPacket::Action(PlayerAction {
            status,
            location: pos,
            face: face.id() as i8,
            sequence,
        })
    }

    fn insta_break(&mut self, hit: &BlockHit) -> Vec<InteractionPacket> {
        let pos = block_pos(hit);
        let start = self.action(ACTION_START_DESTROY, pos, hit.face);
        let stop = self.action(ACTION_STOP_DESTROY, pos, hit.face);
        self.digging = None;
        self.break_delay = CREATIVE_BREAK_DELAY_TICKS;
        vec![self.swing(), start, stop]
    }

    fn start_digging(&mut self, hit: &BlockHit) -> Vec<InteractionPacket> {
        let pos = block_pos(hit);
        let start = self.action(ACTION_START_DESTROY, pos, hit.face);
        self.digging = Some((pos, hit.face));
        vec![self.swing(), start]
    }

    pub fn press_attack(
        &mut self,
        hit: Option<&BlockHit>,
        instabuild: bool,
    ) -> Vec<InteractionPacket> {
        match hit {
            None => vec![self.swing()],
            Some(hit) if instabuild => self.insta_break(hit),
            Some(hit) => self.start_digging(hit),
        }
    }

    pub fn continue_attack(
        &mut self,
        hit: Option<&BlockHit>,
        instabuild: bool,
    ) -> Vec<InteractionPacket> {
        if self.break_delay > 0 {
            self.break_delay -= 1;
            return Vec::new();
        }
        let Some(hit) = hit else {
            return Vec::new();
        };
        if instabuild {
            return self.insta_break(hit);
        }
        match self.digging {
            Some((pos, _)) if pos == block_pos(hit) => Vec::new(),
            _ => self.start_digging(hit),
        }
    }

    pub fn release_attack(&mut self) -> Vec<InteractionPacket> {
        match self.digging.take() {
            Some((pos, face)) => vec![self.action(ACTION_CANCEL_DESTROY, pos, face)],
            None => Vec::new(),
        }
    }

    pub fn press_use(
        &mut self,
        hit: Option<&BlockHit>,
        yaw: f32,
        pitch: f32,
    ) -> Vec<InteractionPacket> {
        let sequence = self.next_sequence();
        match hit {
            Some(hit) => vec![InteractionPacket::UseItemOn(UseItemOn {
                hand: MAIN_HAND,
                location: block_pos(hit),
                direction: hit.face.id(),
                cursor: hit.cursor(),
                inside_block: hit.inside,
                world_border_hit: false,
                sequence,
            })],
            None => vec![InteractionPacket::UseItem(UseItem {
                hand: MAIN_HAND,
                sequence,
                yaw,
                pitch,
            })],
        }
    }

    pub fn select_slot(&mut self, slot: i16) -> Option<InteractionPacket> {
        if !(0..HOTBAR_SLOTS).contains(&slot) || slot == self.selected_slot {
            return None;
        }
        self.selected_slot = slot;
        Some(InteractionPacket::HeldSlot(SetHeldSlot { slot }))
    }

    pub fn server_slot(&mut self, slot: i32) {
        if let Ok(slot) = i16::try_from(slot)
            && (0..HOTBAR_SLOTS).contains(&slot)
        {
            self.selected_slot = slot;
        }
    }
}

fn block_pos(hit: &BlockHit) -> BlockPos {
    BlockPos {
        x: hit.pos[0],
        y: hit.pos[1],
        z: hit.pos[2],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(x: i32, y: i32, z: i32, face: Direction) -> BlockHit {
        BlockHit {
            pos: [x, y, z],
            face,
            hit: [f64::from(x) + 0.5, f64::from(y) + 1.0, f64::from(z) + 0.5],
            inside: false,
        }
    }

    fn kinds(packets: &[InteractionPacket]) -> Vec<&'static str> {
        packets
            .iter()
            .map(|packet| match packet {
                InteractionPacket::Swing(_) => "swing",
                InteractionPacket::Action(_) => "action",
                InteractionPacket::UseItemOn(_) => "use-on",
                InteractionPacket::UseItem(_) => "use",
                InteractionPacket::HeldSlot(_) => "held",
            })
            .collect()
    }

    #[test]
    fn creative_press_swings_then_starts_then_stops() {
        let mut interactor = Interactor::new();
        let packets = interactor.press_attack(Some(&hit(1, -61, 1, Direction::Up)), true);
        assert_eq!(kinds(&packets), ["swing", "action", "action"]);
        let InteractionPacket::Action(start) = packets[1] else {
            panic!("expected an action");
        };
        assert_eq!(start.status, ACTION_START_DESTROY);
        assert_eq!(start.location, BlockPos { x: 1, y: -61, z: 1 });
        assert_eq!(start.face, 1);
        assert_eq!(start.sequence, 1);
        let InteractionPacket::Action(stop) = packets[2] else {
            panic!("expected an action");
        };
        assert_eq!(stop.status, ACTION_STOP_DESTROY);
        assert_eq!(stop.sequence, 2);
        assert_eq!(interactor.digging(), None);
    }

    #[test]
    fn survival_press_starts_and_release_cancels() {
        let mut interactor = Interactor::new();
        let packets = interactor.press_attack(Some(&hit(1, -61, 1, Direction::Up)), false);
        assert_eq!(kinds(&packets), ["swing", "action"]);
        assert_eq!(interactor.digging(), Some(BlockPos { x: 1, y: -61, z: 1 }));
        let packets = interactor.release_attack();
        assert_eq!(kinds(&packets), ["action"]);
        let InteractionPacket::Action(cancel) = packets[0] else {
            panic!("expected an action");
        };
        assert_eq!(cancel.status, ACTION_CANCEL_DESTROY);
        assert_eq!(cancel.location, BlockPos { x: 1, y: -61, z: 1 });
        assert_eq!(interactor.digging(), None);
        assert!(interactor.release_attack().is_empty());
    }

    #[test]
    fn attacking_air_only_swings() {
        let mut interactor = Interactor::new();
        let packets = interactor.press_attack(None, false);
        assert_eq!(kinds(&packets), ["swing"]);
        let packets = interactor.press_attack(None, true);
        assert_eq!(kinds(&packets), ["swing"]);
    }

    #[test]
    fn held_digging_restarts_on_a_new_target_and_waits_out_the_creative_delay() {
        let mut interactor = Interactor::new();
        let target = hit(1, -61, 1, Direction::Up);
        let other = hit(2, -61, 1, Direction::Up);
        let packets = interactor.continue_attack(Some(&target), false);
        assert_eq!(kinds(&packets), ["swing", "action"]);
        assert_eq!(interactor.digging(), Some(BlockPos { x: 1, y: -61, z: 1 }));
        assert!(interactor.continue_attack(Some(&target), false).is_empty());
        let packets = interactor.continue_attack(Some(&other), false);
        assert_eq!(kinds(&packets), ["swing", "action"]);
        assert_eq!(interactor.digging(), Some(BlockPos { x: 2, y: -61, z: 1 }));

        let mut creative = Interactor::new();
        creative.press_attack(Some(&target), true);
        for _ in 0..CREATIVE_BREAK_DELAY_TICKS {
            assert!(creative.continue_attack(Some(&other), true).is_empty());
        }
        let packets = creative.continue_attack(Some(&other), true);
        assert_eq!(kinds(&packets), ["swing", "action", "action"]);
    }

    #[test]
    fn use_on_a_block_carries_target_face_cursor_and_sequence() {
        let mut interactor = Interactor::new();
        let packets = interactor.press_use(Some(&hit(3, -62, 0, Direction::Up)), 15.0, 60.0);
        let [InteractionPacket::UseItemOn(packet)] = packets[..] else {
            panic!("expected a use-on packet");
        };
        assert_eq!(packet.hand, MAIN_HAND);
        assert_eq!(packet.location, BlockPos { x: 3, y: -62, z: 0 });
        assert_eq!(packet.direction, 1);
        assert_eq!(packet.cursor, [0.5, 1.0, 0.5]);
        assert!(!packet.inside_block);
        assert!(!packet.world_border_hit);
        assert_eq!(packet.sequence, 1);
    }

    #[test]
    fn use_without_a_target_sends_use_item_with_the_look_angles() {
        let mut interactor = Interactor::new();
        let packets = interactor.press_use(None, 15.0, 60.0);
        let [InteractionPacket::UseItem(packet)] = packets[..] else {
            panic!("expected a use packet");
        };
        assert_eq!(packet.hand, MAIN_HAND);
        assert_eq!(packet.yaw, 15.0);
        assert_eq!(packet.pitch, 60.0);
        assert_eq!(packet.sequence, 1);
    }

    #[test]
    fn slot_selection_is_sent_once() {
        let mut interactor = Interactor::new();
        assert!(interactor.select_slot(0).is_none());
        let packet = interactor.select_slot(4).unwrap();
        assert_eq!(packet, InteractionPacket::HeldSlot(SetHeldSlot { slot: 4 }));
        assert!(interactor.select_slot(4).is_none());
        assert!(interactor.select_slot(9).is_none());
        assert!(interactor.select_slot(-1).is_none());
        assert_eq!(interactor.selected_slot(), 4);
        interactor.server_slot(2);
        assert_eq!(interactor.selected_slot(), 2);
        assert!(interactor.select_slot(2).is_none());
        interactor.server_slot(11);
        assert_eq!(interactor.selected_slot(), 2);
    }
}
