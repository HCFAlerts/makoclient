use mako_assets::{GUI_ATLAS_SIZE, Image};
use mako_render::{Ui, rgb};
use mako_world::SkinModel;

const HEAD_SIZE: u32 = 8;
const FACE_U: u32 = 8;
const FACE_V: u32 = 8;
const STEVE_AT: (u32, u32) = (GUI_ATLAS_SIZE - 16, GUI_ATLAS_SIZE - HEAD_SIZE);
const ALEX_AT: (u32, u32) = (GUI_ATLAS_SIZE - HEAD_SIZE, GUI_ATLAS_SIZE - HEAD_SIZE);

fn at(model: SkinModel) -> (u32, u32) {
    match model {
        SkinModel::Classic => STEVE_AT,
        SkinModel::Slim => ALEX_AT,
    }
}

pub fn paste(gui: &mut [u8], steve: &Image, alex: &Image) -> bool {
    let size = GUI_ATLAS_SIZE as usize;
    if gui.len() != size * size * 4 {
        return false;
    }
    for (skin, (ox, oy)) in [(steve, STEVE_AT), (alex, ALEX_AT)] {
        if skin.width < FACE_U + HEAD_SIZE
            || skin.height < FACE_V + HEAD_SIZE
            || skin.rgba.len() != (skin.width * skin.height * 4) as usize
        {
            return false;
        }
        for y in 0..HEAD_SIZE {
            for x in 0..HEAD_SIZE {
                let src = (((FACE_V + y) * skin.width + FACE_U + x) * 4) as usize;
                let dst = (((oy + y) * GUI_ATLAS_SIZE + ox + x) * 4) as usize;
                gui[dst..dst + 3].copy_from_slice(&skin.rgba[src..src + 3]);
                gui[dst + 3] = 255;
            }
        }
    }
    true
}

pub fn draw(ui: &mut Ui, x: f32, y: f32, model: SkinModel) {
    let (u, v) = at(model);
    ui.sprite(
        x,
        y,
        HEAD_SIZE as f32,
        HEAD_SIZE as f32,
        [u as f32, v as f32, HEAD_SIZE as f32, HEAD_SIZE as f32],
        rgb(0xffffff),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skin(fill: u8) -> Image {
        Image {
            width: 64,
            height: 64,
            rgba: vec![fill; 64 * 64 * 4],
        }
    }

    #[test]
    fn faces_are_copied_into_the_corner_of_the_atlas() {
        let mut gui = vec![0u8; (GUI_ATLAS_SIZE * GUI_ATLAS_SIZE * 4) as usize];
        assert!(paste(&mut gui, &skin(10), &skin(20)));
        let pixel = |x: u32, y: u32| gui[((y * GUI_ATLAS_SIZE + x) * 4) as usize..][..4].to_vec();
        assert_eq!(pixel(STEVE_AT.0, STEVE_AT.1), [10, 10, 10, 255]);
        assert_eq!(pixel(ALEX_AT.0 + 7, ALEX_AT.1 + 7), [20, 20, 20, 255]);
        assert_eq!(pixel(STEVE_AT.0 - 1, STEVE_AT.1), [0, 0, 0, 0]);
    }

    #[test]
    fn bad_inputs_are_refused() {
        let mut gui = vec![0u8; 16];
        assert!(!paste(&mut gui, &skin(1), &skin(1)));
        let mut gui = vec![0u8; (GUI_ATLAS_SIZE * GUI_ATLAS_SIZE * 4) as usize];
        let broken = Image {
            width: 64,
            height: 64,
            rgba: vec![0; 4],
        };
        assert!(!paste(&mut gui, &broken, &skin(1)));
    }
}
