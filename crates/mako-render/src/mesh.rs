use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};
use glam::{IVec3, Vec3};
use mako_assets::UvRect;

pub const PLAINS_TINT: [f32; 3] = [145.0 / 255.0, 189.0 / 255.0, 89.0 / 255.0];
const WHITE: [f32; 3] = [1.0, 1.0, 1.0];

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub uv: [f32; 2],
    pub shade: f32,
    pub tint: [f32; 3],
}

#[derive(Debug, thiserror::Error)]
pub enum MeshError {
    #[error("atlas has no tile named {0}")]
    MissingTile(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Block {
    Grass,
    Dirt,
    Stone,
    Planks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    Up,
    Down,
    North,
    South,
    East,
    West,
}

impl Face {
    pub const ALL: [Face; 6] = [
        Face::Up,
        Face::Down,
        Face::North,
        Face::South,
        Face::East,
        Face::West,
    ];

    pub fn shade(self) -> f32 {
        match self {
            Face::Up => 1.0,
            Face::North | Face::South => 0.8,
            Face::East | Face::West => 0.6,
            Face::Down => 0.5,
        }
    }

    pub fn normal(self) -> IVec3 {
        match self {
            Face::Up => IVec3::Y,
            Face::Down => IVec3::NEG_Y,
            Face::North => IVec3::NEG_Z,
            Face::South => IVec3::Z,
            Face::East => IVec3::X,
            Face::West => IVec3::NEG_X,
        }
    }

    fn corners(self) -> [[f32; 3]; 4] {
        match self {
            Face::Up => [[0., 1., 1.], [1., 1., 1.], [1., 1., 0.], [0., 1., 0.]],
            Face::Down => [[0., 0., 0.], [1., 0., 0.], [1., 0., 1.], [0., 0., 1.]],
            Face::North => [[1., 1., 0.], [1., 0., 0.], [0., 0., 0.], [0., 1., 0.]],
            Face::South => [[0., 1., 1.], [0., 0., 1.], [1., 0., 1.], [1., 1., 1.]],
            Face::East => [[1., 1., 1.], [1., 0., 1.], [1., 0., 0.], [1., 1., 0.]],
            Face::West => [[0., 1., 0.], [0., 0., 0.], [0., 0., 1.], [0., 1., 1.]],
        }
    }

    fn uvs(self) -> [[f32; 2]; 4] {
        match self {
            Face::Up | Face::Down => [[0., 0.], [1., 0.], [1., 1.], [0., 1.]],
            _ => [[0., 0.], [0., 1.], [1., 1.], [1., 0.]],
        }
    }
}

fn tile_name(block: Block, face: Face) -> &'static str {
    match (block, face) {
        (Block::Grass, Face::Up) => "grass_top",
        (Block::Grass, Face::Down) => "dirt",
        (Block::Grass, _) => "grass_side",
        (Block::Dirt, _) => "dirt",
        (Block::Stone, _) => "stone",
        (Block::Planks, _) => "planks_oak",
    }
}

fn base_tint(block: Block, face: Face) -> [f32; 3] {
    if block == Block::Grass && face == Face::Up {
        PLAINS_TINT
    } else {
        WHITE
    }
}

#[derive(Debug, Default, Clone)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl Mesh {
    fn push_quad(&mut self, origin: Vec3, face: Face, rect: UvRect, tint: [f32; 3]) {
        let base = self.vertices.len() as u32;
        let corners = face.corners();
        let uvs = face.uvs();
        for (corner, uv) in corners.iter().zip(uvs) {
            self.vertices.push(Vertex {
                position: (origin + Vec3::from(*corner)).to_array(),
                uv: [
                    rect.u0 + (rect.u1 - rect.u0) * uv[0],
                    rect.v0 + (rect.v1 - rect.v0) * uv[1],
                ],
                shade: face.shade(),
                tint,
            });
        }
        self.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
}

pub type World = HashMap<IVec3, Block>;

pub fn demo_world() -> World {
    let mut world = World::new();
    for x in 0..9 {
        for z in 0..9 {
            world.insert(IVec3::new(x, 0, z), Block::Dirt);
            world.insert(IVec3::new(x, 1, z), Block::Grass);
        }
    }
    for x in 3..6 {
        for z in 3..6 {
            let ring = x != 4 || z != 4;
            if ring {
                world.insert(IVec3::new(x, 2, z), Block::Stone);
                world.insert(IVec3::new(x, 3, z), Block::Stone);
            }
            world.insert(IVec3::new(x, 4, z), Block::Planks);
        }
    }
    world
}

fn lookup<'a>(tiles: &'a HashMap<String, UvRect>, name: &str) -> Result<&'a UvRect, MeshError> {
    tiles
        .get(name)
        .ok_or_else(|| MeshError::MissingTile(name.to_owned()))
}

