use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::charged::Action;
use mod_api::*;
use rekkit_hooks::Game;

const HEAD: usize = 0;
const CHEST: usize = 1;
const LEGS: usize = 2;
const FEET: usize = 3;
const SLOTS: [EquipmentSlot; 4] = [
    EquipmentSlot::Head,
    EquipmentSlot::Chest,
    EquipmentSlot::Legs,
    EquipmentSlot::Feet,
];

const COOLDOWN: i32 = 20;
const JUMP_BOOST: f32 = 0.1;
const SHOCK_DROP: f64 = 0.97;
const SHOCK_PUSH: f64 = 0.2;
const SHOCK_LIFT: f64 = 0.06;

const SHOCK_CAP: f64 = 1.0;

const SHOCK_REACH: f64 = 7.0;
const SHOCK_PROJECTILE_REACH: f64 = 5.0;
const BLAST_POWER: f32 = 4.0;
const SHOCK_KINDS: [&str; 2] = ["minecraft:arrow", "minecraft:fireball"];

const DRAG_REACH: f64 = 5.0;
const DRAG: f64 = 0.1;
const AIR: &str = "minecraft:air";
const FALL: &str = "minecraft:fall";

const RELEASE_REACH: f64 = 150.0;
const RAY_STEP: f64 = 0.1;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tier {
    Dark,
    Red,

    Plus,
}

impl Tier {

    fn fall(self) -> f32 {
        match self {
            Self::Dark => 5.0,
            Self::Red => 10.0,
            Self::Plus => 15.0,
        }
    }
}

const PIECES: [(&str, Tier, usize); 12] = [
    ("equivalent_rust_2:dark_matter_helmet", Tier::Dark, HEAD),
    ("equivalent_rust_2:dark_matter_armor", Tier::Dark, CHEST),
    ("equivalent_rust_2:dark_matter_greaves", Tier::Dark, LEGS),
    ("equivalent_rust_2:dark_matter_boots", Tier::Dark, FEET),
    ("equivalent_rust_2:red_matter_helmet", Tier::Red, HEAD),
    ("equivalent_rust_2:red_matter_armor", Tier::Red, CHEST),
    ("equivalent_rust_2:red_matter_greaves", Tier::Red, LEGS),
    ("equivalent_rust_2:red_matter_boots", Tier::Red, FEET),
    ("equivalent_rust_2:abyss_helmet", Tier::Plus, HEAD),
    ("equivalent_rust_2:infernal_armor", Tier::Plus, CHEST),
    ("equivalent_rust_2:gravity_greaves", Tier::Plus, LEGS),
    ("equivalent_rust_2:hurricane_boots", Tier::Plus, FEET),
];

struct Seen {
    id: u32,
    worn: Vec<(Tier, usize)>,
    fireproof: bool,
}

#[derive(Clone, Copy, Default)]
struct Mode {
    offensive: bool,
    movement: bool,
    cooldown: i32,
}

const HOTBAR: i32 = 9;
const FIREPROOF: [&str; 3] = [
    "equivalent_rust_2:volcanite_amulet",
    "equivalent_rust_2:ring_of_ignition",
    "equivalent_rust_2:ring_of_arcana",
];

const FIRE: [&str; 7] = [
    "minecraft:in_fire",
    "minecraft:on_fire",
    "minecraft:campfire",
    "minecraft:lava",
    "minecraft:hot_floor",
    "minecraft:fireball",
    "minecraft:unattributed_fireball",
];

static SEEN: Mutex<BTreeMap<u128, Seen>> = Mutex::new(BTreeMap::new());
static MODES: Mutex<BTreeMap<u128, Mode>> = Mutex::new(BTreeMap::new());

fn locked<T>(map: &Mutex<T>) -> MutexGuard<'_, T> {
    map.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn register(_r: &mut dyn Registrar) {}

pub fn player_tick(host: &mut dyn ServerHost, player: PlayerRef) {
    let Some(base) = Game::new(host) else {
        return;
    };
    let uuid = player.uuid();
    let mut game = base.with_player(uuid, None);
    let me = player.entity();
    let worn = worn(&game, me);
    let fireproof = wears(&worn, &[CHEST], Tier::Plus)
        || (0..HOTBAR).any(|slot| {
            let place = ItemPlace::PlayerSlot { player: uuid, slot };
            let held = place.stack(&mut *game.host);
            held.is_some_and(|stack| FIREPROOF.contains(&game.item_id(stack.item()).as_str()))
        });
    {
        let mut seen = locked(&SEEN);
        let entry = seen.entry(uuid).or_insert(Seen {
            id: me.id(),
            worn: Vec::new(),
            fireproof: false,
        });
        entry.id = me.id();
        entry.worn = worn.clone();
        entry.fireproof = fireproof;
    }
    let mut mode = mode_of(uuid);
    mode.cooldown = (mode.cooldown - 1).max(0);
    if wears(&worn, &[LEGS], Tier::Plus) {
        drag(&mut game);
    }
    if game.is_sneaking() && mode.offensive && wears(&worn, &[LEGS], Tier::Plus) {
        shockwave(&mut game, me);
    }
    set_mode(uuid, mode);
}

