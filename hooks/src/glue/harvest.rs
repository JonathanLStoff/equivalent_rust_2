use std::sync::OnceLock;

use mod_api::*;
use rekkit_hooks::{Game, Stack};

use super::charged::{Held, Tool};
use super::kit;
use super::pay::{self, Coin};

const AIR: &str = "minecraft:air";
const DIRT: &str = "minecraft:dirt";
const GRASS: &str = "minecraft:grass_block";
const FARMLAND: &str = "minecraft:farmland";
const SAND: &str = "minecraft:sand";
const WATER: &str = "minecraft:water";
const WHEAT: &str = "minecraft:wheat";
const CANE: &str = "minecraft:sugar_cane";
const CACTUS: &str = "minecraft:cactus";
const SHORT_GRASS: &str = "minecraft:short_grass";
const SEEDS: &str = "minecraft:wheat_seeds";
const BONE_MEAL: &str = "minecraft:bone_meal";
const SAPLINGS: [&str; 3] = [
    "minecraft:oak_sapling",
    "minecraft:spruce_sapling",
    "minecraft:birch_sapling",
];

const PLANTS: [&str; 4] = [
    "minecraft:dandelion",
    "minecraft:poppy",
    "minecraft:brown_mushroom",
    "minecraft:red_mushroom",
];

const RIPE: i32 = 7;

const BONE_MEAL_COST: u32 = 4;

const OUT_OF_REAGENTS: &str = "Not enough bone meal for this";

pub const REACH: i32 = 5;

const CROP_REACH: i32 = 3;

const HOTBAR: usize = 9;

const SAPLING_REACH: i32 = 15;

const TREES: [&str; 3] = ["minecraft:oak", "minecraft:spruce", "minecraft:birch"];

static SMOKE: OnceLock<ParticleKey> = OnceLock::new();

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Smoke {
    #[default]
    Band,
    Ring,
    Never,
}

pub struct Harvest;

impl Tool for Harvest {
    fn left_click(&self, game: &mut Game, _held: &mut Held) {
        if let Some(centre) = centre(game) {
            fertilise_around(game, centre, Smoke::Band);
        }
    }

    fn passive(&self, game: &mut Game, held: &mut Held) {
        if held.slot >= HOTBAR {
            return;
        }
        if let Some(centre) = centre(game) {
            passive_around(game, centre, REACH, Smoke::Band);
        }
    }

    fn active(&self, game: &mut Game, held: &mut Held) {
        if held.slot >= HOTBAR || !run_timer(game, held) {
            return;
        }
        if let Some(centre) = centre(game) {
            active_around(game, centre, REACH, Smoke::Band);
        }
    }
}

struct Plant;

#[mod_api::horizon_part]
impl ItemPart for Plant {
    fn use_on(&self, host: HostSide, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else {
            return None;
        };

        if event.hand != Hand::Main {
            return None;
        }
        let mut game = Game::new(host)?.with_player(event.player, Some(event.stack));
        plant(&mut game, event.pos).then_some(InteractionResult::Success)
    }
}

pub fn register(r: &mut dyn Registrar) {
    let _ = SMOKE.set(r.particle_key("minecraft:smoke"));
    let item = r.item_key("equivalent_rust_2:harvest_goddess_band");
    r.item_part(item, Plant);
}

pub fn centre(game: &Game) -> Option<[i32; 3]> {
    Some(game.feet()?.map(|v| v.floor() as i32))
}

fn cube(centre: [i32; 3], reach: i32) -> impl Iterator<Item = [i32; 3]> {
    (-reach..=reach).flat_map(move |dx| {
        (-reach..=reach)
            .flat_map(move |dy| (-reach..=reach).map(move |dz| at(centre, [dx, dy, dz])))
    })
}

pub fn passive_around(game: &mut Game, centre: [i32; 3], reach: i32, policy: Smoke) {
    for pos in cube(centre, reach) {
        passive_at(game, pos, policy);
    }
}

