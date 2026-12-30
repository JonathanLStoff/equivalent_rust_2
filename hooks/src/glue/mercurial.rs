use std::sync::{Mutex, MutexGuard};

use ee2::emc;
use ee2::item::Item;
use mod_api::*;
use rekkit_hooks::page::{LABEL, Page};
use rekkit_hooks::{Game, machine};
use serde::{Deserialize, Serialize};

use super::charged::{self, Held, Tool};
use super::kit;
use super::smite::unit;

const ITEM: &str = "equivalent_rust_2:mercurial_eye";

const SLOTS: usize = 2;
const TITLE: &str = "Mercurial Eye";
const SIZE: [f32; 2] = [171.0, 134.0];

const PLACES: [[f32; 2]; SLOTS] = [[51.0, 26.0], [105.0, 26.0]];
const INVENTORY: [f32; 2] = [6.0, 55.0];

const KEPT: &str = "PlayerPersisted";
const MOD: &str = "equivalent_rust_2";

const PICKUP: i32 = 0;

const MODES: [&str; 4] = [
    "item.cast.modeextend",
    "item.cast.modecreate",
    "item.cast.modetransmute",
    "item.cast.modepillar",
];

const SNOW_BLOCK: &str = "minecraft:snow_block";

const EMPTY: [&str; 5] = [
    "minecraft:air",
    "minecraft:water",
    "minecraft:lava",
    "minecraft:snow",
    "minecraft:short_grass",
];

const TILE_ENTITIES: [&str; 17] = [
    "minecraft:chest",
    "minecraft:trapped_chest",
    "minecraft:ender_chest",
    "minecraft:furnace",
    "minecraft:blast_furnace",
    "minecraft:smoker",
    "minecraft:hopper",
    "minecraft:dispenser",
    "minecraft:dropper",
    "minecraft:brewing_stand",
    "minecraft:enchanting_table",
    "minecraft:beacon",
    "minecraft:barrel",
    "minecraft:jukebox",
    "minecraft:spawner",
    "equivalent_rust_2:alchemical_chest",
    "equivalent_rust_2:transmutation_tablet",
];

static OPEN: Mutex<Vec<(u128, i32)>> = Mutex::new(Vec::new());

fn windows() -> MutexGuard<'static, Vec<(u128, i32)>> {
    OPEN.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[derive(Default, Serialize, Deserialize)]
struct Eye {
    #[serde(default)]
    build: u8,
    #[serde(default, with = "saved")]
    slots: Vec<Option<Item>>,
}

mod saved {
    use ee2::item::Item;
    use rekkit_core::inventory::ItemStack;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Serialize, Deserialize)]
    struct Saved {
        stack: ItemStack,
        max_damage: u32,
        points: i32,
    }

    pub fn serialize<S: Serializer>(
        slots: &[Option<Item>],
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        slots
            .iter()
            .map(|slot| {
                slot.as_ref().map(|item| Saved {
                    stack: item.stack.clone(),
                    max_damage: item.max_damage,
                    points: item.points,
                })
            })
            .collect::<Vec<Option<Saved>>>()
            .serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Vec<Option<Item>>, D::Error> {
        let saved = Vec::<Option<Saved>>::deserialize(deserializer)?;
        Ok(saved
            .into_iter()
            .map(|slot| {
                slot.map(|saved| Item {
                    stack: saved.stack,
                    max_damage: saved.max_damage,
                    points: saved.points,
                })
            })
            .collect())
    }
}

pub struct Mercurial;

impl Tool for Mercurial {

    fn toggle(&self, game: &mut Game, _held: &mut Held) {
        let Some(player) = owner(game) else {
            return;
        };
        let Some(mut eye) = load(&*game.host, player) else {
            return;
        };
        eye.build = (eye.build + 1) % 4;
        if save(&mut *game.host, player, &eye).is_ok() {
            game.native_chat(MODES[usize::from(eye.build)]);
        }
    }

    fn extra(&self, game: &mut Game, _held: &mut Held) {
        if let Some(uuid) = game.player() {
            open(&mut *game.host, uuid);
        }
    }
}