pub fn press(game: &mut Game, action: Action) {
    let Some(uuid) = game.player else {
        return;
    };
    let worn = locked(&SEEN)
        .get(&uuid)
        .map(|seen| seen.worn.clone())
        .unwrap_or_default();
    let mut mode = mode_of(uuid);
    let ready = mode.cooldown <= 0;
    match action {
        Action::Charge if ready && wears(&worn, &[HEAD, CHEST, LEGS], Tier::Plus) => {
            mode.offensive = !mode.offensive;
            mode.cooldown = COOLDOWN;
            game.native_chat(if mode.offensive {
                "RM Infernal Offensive Mode Active."
            } else {
                "RM Infernal Offensive Mode Disabled."
            });
        }
        Action::Toggle if ready && wears(&worn, &[FEET], Tier::Plus) => {
            mode.movement = !mode.movement;
            mode.cooldown = COOLDOWN;
            game.native_chat(if mode.movement {
                "RM Infernal Movement Enhancement Active."
            } else {
                "RM Infernal Movement Enhancement Disabled."
            });
        }
        Action::Extra if mode.offensive && wears(&worn, &[CHEST], Tier::Plus) => {
            combustion(game);
        }
        Action::Release if mode.offensive && wears(&worn, &[HEAD], Tier::Plus) => {
            release(game);
        }
        _ => return,
    }
    set_mode(uuid, mode);
}

pub fn hurt(event: &mut LivingIncomingDamageEvent<'_>) {
    if event.kind != "minecraft:player" {
        return;
    }
    let Ok(id) = u32::try_from(event.entity) else {
        return;
    };
    let worn = locked(&SEEN)
        .values()
        .find(|seen| seen.id == id)
        .map(|seen| seen.worn.clone());
    let Some(worn) = worn else {
        return;
    };
    let mut start = event.container.new_damage();
    let boots = worn.iter().find(|(_, slot)| *slot == FEET);
    let fell = event.source.damage_type == FALL;
    if let Some(&(tier, _)) = boots.filter(|_| fell) {
        start -= start.min(tier.fall());
    }
    let absorbed: f32 = worn
        .iter()
        .filter(|(_, slot)| !fell || *slot != FEET)
        .map(|&(tier, slot)| {
            let (ratio, most) = share(tier, slot);
            (start * ratio).min(most)
        })
        .sum();
    event.container.set_new_damage((start - absorbed).max(0.0));
}

pub fn fireproof(event: &mut EntityInvulnerabilityCheckEvent<'_>) {
    if !FIRE.contains(&event.source.damage_type) {
        return;
    }
    let players = locked(&SEEN);
    let mut same = players
        .values()
        .filter(|seen| u32::try_from(event.entity) == Ok(seen.id));
    if same.any(|seen| seen.fireproof) {
        event.invulnerable = true;
    }
}

pub fn jump_boost(entity: u32) -> f32 {
    let wearer = locked(&SEEN)
        .iter()
        .find(|(_, seen)| seen.id == entity && wears(&seen.worn, &[FEET], Tier::Plus))
        .map(|(uuid, _)| *uuid);
    match wearer {
        Some(uuid) if mode_of(uuid).movement => JUMP_BOOST,
        _ => 0.0,
    }
}

pub fn player_of(entity: u32) -> Option<u128> {
    locked(&SEEN)
        .iter()
        .find(|(_, seen)| seen.id == entity)
        .map(|(uuid, _)| *uuid)
}

fn share(tier: Tier, slot: usize) -> (f32, f32) {
    let body = slot == CHEST || slot == LEGS;
    match (tier, body) {
        (Tier::Dark, false) => (0.2, 100.0),
        (Tier::Dark, true) => (0.3, 150.0),
        (Tier::Red, false) => (0.2, 150.0),
        (Tier::Red, true) => (0.3, 225.0),
        (Tier::Plus, false) => (0.2, 250.0),
        (Tier::Plus, true) => (0.3, 375.0),
    }
}