pub fn active_around(game: &mut Game, centre: [i32; 3], reach: i32, policy: Smoke) {
    for pos in cube(centre, reach) {
        active_at(game, pos, policy);
    }
}

pub fn fertilise_around(game: &mut Game, centre: [i32; 3], policy: Smoke) {
    flash(game);
    let mut click = Click {
        policy,
        ..Click::default()
    };
    for pos in cube(centre, CROP_REACH) {
        fertilise_at(game, pos, &mut click);
    }
    for pos in cube(centre, SAPLING_REACH) {
        sapling_at(game, pos, &mut click);
    }
}

fn at(origin: [i32; 3], d: [i32; 3]) -> [i32; 3] {
    std::array::from_fn(|i| origin[i] + d[i])
}

fn above(pos: [i32; 3]) -> [i32; 3] {
    at(pos, [0, 1, 0])
}

fn is(game: &Game, pos: [i32; 3], id: &str) -> bool {
    game.native_block(pos) == id
}

fn is_ground(game: &Game, pos: [i32; 3]) -> bool {
    is(game, pos, DIRT) || is(game, pos, GRASS)
}

fn age(game: &Game, pos: [i32; 3]) -> Option<i32> {
    game.native_block_property(pos, "age")?.parse().ok()
}

fn set_age(game: &mut Game, pos: [i32; 3], age: i32) {
    game.native_set_block_property(pos, "age", &age.to_string());
}

fn break_block(game: &mut Game, pos: [i32; 3], chances: &[u32]) {
    for &percent in chances {
        for stack in game.block_drops(pos) {
            let kept = (0..stack.count)
                .filter(|_| kit::roll(game, 100) < percent)
                .count();
            let count = u32::try_from(kept).unwrap_or(0);
            if count > 0 {
                game.pop_resource(pos, Stack { count, ..stack });
            }
        }
    }
    game.set_block(pos, AIR);
}

fn water_beside(game: &Game, pos: [i32; 3]) -> bool {
    [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]]
        .into_iter()
        .any(|d| is(game, at(pos, d), WATER))
}

pub fn plant(game: &mut Game, clicked: [i32; 3]) -> bool {
    if is(game, clicked, FARMLAND) {
        wheat_field(game, clicked);
    } else if is(game, clicked, SAND) {
        cactus_field(game, clicked);
    } else if is(game, clicked, DIRT) || is(game, clicked, GRASS) || is(game, clicked, SHORT_GRASS)
    {
        ground(game, clicked);
    } else {
        return false;
    }
    true
}

fn aim_step(game: &Game) -> [i32; 3] {
    let Some([yaw, pitch]) = game.look() else {
        return [0; 3];
    };
    if !(pitch > -55.0 && pitch < 55.0) {
        return [0; 3];
    }
    match ((yaw * 4.0 / 360.0 + 0.5).floor() as i32) & 3 {
        0 => [0, 0, 5],
        1 => [-5, 0, 0],
        2 => [0, 0, -5],
        _ => [5, 0, 0],
    }
}

fn wheat_field(game: &mut Game, clicked: [i32; 3]) {
    for dx in -5..=5 {
        for dz in -5..=5 {
            let ground = at(clicked, [dx, 0, dz]);
            if is(game, ground, FARMLAND)
                && is(game, above(ground), AIR)
                && pay::pay(game, &[Coin::Items(SEEDS, 1)])
            {
                game.set_block(above(ground), WHEAT);
                puff(game, above(ground), Smoke::Band);
            }
        }
    }
}

fn cactus_field(game: &mut Game, clicked: [i32; 3]) {
    let origin = at(clicked, aim_step(game));
    for dx in [-5, 0, 5] {
        for dz in [-5, 0, 5] {
            let sand = at(origin, [dx, 0, dz]);
            if is(game, sand, SAND)
                && is(game, above(sand), AIR)
                && pay::pay(game, &[Coin::Items(CACTUS, 1)])
            {
                game.set_block(above(sand), CACTUS);
                puff(game, above(sand), Smoke::Band);
            }
        }
    }
}