struct MercurialUse;

#[mod_api::horizon_part]
impl ItemPart for MercurialUse {
    fn use_on(&self, host: HostSide, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else {
            return None;
        };

        if event.hand != Hand::Main {
            return None;
        }
        let mut game = Game::new(host)?.with_player(event.player, Some(event.stack));
        let fail = Some(InteractionResult::Fail);
        let Some(player) = game.host.player(event.player) else {
            return fail;
        };
        let Some(mut eye) = load(&*game.host, player) else {
            return fail;
        };
        let Some(side) = side_index(event.face) else {
            return fail;
        };
        let star = eye.slots[0]
            .as_ref()
            .is_some_and(|item| item.star().is_some());
        let target_id = match eye.slots[1]
            .as_ref()
            .filter(|item| emc::value(item.id()) != 0 && game.is_block(item.id()))
        {
            Some(item) => item.id().to_string(),
            None => return fail,
        };
        let target_emc = emc::value(&target_id);
        let tile_entity = TILE_ENTITIES.contains(&target_id.as_str())
            || TILE_ENTITIES.contains(&game.native_block(event.pos).as_str());
        if !star || tile_entity {
            return fail;
        }
        let pitch = 0.8 / (unit(&mut game) * 0.4 + 0.8);
        if let Some(at) = game.feet() {
            kit::sound(&mut game, at, "wall", 0.8, pitch as f32);
        }
        let charge =
            charged::state_of(&game, event.stack).map_or(0, |held| i32::from(held.state.charge));
        let origin = origin(&game, event.pos, event.face, side, eye.build);
        let mut cells = Vec::new();
        if eye.build == 3 {
            pillar(
                &game, &mut eye, origin, side, charge, target_emc, &mut cells,
            );
        } else {
            wall(
                &game, &mut eye, origin, side, charge, target_emc, &mut cells,
            );
        }

        if save(&mut *game.host, player, &eye).is_err() {
            return fail;
        }
        for cell in cells {
            game.set_block(cell, &target_id);
        }
        Some(InteractionResult::Success)
    }
}

struct MercurialMenu;

#[mod_api::horizon_part]
impl MenuPart for MercurialMenu {
    fn menu_slot_rules(&self, _: &dyn Host, event: &mut MenuSlotRulesEvent<'_>) {
        if event.container == MenuContainer::Main {
            event.may_place = false;
        }
    }

    fn menu_screen(&self, _: &dyn ClientHost, _: &mut MenuScreenEvent<'_>) -> Option<Screen> {
        Some(kit::screen(SIZE, &PLACES, INVENTORY))
    }

    fn menu_screen_draw(&self, _host: &dyn ClientHost, event: &mut MenuScreenDrawEvent<'_>) {
        let mut page = Page::new(
            event.draw,
            event.origin,
            "equivalent_rust_2:gui/mercurial",
            SIZE,
        );
        page.text(TITLE, [52.0, 6.0], LABEL);
        page.text("Klein", [5.0, 24.0], LABEL);
        page.text("Target", [124.0, 24.0], LABEL);
        page.text("Inventory", [5.0, 44.0], LABEL);
    }
}

pub fn register(r: &mut dyn Registrar) {
    let item = r.item_key(ITEM);
    r.item_part(item, MercurialUse);
    r.menu_part(ITEM, MercurialMenu);
}

pub(super) fn side_index(face: [i32; 3]) -> Option<i32> {
    match face {
        [0, -1, 0] => Some(0),
        [0, 1, 0] => Some(1),
        [0, 0, -1] => Some(2),
        [0, 0, 1] => Some(3),
        [-1, 0, 0] => Some(4),
        [1, 0, 0] => Some(5),
        _ => None,
    }
}

fn aim(game: &Game) -> i32 {
    let Some([yaw, pitch]) = game.look() else {
        return 0;
    };
    if pitch > -55.0 && pitch < 55.0 {
        ((yaw * 4.0 / 360.0 + 0.5).floor() as i32 & 3) + 2
    } else if pitch <= -55.0 {
        1
    } else {
        0
    }
}

