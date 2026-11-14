use std::error::Error;

use mako_physics::{CinematicCamera, Player};

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

const MOUSE: &str = include_str!("../traces/1.8.9-camera/mouse.txt");
const JAVA: &str = include_str!("../traces/1.8.9-camera/java.txt");

#[test]
fn cinematic_camera_replays_java_189_mouse_trace_bit_for_bit() -> Result {
    let mut camera = CinematicCamera::default();
    let mut player = Player::new(0.0, 64.0, 0.0, 0.0, 0.0);
    let mut invert = false;
    let mut expected = JAVA.lines();
    for (index, line) in MOUSE.lines().enumerate() {
        let fields: Vec<_> = line.split_ascii_whitespace().collect();
        match fields.as_slice() {
            [] | ["#", ..] => {}
            ["start", yaw, pitch] => {
                player.set_rotation(yaw.parse()?, pitch.parse()?);
                camera = CinematicCamera::default();
            }
            ["settings", sensitivity, inverted] => {
                player.sensitivity = sensitivity.parse()?;
                invert = inverted.parse()?;
            }
            ["toggle"] => camera.queue_toggle(),
            ["tick"] => camera.tick(player.sensitivity),
            ["frame", partial, dx, dy] => {
                let dx = dx.parse::<f64>()?;
                let dy = dy.parse::<f64>()?;
                let [yaw, pitch] =
                    camera.frame([dx, -dy], player.sensitivity, partial.parse()?, invert);
                if camera.enabled() {
                    player.turn_scaled(yaw, pitch);
                } else {
                    let mut normal = player.clone();
                    normal.turn(dx, if invert { dy } else { -dy });
                    player.turn_scaled(yaw, pitch);
                    assert_eq!((player.yaw, player.pitch), (normal.yaw, normal.pitch));
                }
                let angles = format!(
                    "{:08x} {:08x}",
                    player.yaw.to_bits(),
                    player.pitch.to_bits()
                );
                assert_eq!(
                    Some(angles.as_str()),
                    expected.next(),
                    "trace line {}: {line}",
                    index + 1
                );
            }
            _ => return Err(format!("invalid trace input: {line}").into()),
        }
    }
    assert_eq!(expected.next(), None);
    Ok(())
}