fn ground(game: &mut Game, clicked: [i32; 3]) {
    let origin = if is(game, clicked, SHORT_GRASS) {
        break_block(game, clicked, &[100]);
        at(clicked, [0, -1, 0])
    } else {
        clicked
    };
    if water_beside(game, origin) {
        reeds(game, origin);
    } else {
        saplings(game, origin);
    }
}

fn reeds(game: &mut Game, origin: [i32; 3]) {
    for dx in -8..=8 {
        for dz in -8..=8 {
            let ground = at(origin, [dx, 0, dz]);
            if is_ground(game, ground)
                && is(game, above(ground), AIR)
                && water_beside(game, ground)
                && pay::pay(game, &[Coin::Items(CANE, 1)])
            {
                game.set_block(above(ground), CANE);
                puff(game, above(ground), Smoke::Band);
            }
        }
    }
}

fn saplings(game: &mut Game, origin: [i32; 3]) {
    for dx in (-8..=8).step_by(4) {
        for dz in (-8..=8).step_by(4) {
            let ground = at(origin, [dx, 0, dz]);
            let top = above(ground);
            let cleared = is(game, top, SHORT_GRASS);
            if !is_ground(game, ground) || !(cleared || is(game, top, AIR)) {
                continue;
            }
            let Some(sapling) = SAPLINGS
                .into_iter()
                .find(|s| pay::pay(game, &[Coin::Items(s, 1)]))
            else {
                continue;
            };
            if cleared {
                break_block(game, top, &[100]);
            }
            game.set_block(top, sapling);
            puff(game, top, Smoke::Band);
        }
    }
}

fn run_timer(game: &mut Game, held: &mut Held) -> bool {
    held.state.fuel_remaining -= 1;
    if held.state.fuel_remaining <= 0 {
        super::charged::consume_reagent(game, &mut held.state.fuel_remaining);
    }
    if held.state.fuel_remaining > 0 {
        return true;
    }
    super::charged::toggle_base(game, held);
    false
}

fn stalk_can_grow(game: &Game, pos: [i32; 3], id: &str) -> bool {
    is(game, above(pos), AIR) && !is(game, at(pos, [0, -4, 0]), id)
}

fn passive_at(game: &mut Game, pos: [i32; 3], policy: Smoke) {
    let block = game.native_block(pos);
    match block.as_str() {
        WHEAT => {
            if let Some(a) = age(game, pos)
                && a < RIPE
                && kit::roll(game, 600) == 0
            {
                set_age(game, pos, a + 1);
            }
        }
        DIRT => {
            if is(game, above(pos), AIR) && kit::roll(game, 800) == 0 {
                game.set_block(pos, GRASS);
            }
        }
        GRASS => {
            if is(game, above(pos), AIR) && kit::roll(game, 4000) == 0 {
                game.set_block(above(pos), SHORT_GRASS);
            }
        }
        CANE | CACTUS => {
            if stalk_can_grow(game, pos, &block) && kit::roll(game, 600) == 0 {
                game.set_block(above(pos), &block);
                puff(game, above(pos), policy);
            }
        }
        _ if PLANTS.contains(&block.as_str()) => spread_plant(game, pos, &block, policy),
        _ => {}
    }
}

fn spread_plant(game: &mut Game, pos: [i32; 3], id: &str, policy: Smoke) {
    if kit::roll(game, 2) != 0 {
        return;
    }
    let west = at(pos, [-1, 0, 0]);
    let north = at(pos, [0, 0, -1]);
    if !air_over_grass(game, west) {
        if air_over_grass(game, north) && kit::roll(game, 1800) == 0 {
            game.set_block(north, id);
            puff(game, north, policy);
        }
    } else if kit::roll(game, 800) == 0 {
        game.set_block(west, id);
        puff(game, west, policy);
    }
}

fn air_over_grass(game: &Game, pos: [i32; 3]) -> bool {
    is(game, pos, AIR) && is(game, at(pos, [0, -1, 0]), GRASS)
}