fn wall_area(aim: i32, side: i32) -> [[i32; 2]; 3] {
    match aim {
        3 | 5 => match side {
            0 => [[0, 0], [-2, 0], [-1, 1]],
            1 => [[0, 0], [0, 2], [-1, 1]],
            2 => [[0, 0], [-1, 1], [-2, 0]],
            3 => [[0, 0], [-1, 1], [0, 2]],
            _ => [[0, 0], [-1, 1], [-1, 1]],
        },
        2 | 4 => match side {
            0 => [[-1, 1], [-2, 0], [0, 0]],
            1 => [[-1, 1], [0, 2], [0, 0]],
            2 | 3 => [[-1, 1], [-1, 1], [0, 0]],
            4 => [[-2, 0], [-1, 1], [0, 0]],
            _ => [[0, 2], [-1, 1], [0, 0]],
        },
        _ => match side {
            0 | 1 => [[-1, 1], [0, 0], [-1, 1]],
            2 => [[-1, 1], [0, 0], [-2, 0]],
            3 => [[-1, 1], [0, 0], [0, 2]],
            4 => [[-2, 0], [0, 0], [-1, 1]],
            _ => [[0, 2], [0, 0], [-1, 1]],
        },
    }
}

fn origin(game: &Game, pos: [i32; 3], face: [i32; 3], side: i32, build: u8) -> [i32; 3] {
    let shift = if game.native_block(pos) == SNOW_BLOCK {
        match side {
            1 => [0, -1, 0],
            2 => [0, 1, 1],
            3 => [0, 1, -1],
            4 => [1, 1, 0],
            5 => [-1, 1, 0],
            _ => [0, 0, 0],
        }
    } else {
        [0, 0, 0]
    };
    let mode = if build == 1 { face } else { [0, 0, 0] };
    std::array::from_fn(|i| pos[i] + shift[i] + mode[i])
}

fn wall(
    game: &Game,
    eye: &mut Eye,
    origin: [i32; 3],
    side: i32,
    charge: i32,
    target: i32,
    cells: &mut Vec<[i32; 3]>,
) {
    let [xs, ys, zs] = wall_area(aim(game), side);
    for dx in charge * xs[0]..=charge * xs[1] {
        for dy in charge * ys[0]..=charge * ys[1] {
            for dz in charge * zs[0]..=charge * zs[1] {
                let cell = [origin[0] + dx, origin[1] + dy, origin[2] + dz];
                if !may_change(game, cell) {
                    continue;
                }
                let now = game.native_block(cell);
                if is_empty(&now) {
                    if eye.build != 2 && spend(&mut eye.slots[0], target) {
                        cells.push(cell);
                    }
                } else if eye.build == 2 {
                    let existing = emc::value(&now);
                    if existing != 0 && spend(&mut eye.slots[0], target - existing) {
                        cells.push(cell);
                    }
                }
            }
        }
    }
}

fn pillar(
    game: &Game,
    eye: &mut Eye,
    origin: [i32; 3],
    side: i32,
    charge: i32,
    target: i32,
    cells: &mut Vec<[i32; 3]>,
) {
    let max = 3 + 3 * charge - 1;
    let (axis, sign) = match side {
        0 => (1, 1),
        1 => (1, -1),
        2 => (2, 1),
        3 => (2, -1),
        4 => (0, 1),
        _ => (0, -1),
    };
    let others = match axis {
        0 => [1, 2],
        1 => [0, 2],
        _ => [0, 1],
    };
    for a in -1..=1 {
        for b in -1..=1 {
            for layer in 0..=max {
                let mut cell = origin;
                cell[others[0]] += a;
                cell[others[1]] += b;
                cell[axis] += sign * layer;
                if !pillar_block(game, eye, cell, layer, target, cells) {
                    break;
                }
            }
        }
    }
}

