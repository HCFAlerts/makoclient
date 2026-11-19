use mako_assets::ItemDisplay;
use mako_render::first_person::{Bobbing, HandPose, HandUse, hand_projection};
use mako_render::player_model::first_person_display_matrix;

const TRACES: [(f32, &str); 2] = [
    (
        1280.0 / 720.0,
        include_str!("../traces/1.8.9-hand/1280x720.txt"),
    ),
    (
        2560.0 / 1369.0,
        include_str!("../traces/1.8.9-hand/2560x1369.txt"),
    ),
];

fn hand_pose(case: &str) -> HandPose {
    HandPose {
        bobbing: if case == "bob" {
            Bobbing {
                walked: 0.31,
                amount: 0.08,
                tilt: 0.0,
            }
        } else {
            Bobbing::default()
        },
        sway: if case == "sway" {
            [10.0, -20.0]
        } else {
            [0.0; 2]
        },
        lowered: if case == "equip" { 0.25 } else { 0.0 },
        swing: if matches!(case, "swing" | "block-hit") {
            0.35
        } else {
            0.0
        },
        using: match case {
            "block" | "block-hit" => HandUse::Block,
            "draw" => HandUse::Bow { drawn: 14.0 },
            "eat" | "drink" => HandUse::Eat {
                remaining: 12.0,
                total: 32.0,
            },
            _ => HandUse::None,
        },
        ..HandPose::default()
    }
}

#[test]
fn first_person_matrices_match_the_java_client() {
    let generated = ItemDisplay {
        rotation: [0.0, -135.0, 25.0],
        translation: [0.0, 0.25, 0.125],
        scale: [1.7; 3],
    };
    for (aspect, trace) in TRACES {
        for line in trace.lines() {
            let mut fields = line.split_ascii_whitespace();
            let case = fields.next().unwrap();
            let expected: [f32; 19] =
                std::array::from_fn(|_| fields.next().unwrap().parse().unwrap());
            assert!(fields.next().is_none(), "{case} has extra matrix elements");
            let pose = hand_pose(case);
            let model = match case {
                "empty" => pose.arm(),
                "stone" => pose.item() * first_person_display_matrix(&ItemDisplay::default()),
                _ => pose.item() * first_person_display_matrix(&generated),
            };
            let projection = hand_projection(aspect);
            let actual = model.to_cols_array().into_iter().chain([
                projection.x_axis.x,
                projection.y_axis.y,
                projection.z_axis.w,
            ]);
            for (index, (actual, expected)) in actual.zip(expected).enumerate() {
                assert!(
                    (actual - expected).abs() <= 2.0e-6,
                    "{case} at aspect {aspect}, element {index}: {actual} vs {expected}"
                );
            }
        }
    }
}
