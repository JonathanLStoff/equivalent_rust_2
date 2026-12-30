use super::kit;
use mod_api::*;
use rekkit_core::side::Direction as Side;
use rekkit_hooks::{Game, Stack, game};

const TORCH: &str = "equivalent_rust_2:interdiction_torch";

const ORDER: [Side; 5] = [Side::West, Side::East, Side::North, Side::South, Side::Down];

const SCAN: f64 = 5.0;

const REACH: f64 = 1296.0;

const SPEED: f64 = 0.02_f32 as f64;

pub(super) fn push(game: &mut Game, pos: [i32; 3], scan: f64) {
    let centre = pos.map(f64::from);
    let low = centre.map(|c| c - scan);
    let high = centre.map(|c| c + scan);
    for entity in game
        .level
        .entities_in(&*game.host, low, high)
        .unwrap_or_default()
    {
        if !pushed(game, entity) {
            continue;
        }
        let Some(at) = entity.position(&*game.host) else {
            continue;
        };
        let Some(motion) = entity.velocity(&*game.host) else {
            continue;
        };
        if let Some(push) = push_of(centre, at) {
            entity.set_velocity(game.host, std::array::from_fn(|i| motion[i] + push[i]));
        }
    }
}

fn pushed(game: &Game, entity: EntityRef) -> bool {
    let Some(kind) = entity.kind(&*game.host) else {
        return false;
    };
    let kind = kind.id(&*game.host);
    let shot = [
        "minecraft:arrow",
        "minecraft:fireball",
        "minecraft:small_fireball",
    ]
    .contains(&&*kind);
    shot || (kind != "minecraft:player" && game.host.living(entity).is_some())
}

fn push_of(to: [f64; 3], at: [f64; 3]) -> Option<[f64; 3]> {
    let d: [f64; 3] = std::array::from_fn(|i| to[i] - at[i]);
    let quartic = d.iter().map(|v| v * v).sum::<f64>().powi(2);
    if quartic > REACH || quartic == 0.0 {
        return None;
    }
    let force = d.map(|v| -(v * SPEED / quartic) * 216.0);
    Some([sideways(force[0]), upward(force[1]), sideways(force[2])])
}

fn sideways(force: f64) -> f64 {
    if force > 0.0 {
        0.22
    } else if force < 0.0 {
        -0.22
    } else {
        0.0
    }
}

fn upward(force: f64) -> f64 {
    if force > 0.2 || force < -0.1 {
        0.12
    } else {
        force
    }
}

struct TorchBlock;

#[mod_api::horizon_part]
impl BlockPart for TorchBlock {
    fn state_for_placement(
        &self,
        level: &dyn LevelHost,
        event: &mut StateForPlacementEvent<'_>,
    ) -> Option<Option<BlockState>> {
        let states = level.block_states();
        let at = event.context.pos;
        let at = [at.x, at.y, at.z];
        let stands = |side: Side| {
            let state = level.block_state(beside(at, side));
            state.and_then(|state| states.is_solid_render(state)) == Some(true)
        };

        let clicked = ORDER
            .into_iter()
            .find(|&side| game::face(side.opposite()) == event.context.face);
        let side = clicked
            .filter(|&side| stands(side))
            .or_else(|| ORDER.into_iter().find(|&side| stands(side)));
        Some(side.and_then(|side| event.state.with(&states, "facing", label(side)).ok()))
    }
}

fn beside(pos: [i32; 3], side: Side) -> [i32; 3] {
    let [x, y, z] = side.offset();
    [pos[0] + x, pos[1] + y, pos[2] + z]
}

fn label(side: Side) -> &'static str {
    match side {
        Side::Down => "down",
        Side::Up => "up",
        Side::North => "north",
        Side::South => "south",
        Side::West => "west",
        Side::East => "east",
    }
}

fn support(facing: &str) -> Side {
    match facing {
        "east" => Side::East,
        "north" => Side::North,
        "south" => Side::South,
        "west" => Side::West,
        _ => Side::Down,
    }
}

fn falls(game: &mut Game, pos: [i32; 3], side: Side) -> bool {
    let at = beside(pos, side);
    let state = game.level.block_state(&*game.host, at);
    game.is_loaded(at)
        && state.and_then(|s| game.host.block_states().is_solid_render(s)) == Some(false)
}

fn drop_torch(game: &mut Game, pos: [i32; 3]) {
    let own = Stack {
        item: TORCH.into(),
        count: 1,
        damage: 0,
        extra: None,
    };
    if game.set_block(pos, "minecraft:air") {
        game.pop_resource(pos, own);
    }
}

#[mod_api::horizon_part]
impl BlockEntityPart for TorchBlock {
    fn block_entity_ticks(&self, _: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }

    fn block_entity(&self, _: LevelSide, _: &mut BlockEntityEvent<'_>) -> Option<Compound> {
        Some(Compound::default())
    }

    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        let Some(mut game) = Game::new(host) else {
            return;
        };
        let side = support(&kit::facing(&game, event.pos));
        if falls(&mut game, event.pos, side) {
            drop_torch(&mut game, event.pos);
            return;
        }
        push(&mut game, event.pos, SCAN);
    }
}

pub fn register(r: &mut dyn Registrar) {
    let name = "interdiction_torch";
    let entity = r.block_entity_type(name).blocks(&[name]).build();
    if let Err(error) = r.block_entity_part(&entity, TorchBlock) {
        log::error!("equivalent_rust_2:{name}: {error:?}");
    }
}
