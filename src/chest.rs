use serde::{Deserialize, Serialize};

use crate::condenser;
use crate::item::{insert, take_one, Item, Slots};

pub const SLOTS: usize = 113;
pub const SHOWN: usize = 104;

const REPAIR_CHARM: &str = "equivalent_rust_2:talisman_of_repair";
const INTERDICTION_TORCH: &str = "equivalent_rust_2:interdiction_torch";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Chest {

    #[serde(default)]
    pub repair_timer: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flags {
    pub repair: bool,
    pub attraction: bool,
    pub interdiction: bool,
}

pub fn flags<'a>(items: impl Iterator<Item = (&'a str, u32)>) -> Flags {
    items.fold(Flags::default(), |mut flags, (id, damage)| {
        match id {
            REPAIR_CHARM => flags.repair = true,
            INTERDICTION_TORCH if damage == 0 => flags.interdiction = true,
            _ if condenser::is_attraction(id) => flags.attraction = true,
            _ => {}
        }
        flags
    })
}

pub fn repair_due(timer: &mut i32) -> bool {
    let due = *timer >= 20;
    if due {
        *timer = 0;
    }
    *timer += 1;
    due
}

pub fn mends(damage: u32, max_damage: u32, charged: bool) -> bool {
    !charged && max_damage > 0 && damage >= 1
}

pub fn add(slots: &mut Slots, item: Item) -> Option<Item> {
    insert(slots, 0..SLOTS, item)
}

const PRODUCTS: [&str; 5] = [
    "equivalent_rust_2:red_matter",
    "equivalent_rust_2:dark_matter",
    "minecraft:diamond",
    "minecraft:gold_ingot",
    "minecraft:iron_ingot",
];

const BITES: usize = 10;

pub fn condense(
    slots: &mut Slots,
    from: usize,
    stored: &mut i32,
    valid: &dyn Fn(&Item) -> bool,
) -> bool {
    let end = slots.len();
    let worth = |slot: &Option<Item>| {
        let item = slot.as_ref()?;
        let known = condenser::valid_material(item, valid);
        known.then(|| (item.emc(), item.stack.count))
    };
    let input = slots.get(from..).unwrap_or_default();
    let least = input.iter().filter_map(worth).map(|(emc, _)| emc).min();
    for id in PRODUCTS {
        let price = crate::emc::value(id);
        if least.unwrap_or(0) >= price {
            return false;
        }
        let cheaper = slots.get(from..).unwrap_or_default().iter();
        let cheaper = cheaper.filter_map(worth).filter(|(emc, _)| *emc < price);
        let tier: i64 = cheaper.map(|(e, n)| i64::from(e) * i64::from(n)).sum();
        if tier + i64::from(*stored) < i64::from(price) {
            continue;
        }
        for _ in 0..BITES {
            if tier + i64::from(*stored) < i64::from(price) {
                break;
            }
            let next = (from..end).find_map(|at| {
                let (emc, _) = worth(&slots[at])?;
                (emc < price).then_some((at, emc))
            });
            let Some((at, emc)) = next else {
                break;
            };
            take_one(&mut slots[at]);
            *stored = stored.saturating_add(emc);
        }
        let mut made = Item::new(id, 1);
        made.stack.max_stack_size = 64;
        let fits = |slot: &Option<Item>| match slot {
            None => true,
            Some(there) => there.same(&made) && there.room() > 0,
        };
        if *stored >= price && slots[from..].iter().any(fits) {
            insert(slots, from..end, made);
            *stored -= price;
        }
        return true;
    }
    false
}
