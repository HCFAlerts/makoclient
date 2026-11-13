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
    thickness: f32,
    gap: f32,
    outline: bool,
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
        let number = |key, default| match config.value(CUSTOM_CROSSHAIR, key) {
            Some(SettingValue::Number(value)) => value,
            _ => default,
        };
        Self {
            shape,
            size: number("size", 5.0),
            color: rgb(color),
            thickness: number("thickness", 1.0),
            gap: number("gap", 1.0),
            outline: config.flag(CUSTOM_CROSSHAIR, "outline"),
        }
    }

    pub fn shows_setting(self, key: &str) -> bool {
        match key {
            "gap" => self.shape == Shape::Gapped,
            "thickness" => self.shape != Shape::Dot,
            _ => true,
        }
    }

    pub fn draw(self, ui: &mut Ui, (x, y): (f32, f32)) {
        if self.outline {
            self.draw_layer(ui, (x, y), rgb(0x000000), 0.5);
        }
        self.draw_layer(ui, (x, y), self.color, 0.0);
    }

    fn draw_layer(self, ui: &mut Ui, (x, y): (f32, f32), color: Color, padding: f32) {
        let size = self.size;
        let half = self.thickness / 2.0;
        let mut rect = |left, top, width, height, radius| {
            ui.rect(
                x + left - padding,
                y + top - padding,
                width + 2.0 * padding,
                height + 2.0 * padding,
                color,
                radius,
            );
        };
        match self.shape {
            Shape::Cross => {
                rect(-size, -half, 2.0 * size, self.thickness, 0.0);
                rect(-half, -size, self.thickness, size - half, 0.0);
                rect(-half, half, self.thickness, size - half, 0.0);
            }
            Shape::Gapped => {
                let arm = size - 1.0;
                let gap = self.gap;
                let extent = gap + arm;
                rect(-extent, -half, arm, self.thickness, 0.0);
                rect(gap, -half, arm, self.thickness, 0.0);
                rect(-half, -extent, self.thickness, arm, 0.0);
                rect(-half, gap, self.thickness, arm, 0.0);
            }
            Shape::Dot => {
                let radius = size / 4.0;
                rect(
                    -radius,
                    -radius,
                    2.0 * radius,
                    2.0 * radius,
                    radius + padding,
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
                thickness: 1.0,
                gap: 1.0,
                outline: false,
            },
        );
        Ok(())
    }

    #[test]
    fn saves_custom_line_thickness_gap_and_outline() -> Result<(), mako_mods::ConfigError> {
        let config = ModConfig::from_json(
            r#"{"mods":{"custom_crosshair":{"settings":{"shape":"Gapped cross","size":2,"thickness":2.5,"gap":5,"outline":true}}}}"#,
        )?;
        let saved = ModConfig::from_json(&config.to_json())?;
        assert_eq!(
            Crosshair::from_config(&saved),
            Crosshair {
                shape: Shape::Gapped,
                size: 2.0,
                color: rgb(0xffffff),
                thickness: 2.5,
                gap: 5.0,
                outline: true,
            },
        );
        Ok(())
    }
}
