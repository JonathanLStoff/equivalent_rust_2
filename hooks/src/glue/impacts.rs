use super::charged;
use super::kit;
use super::morph;
use super::nova;
use super::pay::{self, Coin};
use super::pedestal;
use super::projectile::Shot;
use mod_api::*;
use rekkit_hooks::Game;

pub struct Hit {
    pub entity: Option<EntityRef>,
    pub block: [i32; 3],
    pub face: [i32; 3],
    pub at: [f64; 3],

    pub velocity: [f64; 3],
}

impl Hit {

    fn cell(&self) -> [i32; 3] {
        match self.entity {
            Some(_) => self.at.map(|v| v.floor() as i32),
            None => std::array::from_fn(|i| self.block[i] + self.face[i]),
        }
    }
}

pub fn fly(
    game: &mut Game,
    shot: Shot,
    _entity: EntityRef,
    at: [f64; 3],
    velocity: [f64; 3],
) -> bool {
    let cell = at.map(|c| c.floor() as i32);
    let in_water = game.native_block(cell) == WATER;
    match shot {
        Shot::Hyperkinesis { .. } => !in_water,
        Shot::Lava => {
            evaporate(game, cell);
            if at[1] > 256.0 && velocity[1] > 0.0 {
                clear_weather(game);
                return false;
            }
            true
        }
        Shot::Wind => {
            if in_water {
                game.play_sound(FIZZ, at, 1.0, 1.2);
                return false;
            }
            if at[1] >= 127.0 && velocity[1] > 0.0 {
                storm(game);
                return false;
            }
            true
        }
        _ => true,
    }
}

pub fn hit(game: &mut Game, shot: Shot, hit: &Hit) {
    let cell = hit.cell();
    match shot {
        Shot::Water => {
            if matches!(
                game.native_block(cell).as_str(),
                "minecraft:air" | "minecraft:snow"
            ) {
                game.set_block(cell, "minecraft:water");
            }
        }
        Shot::Fire => fire(game, cell, hit.at),
        Shot::Essence { .. } => essence(game, hit),
        Shot::Hyperkinesis { power, cost } => hyperkinesis(game, hit, power, cost),
        Shot::Lava => lava(game, hit),
        Shot::Wind => wind(game, hit),
        Shot::Ice => {}
    }
}

const AIR: &str = "minecraft:air";
const WATER: &str = "minecraft:water";
const LAVA: &str = "minecraft:lava";
const FIZZ: &str = "minecraft:block.fire.extinguish";
const REDSTONE: &str = "minecraft:redstone";
const GLOWSTONE: &str = "minecraft:glowstone_dust";
const GUNPOWDER: &str = "minecraft:gunpowder";
const COAL: &str = "minecraft:coal";
const CHARCOAL: &str = "minecraft:charcoal";

fn evaporate(game: &mut Game, centre: [i32; 3]) {
    for dx in -2..=2 {
        for dy in -2..=2 {
            for dz in -2..=2 {
                let pos = [centre[0] + dx, centre[1] + dy, centre[2] + dz];
                if game.native_block(pos) == WATER {
                    game.set_block(pos, AIR);
                    game.play_sound(FIZZ, pos.map(f64::from), 1.0, 1.2);
                }
            }
        }
    }
}

fn clear_weather(game: &mut Game) {
    if !pay::pay(game, &[Coin::Klein(1), Coin::Items(REDSTONE, 1)]) {
        return;
    }
    let raining = game.level.is_raining(&*game.host) == Some(true);
    let thundering = game.level.is_thundering(&*game.host) == Some(true);
    if raining || thundering {
        game.level.set_weather(game.host, 0, 0, false, false);
    }
}

fn storm(game: &mut Game) {
    if game.level.is_thundering(&*game.host) != Some(true)
        || !pay::pay(game, &[Coin::Klein(64), Coin::Items(REDSTONE, 1)])
    {
        return;
    }

    game.level.set_weather(game.host, 0, 300, true, true);
}

fn lava(game: &mut Game, hit: &Hit) {
    match hit.entity {
        Some(mob) => {
            let (damage, seconds) = if pay::pay(game, &[Coin::Klein(2), Coin::Items(REDSTONE, 2)]) {
                (12.0, 30)
            } else {
                (1.0, 10)
            };

            let _ = mob.hurt(game.host, LAVA, damage, None, None);
            let _ = mob.set_remaining_fire_ticks(game.host, seconds * 20);
        }
        None => {
            let cell = hit.cell();
            let mut ways = vec![Coin::Klein(64), Coin::Items(REDSTONE, 1)];
            match cell[0] {
                0 => ways.push(Coin::Items(COAL, 2)),
                1 => ways.push(Coin::Items(CHARCOAL, 2)),
                _ => {}
            }
            if pay::pay(game, &ways) && game.native_block(cell) == AIR {
                game.set_block(cell, LAVA);
            }
        }
    }
}