fn pillar_block(
    game: &Game,
    eye: &mut Eye,
    cell: [i32; 3],
    layer: i32,
    target: i32,
    cells: &mut Vec<[i32; 3]>,
) -> bool {
    if !is_empty(&game.native_block(cell)) {
        return layer <= 4;
    }
    if !may_change(game, cell) {
        return false;
    }
    if spend(&mut eye.slots[0], target) {
        cells.push(cell);
    }
    true
}

fn is_empty(id: &str) -> bool {
    EMPTY.contains(&id)
}

fn spend(slot: &mut Option<Item>, cost: i32) -> bool {
    let Some(star) = slot.as_mut() else {
        return false;
    };
    if star.star().is_none() {
        return false;
    }
    if cost >= 0 {
        star.drain(cost)
    } else {
        star.charge(-cost)
    }
}

fn may_change(game: &Game, pos: [i32; 3]) -> bool {
    let Some(player) = game.player().and_then(|id| game.host.player(id)) else {
        return false;
    };
    player.may_interact(&*game.host, pos).unwrap_or(false)
        && player.may_build(&*game.host).unwrap_or(false)
}

fn owner(game: &Game) -> Option<PlayerRef> {
    game.player().and_then(|uuid| game.host.player(uuid))
}

fn load(host: &dyn ServerHost, player: PlayerRef) -> Option<Eye> {
    let own = match player.persistent_data(host)?.get(&KEPT.into()) {
        Some(Tag::Compound(kept)) => match kept.get(&MOD.into()) {
            Some(Tag::Compound(own)) => Some(machine::load::<Eye>(own)?),
            _ => None,
        },
        _ => None,
    };
    let mut eye = own.unwrap_or_default();
    eye.slots.resize_with(SLOTS, || None);
    Some(eye)
}

fn save(host: &mut dyn ServerHost, player: PlayerRef, eye: &Eye) -> Result<(), ()> {
    let mut data = player.persistent_data(host).ok_or(())?;
    let mut kept = match data.get(&KEPT.into()) {
        Some(Tag::Compound(kept)) => kept.clone(),
        _ => Compound::default(),
    };
    let mut own = Compound::default();
    machine::store(&mut own, eye);
    kept.insert(MOD.into(), Tag::Compound(own));
    data.insert(KEPT.into(), Tag::Compound(kept));
    player.set_persistent_data(host, data).map_err(|_| ())
}

fn open(host: &mut dyn ServerHost, uuid: u128) {
    let Some(player) = host.player(uuid) else {
        return;
    };
    let Some(menu) = host
        .menu_keys()
        .into_iter()
        .find(|key| key.id(host) == ITEM)
    else {
        return;
    };
    let opened = player.open_mod_menu(
        host,
        menu,
        Text::literal(TITLE),
        Vec::new(),
        None,
        MenuReplace::CloseFirst,
    );
    if let Ok(Some(window)) = opened {
        windows().push((uuid, window));
    }
}