fn worn(game: &Game, me: EntityRef) -> Vec<(Tier, usize)> {
    let Some(living) = game.host.living(me) else {
        return Vec::new();
    };
    let mut worn = Vec::new();
    for (at, slot) in SLOTS.into_iter().enumerate() {
        let Some(item) = living.equipment(&*game.host, slot) else {
            continue;
        };
        let id = game.stack(&item).item;
        if let Some(&(_, tier, _)) = PIECES.iter().find(|piece| piece.0 == id) {
            worn.push((tier, at));
        }
    }
    worn
}

fn wears(worn: &[(Tier, usize)], slots: &[usize], tier: Tier) -> bool {
    worn.iter()
        .any(|&(worn_tier, slot)| worn_tier == tier && slots.contains(&slot))
}

fn mode_of(uuid: u128) -> Mode {
    locked(&MODES).get(&uuid).copied().unwrap_or_default()
}

fn set_mode(uuid: u128, mode: Mode) {
    locked(&MODES).insert(uuid, mode);
}

fn drag(game: &mut Game) {
    let Some(feet) = game.feet() else {
        return;
    };
    let (min, max) = (feet.map(|v| v - DRAG_REACH), feet.map(|v| v + DRAG_REACH));
    let found = game
        .level
        .entities_in(game.host, min, max)
        .unwrap_or_default();
    for entity in found {
        if game.host.living(entity).is_none() {
            continue;
        }
        let Some(kind) = entity
            .kind(&*game.host)
            .map(|k| k.id(&*game.host).to_string())
        else {
            continue;
        };
        if kind == "minecraft:player" {
            continue;
        }
        let Some(motion) = entity.velocity(&*game.host) else {
            continue;
        };
        if motion[0] > 0.0 || motion[2] > 0.0 {
            let _ = entity.set_velocity(game.host, [motion[0] * DRAG, motion[1], motion[2] * DRAG]);
        }
    }
}

fn release(game: &mut Game) {
    let Some([eye, look]) = game.sight() else {
        return;
    };
    let steps = (RELEASE_REACH / RAY_STEP) as i32;
    let hit = (0..=steps).find_map(|i| {
        let along =
            std::array::from_fn::<f64, 3, _>(|k| eye[k] + look[k] * RAY_STEP * f64::from(i));
        let cell = along.map(|c| c.floor() as i32);
        (game.native_block(cell) != AIR).then_some(cell)
    });
    if let Some(cell) = hit {
        game.level
            .strike_lightning(game.host, cell.map(f64::from), false);
    }
}

fn shockwave(game: &mut Game, me: EntityRef) {
    let (Some(from), Some(feet)) = (me.position(&*game.host), game.feet()) else {
        return;
    };
    if let Some(motion) = me.velocity(&*game.host) {
        let _ = me.set_velocity(game.host, [motion[0], motion[1] - SHOCK_DROP, motion[2]]);
    }
    let reach = |r: f64| (feet.map(|v| v - r), feet.map(|v| v + r));
    let (min, max) = reach(SHOCK_REACH);
    let found = game
        .level
        .entities_in(game.host, min, max)
        .unwrap_or_default();
    for entity in found {
        if entity == me {
            continue;
        }
        let Some(kind) = entity
            .kind(&*game.host)
            .map(|k| k.id(&*game.host).to_string())
        else {
            continue;
        };
        let living = game.host.living(entity).is_some();
        let projectile = SHOCK_KINDS.contains(&kind.as_str());
        if (!living || kind == "minecraft:player") && !projectile {
            continue;
        }
        let Some(at) = entity.position(&*game.host) else {
            continue;
        };
        if projectile && (0..3).any(|i| (at[i] - feet[i]).abs() > SHOCK_PROJECTILE_REACH) {
            continue;
        }
        let Some(motion) = entity.velocity(&*game.host) else {
            continue;
        };
        let next = [
            motion[0] + push_along(at[0] - from[0]),
            motion[1] + SHOCK_LIFT,
            motion[2] + push_along(at[2] - from[2]),
        ];
        let _ = entity.set_velocity(game.host, next);
    }
}

fn push_along(gap: f64) -> f64 {
    if gap.abs() < 0.001 {
        return 0.0;
    }
    (SHOCK_PUSH / gap).clamp(-SHOCK_CAP, SHOCK_CAP)
}

fn combustion(game: &mut Game) {
    let Some(at) = game.feet() else {
        return;
    };
    let level = game.level;
    let _ = level.explode(
        game.host,
        None,
        at,
        BLAST_POWER,
        false,
        ExplosionInteraction::Block,
        ExplosionSettings::default(),
    );
}