fn storm_fuel(game: &mut Game) -> bool {
    pay::pay(
        game,
        &[
            Coin::Klein(768),
            Coin::Items(GLOWSTONE, 2),
            Coin::Items(GUNPOWDER, 4),
            Coin::Items(COAL, 12),
            Coin::Items(REDSTONE, 24),
            Coin::Items(CHARCOAL, 48),
        ],
    )
}

fn push_fuel(game: &mut Game) -> bool {
    pay::pay(
        game,
        &[
            Coin::Klein(64),
            Coin::Items(REDSTONE, 1),
            Coin::Items(CHARCOAL, 2),
        ],
    )
}

fn bolt(game: &mut Game, cell: [i32; 3]) {
    game.level
        .strike_lightning(game.host, cell.map(f64::from), false);
}

fn bolts(game: &mut Game, cell: [i32; 3]) {
    bolt(game, cell);
    let mut again = 0;
    while again <= kit::roll(game, 3) {
        bolt(game, cell);
        again += 1;
    }
}

fn push(game: &mut Game, mob: EntityRef, wind: [f64; 3]) {
    let Some(v) = mob.velocity(&*game.host) else {
        return;
    };
    mob.set_velocity(
        game.host,
        [v[0] + wind[0] * 2.0, v[1] + 1.267, v[2] + wind[2] * 2.0],
    );
}

fn wind(game: &mut Game, hit: &Hit) {
    let cell = hit.cell();
    let sky = game.level.lightning_target(game.host, cell).is_some();
    let raining = game.level.is_raining(&*game.host) == Some(true);
    let thundering = game.level.is_thundering(&*game.host) == Some(true);
    if let Some(mob) = hit.entity {
        if sky && raining {
            if storm_fuel(game) {
                bolts(game, cell);
            }
        } else if sky && thundering {
            if storm_fuel(game) {
                bolt(game, cell);
            }
        } else if push_fuel(game) {
            push(game, mob, hit.velocity);
        }
    }
    if raining {
        if sky && storm_fuel(game) {
            bolts(game, cell);
        }
    } else if thundering && sky && storm_fuel(game) {
        bolt(game, cell);
    }
}

fn hyperkinesis(game: &mut Game, hit: &Hit, power: u8, cost: u8) {
    let at = hit.at;
    let reach = 2.0 + f64::from(power);
    let near = game
        .level
        .entities_in(game.host, at.map(|c| c - reach), at.map(|c| c + reach))
        .unwrap_or_default();
    if near
        .into_iter()
        .any(|entity| super::rings::is_player(game, entity))
    {
        return;
    }
    if !charged::consume_hyperkinesis(game, cost) {
        return;
    }
    let size = 1.0 + 2.0 * (f64::from(power) / 3.0);
    nova::blast(game, at, size, nova::COMBUSTION);
}

fn essence(game: &mut Game, hit: &Hit) {
    match hit.entity {
        Some(mob) => morph::transmute(game, mob),
        None if game.native_block(hit.block) == PEDESTAL => pedestal::activate(game, hit.block),
        None => {}
    }
}

const PEDESTAL: &str = "equivalent_rust_2:dark_matter_pedestal";

fn fire(game: &mut Game, centre: [i32; 3], at: [f64; 3]) {
    game.play_sound("minecraft:item.flintandsteel.use", at, 1.0, 1.0);
    for dx in -2..=2 {
        for dy in -2..=2 {
            for dz in -2..=2 {
                let pos = [centre[0] + dx, centre[1] + dy, centre[2] + dz];
                let near = dx.abs().max(dy.abs()).max(dz.abs()) <= 1;
                let block = game.native_block(pos);
                let next = match block.as_str() {
                    "minecraft:air" | "minecraft:snow" if near => Some("minecraft:fire"),
                    "minecraft:obsidian" => Some("minecraft:lava"),
                    "minecraft:sand" => Some("minecraft:glass"),
                    "minecraft:ice" => Some("minecraft:water"),
                    _ => None,
                };
                if let Some(next) = next {
                    game.set_block(pos, next);
                }
            }
        }
    }
}