pub fn clicked(
    host: &mut dyn ServerHost,
    uuid: u128,
    window: i32,
    slot: i32,
    button: i32,
    mode: i32,
) {
    if !windows().contains(&(uuid, window)) || mode != PICKUP || !matches!(button, 0 | 1) {
        return;
    }
    let Some(menu) = host.menu(uuid, window) else {
        return;
    };
    let Ok(slot) = usize::try_from(slot) else {
        return;
    };
    let Some(game) = Game::new(host).map(|game| game.with_player(uuid, None)) else {
        return;
    };
    let Some(player) = game.host.player(uuid) else {
        return;
    };
    let Some(mut eye) = load(&*game.host, player) else {
        return;
    };

    let place = match slot.checked_sub(SLOTS) {
        None => None,
        Some(i) => {
            let index = match i {
                0..=26 => i + 9,
                27..=35 => i - 27,
                _ => return,
            };
            Some(ItemPlace::PlayerSlot {
                player: uuid,
                slot: i32::try_from(index).unwrap_or(0),
            })
        }
    };
    let right = button == 1;
    let raw_here = match &place {
        Some(place) => place.stack(&mut *game.host),
        None => None,
    };
    let cursor_raw = menu.cursor().stack(&mut *game.host);
    let mut cursor = cursor_raw.as_ref().map(|stack| kit::seen(&game, stack));
    let mut here = match &place {
        Some(_) => raw_here.as_ref().map(|stack| kit::seen(&game, stack)),
        None => eye.slots[slot].take(),
    };
    let accepts = match (&place, slot) {
        (Some(_), _) => true,
        (None, 0) => cursor.as_ref().is_none_or(|item| item.id() != ITEM),
        _ => cursor
            .as_ref()
            .is_none_or(|item| item.id() != ITEM && emc::value(item.id()) != 0),
    };
    if !trade(&mut here, &mut cursor, right, accepts) {
        return;
    }
    let Some(new_cursor) = raw_of(&game, cursor) else {
        return;
    };
    let mut changes = vec![(menu.cursor(), cursor_raw, new_cursor)];
    match place {
        Some(place) => {
            let Some(new_here) = raw_of(&game, here) else {
                return;
            };
            changes.push((place, raw_here, new_here));
        }
        None => eye.slots[slot] = here,
    }
    let committed = game.host.transaction(|host, tx| {
        for (place, old, new) in &changes {
            set(host, tx, place, old.as_ref(), new.as_ref())?;
        }
        save(host, player, &eye)
    });
    if committed.is_ok() {
        let shown: Vec<Option<ItemStack>> = eye
            .slots
            .iter()
            .map(|slot| slot.as_ref().and_then(|item| kit::made(&game, item)))
            .collect();
        let _ = game.host.menu_set_items(uuid, window, shown);
    }
}

pub fn closed(_host: &mut dyn ServerHost, uuid: u128, window: i32) {
    windows().retain(|&entry| entry != (uuid, window));
}

pub fn stopped() {
    windows().clear();
}

fn trade(slot: &mut Option<Item>, cursor: &mut Option<Item>, right: bool, accepts: bool) -> bool {
    let Some(mut held) = cursor.take() else {
        let Some(mut item) = slot.take() else {
            return false;
        };
        let take = if right {
            item.stack.count.div_ceil(2)
        } else {
            item.stack.count
        };
        *cursor = Some(item.with_count(take));
        item.stack.count -= take;
        if item.stack.count > 0 {
            *slot = Some(item);
        }
        return true;
    };
    match slot.take() {
        None if accepts => {
            let put = if right {
                1
            } else {
                held.stack.count.min(held.stack.max_stack_size)
            };
            *slot = Some(held.with_count(put));
            held.stack.count -= put;
            if held.stack.count > 0 {
                *cursor = Some(held);
            }
            true
        }
        Some(mut there) if there.same(&held) => {
            let put = (if right { 1 } else { held.stack.count }).min(there.room());
            if put == 0 {
                *slot = Some(there);
                *cursor = Some(held);
                return false;
            }
            there.stack.count += put;
            held.stack.count -= put;
            *slot = Some(there);
            if held.stack.count > 0 {
                *cursor = Some(held);
            }
            true
        }
        Some(there) if accepts && !right && held.stack.count <= held.stack.max_stack_size => {
            *slot = Some(held);
            *cursor = Some(there);
            true
        }
        other => {
            *slot = other;
            *cursor = Some(held);
            false
        }
    }
}

fn raw_of(game: &Game, item: Option<Item>) -> Option<Option<ItemStack>> {
    match item {
        None => Some(None),
        Some(item) => kit::made(game, &item).map(Some),
    }
}

fn set(
    host: &mut dyn ServerHost,
    tx: &Transaction,
    place: &ItemPlace,
    old: Option<&ItemStack>,
    new: Option<&ItemStack>,
) -> Result<(), ()> {
    if place.stack(host).as_ref() != old {
        return Err(());
    }
    if let Some(old) = old
        && place.extract(host, tx, &ItemResource::of(old), old.count()) != old.count()
    {
        return Err(());
    }
    if let Some(new) = new
        && place.insert(host, tx, &ItemResource::of(new), new.count()) != new.count()
    {
        return Err(());
    }
    Ok(())
}
