use mako_inventory::text_edit::{Clipboard, EditKey, TextEdit};
use mako_protocol::codec::write_string;
use mako_protocol::play::ClientPacket;
use mako_protocol::play::serverbound::PluginMessage;
use mako_world::ItemStack;

use crate::chat::Translations;
use crate::text_field::FieldView;
use crate::tooltip;

const CHANNEL: &str = "MC|ItemName";
const MAX_NAME_UNITS: usize = 40;
const MAX_PAYLOAD_CHARS: usize = 32767;

type Identity = (u16, i16, u8, u64);

fn identity(stack: &ItemStack) -> Identity {
    (stack.item, stack.damage, stack.count, stack.tag_hash)
}

#[derive(Debug, Default)]
pub struct AnvilField {
    edit: TextEdit,
    tracked: Option<Identity>,
    view: FieldView,
}

impl AnvilField {
    pub fn new() -> Self {
        Self {
            edit: TextEdit::new(MAX_NAME_UNITS),
            ..Self::default()
        }
    }

    pub fn reset(&mut self) {
        self.edit.clear();
        self.tracked = None;
        self.view.reset();
    }

    pub fn enabled(&self) -> bool {
        self.tracked.is_some()
    }

    pub fn parts(&mut self) -> (&TextEdit, &mut FieldView) {
        (&self.edit, &mut self.view)
    }

    fn message(&self, stack: Option<&ItemStack>, lang: &Translations) -> Vec<ClientPacket> {
        let mut name = self.edit.text();
        if let Some(stack) = stack
            && !tooltip::has_custom_name(stack)
            && name == tooltip::display_name(stack, lang)
        {
            name.clear();
        }
        let mut data = Vec::new();
        if write_string(&mut data, &name, MAX_PAYLOAD_CHARS).is_err() {
            return Vec::new();
        }
        vec![ClientPacket::PluginMessage(PluginMessage {
            channel: CHANNEL.to_string(),
            data,
        })]
    }

    pub fn sync(&mut self, stack: Option<&ItemStack>, lang: &Translations) -> Vec<ClientPacket> {
        let wanted = stack.map(identity);
        if wanted == self.tracked {
            return Vec::new();
        }
        self.tracked = wanted;
        self.view.reset();
        match stack {
            Some(stack) => {
                self.edit.set(&tooltip::display_name(stack, lang));
                self.message(Some(stack), lang)
            }
            None => {
                self.edit.clear();
                Vec::new()
            }
        }
    }

    pub fn typed(
        &mut self,
        text: &str,
        stack: Option<&ItemStack>,
        lang: &Translations,
    ) -> Vec<ClientPacket> {
        if self.enabled() && self.edit.insert(text) {
            return self.message(stack, lang);
        }
        Vec::new()
    }

    pub fn edit_key(
        &mut self,
        key: EditKey,
        word: bool,
        select: bool,
        clipboard: &mut dyn Clipboard,
        stack: Option<&ItemStack>,
        lang: &Translations,
    ) -> Vec<ClientPacket> {
        if !self.enabled() {
            return Vec::new();
        }
        if self.edit.apply(key, word, select, clipboard) {
            return self.message(stack, lang);
        }
        Vec::new()
    }

    pub fn click(&mut self, relative_x: f32) {
        if self.enabled() {
            let at = self.view.cursor_at(relative_x);
            self.edit.place_cursor(at, false);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn lang() -> Translations {
        Translations::parse("item.sword.name=Sword\n")
    }

    fn name_sent(packets: &[ClientPacket]) -> Option<String> {
        let ClientPacket::PluginMessage(message) = packets.first()? else {
            return None;
        };
        assert_eq!(message.channel, CHANNEL);
        let len = usize::from(*message.data.first()?);
        String::from_utf8(message.data.get(1..=len)?.to_vec()).ok()
    }

    #[test]
    fn placing_an_item_shows_its_name_and_sends_an_empty_rename() {
        let mut field = AnvilField::new();
        let stack = ItemStack::new(276, 1, 0);
        let sent = field.sync(Some(&stack), &lang());
        assert_eq!(name_sent(&sent), Some(String::new()));
        assert!(field.enabled());
        assert!(!field.parts().0.is_empty());
        assert!(field.sync(Some(&stack), &lang()).is_empty());
    }

    #[test]
    fn taking_the_item_clears_and_disables_the_field() {
        let mut field = AnvilField::new();
        let stack = ItemStack::new(276, 1, 0);
        field.sync(Some(&stack), &lang());
        assert!(field.sync(None, &lang()).is_empty());
        assert!(field.parts().0.is_empty());
        assert!(!field.enabled());
        assert!(field.typed("a", None, &lang()).is_empty());
    }

    #[test]
    fn every_typed_change_sends_the_whole_name() {
        let mut field = AnvilField::new();
        let stack = ItemStack::new(276, 1, 0);
        field.sync(Some(&stack), &lang());
        let sent = field.typed("!", Some(&stack), &lang());
        let name = name_sent(&sent).unwrap();
        assert!(name.ends_with('!'));
        assert!(name.len() > 1);
        let mut clip = Clip::default();
        let sent = field.edit_key(
            EditKey::Backspace,
            false,
            false,
            &mut clip,
            Some(&stack),
            &lang(),
        );
        assert_eq!(name_sent(&sent), Some(String::new()));
    }

    #[derive(Default)]
    struct Clip(Option<String>);

    impl Clipboard for Clip {
        fn get(&mut self) -> Option<String> {
            self.0.clone()
        }

        fn set(&mut self, text: &str) {
            self.0 = Some(text.to_owned());
        }
    }

    #[test]
    fn moving_the_cursor_sends_nothing() {
        let mut field = AnvilField::new();
        let stack = ItemStack::new(276, 1, 0);
        field.sync(Some(&stack), &lang());
        let mut clip = Clip::default();
        let sent = field.edit_key(
            EditKey::Home,
            false,
            false,
            &mut clip,
            Some(&stack),
            &lang(),
        );
        assert!(sent.is_empty());
    }
}
