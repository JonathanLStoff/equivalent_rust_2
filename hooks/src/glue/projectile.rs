use super::impacts::{self, Hit};
use mod_api::*;
use rekkit_hooks::{Game, bridge};
use std::sync::{Mutex, MutexGuard};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shot {

    Water,

    Lava,

    Wind,

    Fire,

    Ice,

    Essence { charge: u8 },

    Hyperkinesis { power: u8, cost: u8 },
}

struct Flight {
    entity: EntityRef,
    level: LevelRef,
    owner: u128,
    shot: Shot,
    velocity: [f64; 3],
    age: u32,
}

static FLIGHTS: Mutex<Vec<Flight>> = Mutex::new(Vec::new());

fn flights() -> MutexGuard<'static, Vec<Flight>> {
    FLIGHTS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn register(_r: &mut dyn Registrar) {}

fn speed(shot: Shot) -> f32 {
    match shot {
        Shot::Fire => 1.999,
        Shot::Ice => 1.5,
        Shot::Lava => 0.991,
        Shot::Water | Shot::Wind | Shot::Essence { .. } | Shot::Hyperkinesis { .. } => 1.991,
    }
}

fn lifetime(shot: Shot) -> u32 {
    match shot {
        Shot::Essence { .. } => 120,
        _ => 60,
    }
}

pub fn launch(game: &mut Game, shot: Shot) {
    let Some(owner) = game.player() else {
        return;
    };
    let Some(thrower) = game.host.player(owner).map(|p| LivingRef::new(p.entity())) else {
        return;
    };
    let Ok(kind) = Identifier::parse("minecraft:snowball") else {
        return;
    };
    let snowball = rekkit_core::inventory::ItemStack::new("minecraft:snowball".to_string(), 1);
    let Some(stack) = game.engine(&bridge::engine_stack(&snowball)) else {
        return;
    };
    let thrown =
        game.host
            .spawn_projectile_from_rotation(thrower, &kind, &stack, 0.0, speed(shot), 0.0);
    let Some(entity) = thrown.map(|projectile| projectile.entity()) else {
        return;
    };

    if shot == Shot::Ice {
        return;
    }
    let Some(velocity) = entity.velocity(&*game.host) else {
        return;
    };
    let level = game.level;
    flights().push(Flight {
        entity,
        level,
        owner,
        shot,
        velocity,
        age: 0,
    });
}

pub fn tick(host: &mut dyn ServerHost, event: &mut LevelTickPostEvent) {
    let mine: Vec<Flight> = flights()
        .extract_if(.., |flight| flight.level == event.level)
        .collect();
    for mut flight in mine {
        let mut game = Game::at(&mut *host, event.level).with_player(flight.owner, None);
        if advance(&mut game, &mut flight) {
            flights().push(flight);
        }
    }
}

fn advance(game: &mut Game, flight: &mut Flight) -> bool {
    let Some(at) = flight.entity.position(&*game.host) else {
        return false;
    };
    flight.age += 1;
    if flight.age > lifetime(flight.shot)
        || !impacts::fly(game, flight.shot, flight.entity, at, flight.velocity)
    {
        flight.entity.discard(&mut *game.host);
        return false;
    }
    flight.entity.set_velocity(&mut *game.host, flight.velocity);
    true
}

pub fn impact(host: &mut dyn ServerHost, event: &mut ProjectileImpactEvent<'_>) {
    let Some(projectile) = host.entity(event.projectile) else {
        return;
    };
    let found = flights()
        .extract_if(.., |flight| flight.entity == projectile)
        .next();
    let Some(flight) = found else {
        return;
    };
    event.cancelled = true;
    let hit = Hit {
        entity: event.entity.and_then(|id| host.entity(id)),
        block: event.block,
        face: event.face,
        at: event.at,
        velocity: flight.velocity,
    };
    let mut game = Game::at(&mut *host, flight.level).with_player(flight.owner, None);
    impacts::hit(&mut game, flight.shot, &hit);
    flight.entity.discard(&mut *game.host);
}

pub fn hears() -> bool {
    !flights().is_empty()
}

pub fn stopped() {
    flights().clear();
}
