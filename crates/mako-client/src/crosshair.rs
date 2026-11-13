use mako_mods::{CUSTOM_CROSSHAIR, ModConfig, SettingValue};
use mako_render::{Color, Ui, rgb};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Shape {
    Cross,
    Gapped,
    Dot,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crosshair {
    shape: Shape,
    size: f32,
    color: Color,
}

impl Crosshair {
    pub fn from_config(config: &ModConfig) -> Self {
        let shape = match config.choice(CUSTOM_CROSSHAIR, "shape") {
            1 => Shape::Gapped,
            2 => Shape::Dot,
            _ => Shape::Cross,
        };
        let color = match config.choice(CUSTOM_CROSSHAIR, "color") {
            1 => 0xff5050,
            2 => 0x55ff55,
            3 => 0x55ffff,
            4 => 0xffff55,
            _ => 0xffffff,
        };
        let size = match config.value(CUSTOM_CROSSHAIR, "size") {
            Some(SettingValue::Number(size)) => size,
            _ => 5.0,
        };
        Self {
            shape,
            size,
            color: rgb(color),
        }
    }

    pub fn draw(self, ui: &mut Ui, (x, y): (f32, f32)) {
        let size = self.size;
        let arm = size - 0.5;
        let mut rect = |left, top, width, height| {
            ui.rect(x + left, y + top, width, height, self.color, 0.0);
        };
        match self.shape {
            Shape::Cross => {
                rect(-size, -0.5, 2.0 * size, 1.0);
                rect(-0.5, -size, 1.0, arm);
                rect(-0.5, 0.5, 1.0, arm);
            }
            Shape::Gapped => {
                let gap = 1.0;
                let arm = size - gap;
                rect(-size, -0.5, arm, 1.0);
                rect(gap, -0.5, arm, 1.0);
                rect(-0.5, -size, 1.0, arm);
                rect(-0.5, gap, 1.0, arm);
            }
            Shape::Dot => {
                let radius = size / 4.0;
                ui.rect(
                    x - radius,
                    y - radius,
                    2.0 * radius,
                    2.0 * radius,
                    self.color,
                    radius,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_saved_shape_size_and_color() -> Result<(), mako_mods::ConfigError> {
        let config = ModConfig::from_json(
            r#"{"mods":{"custom_crosshair":{"settings":{"shape":"Dot","size":7,"color":"Cyan"}}}}"#,
        )?;
        assert_eq!(
            Crosshair::from_config(&config),
            Crosshair {
                shape: Shape::Dot,
                size: 7.0,
                color: rgb(0x55ffff),
            },
        );
        Ok(())
    }
}