fn active_at(game: &mut Game, pos: [i32; 3], policy: Smoke) {
    let block = game.native_block(pos);
    match block.as_str() {
        WHEAT => {
            let Some(a) = age(game, pos) else {
                return;
            };
            if a >= RIPE {
                break_block(game, pos, &[5, 100]);
                puff(game, pos, policy);
            } else if kit::roll(game, 400) == 0 {
                set_age(game, pos, a + 1);
            }
        }
        CANE => {
            if is(game, at(pos, [0, -4, 0]), CANE) {
                break_block(game, at(pos, [0, -3, 0]), &[25, 100]);
                puff(game, at(pos, [0, -3, 0]), policy);
            }
        }
        CACTUS => {
            if is(game, at(pos, [0, -4, 0]), CACTUS) {
                break_block(game, at(pos, [0, -4, 0]), &[25, 100]);
                puff(game, at(pos, [0, -4, 0]), policy);
            }
        }
        _ if PLANTS.contains(&block.as_str()) || block == SHORT_GRASS => {
            break_block(game, pos, &[5, 100]);
            puff(game, pos, policy);
        }
        _ => {}
    }
}

fn fertilise_at(game: &mut Game, pos: [i32; 3], click: &mut Click) {
    let block = game.native_block(pos);
    match block.as_str() {
        WHEAT => {
            if let Some(a) = age(game, pos)
                && a < RIPE
                && grow(game, click)
            {
                set_age(game, pos, a + 1);
                puff(game, pos, click.policy);
            }
        }
        CANE | CACTUS => {
            if stalk_can_grow(game, pos, &block) && grow(game, click) {
                game.set_block(above(pos), &block);
            }
        }
        _ if PLANTS.contains(&block.as_str()) => {
            let west = at(pos, [-1, 0, 0]);
            let north = at(pos, [0, 0, -1]);
            if is(game, west, AIR) {
                if grow(game, click) {
                    game.set_block(west, &block);
                }
            } else if is(game, north, AIR) && grow(game, click) {
                game.set_block(north, &block);
            }
        }
        _ => {}
    }
}

#[derive(Default)]
pub struct Click {
    paid: bool,
    warned: bool,
    policy: Smoke,
}

fn sapling_at(game: &mut Game, pos: [i32; 3], click: &mut Click) {
    let block = game.native_block(pos);
    let Some(index) = SAPLINGS.iter().position(|s| *s == block) else {
        return;
    };
    if kit::roll(game, 100) >= 25 || !grow(game, click) {
        return;
    }
    game.set_block(pos, AIR);
    if matches!(
        game.level.place_feature(game.host, TREES[index], pos),
        Ok(true)
    ) {
        puff(game, pos, click.policy);
    } else {
        game.set_block(pos, &block);
    }
}

fn puff(game: &mut Game, pos: [i32; 3], policy: Smoke) {
    let makes = match policy {
        Smoke::Band => kit::roll(game, 8) == 0,
        Smoke::Ring => true,
        Smoke::Never => false,
    };
    if let (true, Some(ty)) = (makes, SMOKE.get()) {
        let at = pos.map(|v| f64::from(v) + 0.5);
        game.level.send_particles(
            game.host,
            &ParticleOptions::simple(*ty),
            None,
            at,
            [0.2; 3],
            0.0,
            1,
        );
    }
}

fn grow(game: &mut Game, click: &mut Click) -> bool {
    if click.paid {
        return true;
    }
    if !pay::pay(game, &[Coin::Items(BONE_MEAL, BONE_MEAL_COST)]) {
        if !click.warned {
            click.warned = true;
            game.native_chat(OUT_OF_REAGENTS);
        }
        return false;
    }
    click.paid = true;
    flash(game);
    true
}

fn flash(game: &mut Game) {
    if let Some(at) = game.feet() {
        kit::sound(game, at, "flash", 0.7, 1.0);
    }
}