pub fn build_mesh(world: &World, tiles: &HashMap<String, UvRect>) -> Result<Mesh, MeshError> {
    let mut blocks: Vec<(IVec3, Block)> = world.iter().map(|(p, b)| (*p, *b)).collect();
    blocks.sort_by_key(|(p, _)| (p.y, p.z, p.x));

    let mut mesh = Mesh::default();
    let mut overlays = Vec::new();
    for (pos, block) in blocks {
        for face in Face::ALL {
            if world.contains_key(&(pos + face.normal())) {
                continue;
            }
            let rect = *lookup(tiles, tile_name(block, face))?;
            mesh.push_quad(pos.as_vec3(), face, rect, base_tint(block, face));
            if block == Block::Grass && !matches!(face, Face::Up | Face::Down) {
                overlays.push((pos, face));
            }
        }
    }
    if !overlays.is_empty() {
        let rect = *lookup(tiles, "grass_side_overlay")?;
        for (pos, face) in overlays {
            mesh.push_quad(pos.as_vec3(), face, rect, PLAINS_TINT);
        }
    }
    Ok(mesh)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn tiles() -> HashMap<String, UvRect> {
        [
            "grass_top",
            "grass_side",
            "grass_side_overlay",
            "dirt",
            "stone",
            "planks_oak",
        ]
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let u = i as f32 / 6.0;
            (
                (*name).to_owned(),
                UvRect {
                    u0: u,
                    v0: 0.0,
                    u1: u + 1.0 / 6.0,
                    v1: 1.0,
                },
            )
        })
        .collect()
    }

    fn single(block: Block) -> World {
        World::from([(IVec3::ZERO, block)])
    }

    #[test]
    fn lone_block_has_six_faces() {
        let mesh = build_mesh(&single(Block::Stone), &tiles()).unwrap();
        assert_eq!(mesh.vertices.len(), 24);
        assert_eq!(mesh.indices.len(), 36);
    }

    #[test]
    fn lone_grass_block_adds_four_overlay_quads() {
        let mesh = build_mesh(&single(Block::Grass), &tiles()).unwrap();
        assert_eq!(mesh.vertices.len(), 40);
        assert_eq!(mesh.indices.len(), 60);
    }

    #[test]
    fn hidden_faces_are_culled() {
        let mut world = single(Block::Stone);
        world.insert(IVec3::X, Block::Stone);
        let mesh = build_mesh(&world, &tiles()).unwrap();
        assert_eq!(mesh.vertices.len(), 10 * 4);
    }

    #[test]
    fn face_shading_matches_vanilla() {
        assert_eq!(Face::Up.shade(), 1.0);
        assert_eq!(Face::North.shade(), 0.8);
        assert_eq!(Face::South.shade(), 0.8);
        assert_eq!(Face::East.shade(), 0.6);
        assert_eq!(Face::West.shade(), 0.6);
        assert_eq!(Face::Down.shade(), 0.5);
        let mesh = build_mesh(&single(Block::Dirt), &tiles()).unwrap();
        let mut shades: Vec<f32> = mesh.vertices.iter().map(|v| v.shade).collect();
        shades.dedup();
        assert_eq!(shades, vec![1.0, 0.5, 0.8, 0.6]);
    }

    #[test]
    fn grass_is_tinted_only_where_expected() {
        let mesh = build_mesh(&single(Block::Grass), &tiles()).unwrap();
        let tinted = mesh.vertices.iter().filter(|v| v.tint != WHITE).count();
        assert_eq!(tinted, 4 + 4 * 4);
        assert!(mesh.vertices[..4].iter().all(|v| v.tint == PLAINS_TINT));
    }

    #[test]
    fn quads_wind_counter_clockwise_seen_from_outside() {
        for face in Face::ALL {
            let c = face.corners().map(Vec3::from);
            let normal = (c[1] - c[0]).cross(c[2] - c[0]);
            assert_eq!(normal, face.normal().as_vec3(), "{face:?}");
        }
    }

    #[test]
    fn missing_tile_is_an_error() {
        let mut tiles = tiles();
        tiles.remove("stone");
        assert!(matches!(
            build_mesh(&single(Block::Stone), &tiles),
            Err(MeshError::MissingTile(name)) if name == "stone"
        ));
    }

    #[test]
    fn demo_world_builds_with_valid_indices() {
        let world = demo_world();
        assert_eq!(world.len(), 162 + 8 + 8 + 9);
        let mesh = build_mesh(&world, &tiles()).unwrap();
        assert!(
            mesh.indices
                .iter()
                .all(|i| (*i as usize) < mesh.vertices.len())
        );
        assert_eq!(mesh.indices.len() % 6, 0);
    }
}
