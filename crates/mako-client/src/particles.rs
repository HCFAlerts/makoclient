use mako_protocol::play::particle::Particle as ParticlePacket;

#[derive(Debug, Clone, PartialEq)]
pub enum ParticleEvent {
    Packet(ParticlePacket),
    World {
        id: i32,
        position: [i32; 3],
        data: i32,
    },
    Explosion {
        center: [f32; 3],
        radius: f32,
        blocks: Vec<(i32, i32, i32)>,
    },
    Animation {
        entity: i32,
        kind: u8,
    },
}
