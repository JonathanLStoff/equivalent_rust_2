use std::ops::Range;

use rekkit_core::side::Direction;
use serde::{Deserialize, Serialize};

use crate::item::{insert, take_one, Item, Slots};

const STACK_LIMIT: u32 = 64;
const KLEIN_BURN: i32 = 1600;
const KLEIN_POINTS: i32 = 32;
const WOOD_BURN: i32 = 300;

pub trait World {

    fn smelt(&mut self, input: &Item) -> Option<Item>;

    fn burn_time(&mut self, item: &Item) -> i32;

    fn is_wood(&self, item: &Item) -> bool;

    fn remainder(&mut self, item: &Item) -> Option<Item>;

    fn roll(&mut self, n: u32) -> u32;

    fn to_chest(&mut self, item: Item) -> bool;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    Dark,
    Red,
}

impl Tier {

    pub fn slots(self) -> usize {
        match self {
            Tier::Dark => 19,
            Tier::Red => 27,
        }
    }

    pub fn feed(self) -> Range<usize> {
        match self {
            Tier::Dark => 2..10,
            Tier::Red => 2..14,
        }
    }

    pub fn output(self) -> usize {
        match self {
            Tier::Dark => 10,
            Tier::Red => 14,
        }
    }

    pub fn overflow(self) -> Range<usize> {
        match self {
            Tier::Dark => 11..19,
            Tier::Red => 15..27,
        }
    }

    pub fn threshold(self) -> i32 {
        match self {
            Tier::Dark => 9,
            Tier::Red => 3,
        }
    }

    pub fn span(self) -> i32 {
        match self {
            Tier::Dark => 10,
            Tier::Red => 3,
        }
    }

    pub fn divisor(self) -> i32 {
        match self {
            Tier::Dark => 16,
            Tier::Red => 48,
        }
    }

    pub fn klein_points(self, probe: bool) -> i32 {
        match self {
            Tier::Dark if probe => 0,
            _ => KLEIN_POINTS,
        }
    }

    fn ore_bonus(self, world: &mut dyn World, id: &str) -> bool {
        match self {
            Tier::Dark => world.roll(2) == 0 && is_ore(id),
            Tier::Red => is_ore(id),
        }
    }

    pub fn side(self, side: Direction) -> Range<usize> {
        match (self, side) {
            (Tier::Dark, Direction::Up) => 0..1,
            (Tier::Dark, _) => 1..self.slots(),
            (Tier::Red, Direction::Down) => 0..1,
            (Tier::Red, Direction::Up) => 1..self.output(),
            (Tier::Red, _) => self.output()..self.slots(),
        }
    }
}

pub fn is_ore(id: &str) -> bool {
    matches!(
        id,
        "minecraft:coal_ore"
            | "minecraft:deepslate_coal_ore"
            | "minecraft:iron_ore"
            | "minecraft:deepslate_iron_ore"
            | "minecraft:gold_ore"
            | "minecraft:deepslate_gold_ore"
            | "minecraft:diamond_ore"
            | "minecraft:deepslate_diamond_ore"
            | "minecraft:lapis_ore"
            | "minecraft:deepslate_lapis_ore"
            | "minecraft:redstone_ore"
            | "minecraft:deepslate_redstone_ore"
            | "minecraft:raw_iron"
            | "minecraft:raw_gold"
            | "minecraft:raw_copper"
            | "minecraft:raw_iron_block"
            | "minecraft:raw_gold_block"
            | "minecraft:raw_copper_block"
    )
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Furnace {

    #[serde(default)]
    pub burn_time: i32,

    #[serde(default)]
    pub cook_time: i32,

    #[serde(default)]
    pub current_burn: i32,

    #[serde(default)]
    pub cooking: bool,
}

fn is_sapling(id: &str) -> bool {
    id.ends_with("_sapling") || id == "minecraft:mangrove_propagule"
}

fn is_log(id: &str) -> bool {
    id.ends_with("_log")
}

fn fuel_value(world: &mut dyn World, item: &mut Item, points: i32) -> i32 {
    if item.star().is_some() {
        return if item.drain(points) { KLEIN_BURN } else { 0 };
    }
    if world.is_wood(item) {
        return WOOD_BURN;
    }
    match item.id() {
        "minecraft:stick" => 100,

        "minecraft:coal" | "minecraft:charcoal" => 6400,
        "minecraft:lava_bucket" => 3200,
        "equivalent_rust_2:alchemical_coal" => 25_600,
        "equivalent_rust_2:mobius_fuel" => 102_400,
        "equivalent_rust_2:aeternalis_fuel" => 409_600,
        id if is_sapling(id) => 100,
        _ => world.burn_time(item),
    }
}

fn scaled(value: i32, width: i32, span: i32) -> i32 {
    i32::try_from(i64::from(value) * i64::from(width) / i64::from(span)).unwrap_or(width)
}

fn take_slot(slots: &mut Slots, index: usize) -> Option<Item> {
    slots.get_mut(index).and_then(Option::take)
}

fn refill(tier: Tier, slots: &mut Slots) {
    if !matches!(slots.get(1), Some(None)) {
        return;
    }
    let Some(from) = tier.feed().find(|&i| matches!(slots.get(i), Some(Some(_)))) else {
        return;
    };
    let moved = take_slot(slots, from);
    if let Some(slot) = slots.get_mut(1) {
        *slot = moved;
    }
}

fn park(slots: &mut Slots, range: Range<usize>, item: Item) -> Option<Item> {
    let Some(index) = range
        .into_iter()
        .find(|&i| matches!(slots.get(i), Some(None)))
    else {
        return Some(item);
    };
    if let Some(slot) = slots.get_mut(index) {
        *slot = Some(item);
    }
    None
}

fn clear_output(tier: Tier, slots: &mut Slots, world: &mut dyn World) -> bool {
    let out = tier.output();
    let Some(item) = take_slot(slots, out) else {
        return true;
    };
    let left = if world.to_chest(item.clone()) {
        None
    } else {
        insert(slots, tier.overflow(), item)
    };
    let done = left.is_none();
    if let Some(slot) = slots.get_mut(out) {
        *slot = left;
    }
    done
}

fn ready(tier: Tier, slots: &mut Slots, world: &mut dyn World) -> Option<Item> {
    refill(tier, slots);
    let input = slots.get(1)?.clone()?;
    let result = world.smelt(&input)?;
    let open = slots
        .get(tier.output())
        .and_then(Option::as_ref)
        .is_none_or(|item| {
            item.same(&result)
                && item.stack.count < STACK_LIMIT
                && item.stack.count < result.stack.max_stack_size
        });
    (open || clear_output(tier, slots, world)).then_some(result)
}

fn consume(slots: &mut Slots, index: usize, world: &mut dyn World) {
    let Some(item) = slots.get(index).cloned().flatten() else {
        return;
    };
    let rest = world.remainder(&item);
    if let Some(slot) = slots.get_mut(index) {
        match rest {
            Some(rest) => *slot = Some(rest),
            None => {
                take_one(slot);
            }
        }
    }
}

fn smelt(tier: Tier, slots: &mut Slots, result: Item, world: &mut dyn World) {
    let Some(input) = slots.get(1).cloned().flatten() else {
        return;
    };
    let mut bonus = false;
    let output = match take_slot(slots, tier.output()) {
        None => {
            let mut fresh = result.clone();
            if tier.ore_bonus(world, input.id()) {
                fresh.stack.count += 1;
            }
            Some(fresh)
        }
        Some(mut item) if item.id() == result.id() => {
            item.stack.count += result.stack.count;
            if tier.ore_bonus(world, input.id()) {
                if item.stack.count < result.stack.max_stack_size {
                    item.stack.count += 1;
                } else {
                    bonus = true;
                }
            }
            Some(item)
        }
        other => other,
    };
    let output = match output {
        Some(item) if item.stack.count == result.stack.max_stack_size => {
            let left = if world.to_chest(item.clone()) {
                None
            } else {
                park(slots, tier.overflow(), item)
            };
            match left {
                None if bonus => Some(result.clone()),
                None => None,
                kept => kept,
            }
        }
        other => other,
    };
    if let Some(slot) = slots.get_mut(tier.output()) {
        *slot = output;
    }
    consume(slots, 1, world);
}

fn drop_to_chest(slots: &mut Slots, index: usize, world: &mut dyn World) {
    let Some(item) = slots.get(index).cloned().flatten() else {
        return;
    };
    if world.to_chest(item) {
        if let Some(slot) = slots.get_mut(index) {
            *slot = None;
        }
    }
}

impl Furnace {

    pub fn burning(&self) -> bool {
        self.burn_time > 0
    }

    pub fn gauges(&self, tier: Tier) -> (i32, i32) {

        let span = if self.current_burn == 0 {
            10
        } else {
            self.current_burn
        };
        let burn = scaled(self.burn_time, 12, span);
        let extra = match tier {
            Tier::Dark => 0,
            Tier::Red => i32::from(self.cooking),
        };
        let cook = scaled(self.cook_time + extra, 24, tier.span());
        (burn, cook)
    }

    pub fn receive(
        &mut self,
        tier: Tier,
        amount: i32,
        simulate: bool,
        slots: &mut Slots,
        world: &mut dyn World,
    ) -> bool {
        if ready(tier, slots, world).is_none() {
            return false;
        }
        if !simulate {
            self.burn_time = self.burn_time.saturating_add(amount);
        }
        true
    }

    pub fn tick(
        &mut self,
        tier: Tier,
        slots: &mut Slots,
        speed: i32,
        world: &mut dyn World,
    ) -> bool {
        let before = (self.clone(), slots.to_vec());
        if self.burn_time > 0 {
            self.burn_time = (self.burn_time - speed).max(0);
        }
        if self.burn_time <= 0 && ready(tier, slots, world).is_some() {
            self.refuel(tier, slots, world);
        }
        self.cooking = self.burning() && ready(tier, slots, world).is_some();
        if self.cooking {
            self.cook(tier, slots, speed, world);
        } else {
            clear_overflow(tier, slots, world);
            self.cook_time = 0;
            self.burn_time = 0;
        }
        *self != before.0 || slots.iter().ne(before.1.iter())
    }

    fn refuel(&mut self, tier: Tier, slots: &mut Slots, world: &mut dyn World) {
        let value = slots
            .get_mut(0)
            .and_then(Option::as_mut)
            .map_or(0, |fuel| fuel_value(world, fuel, tier.klein_points(false)));
        self.burn_time = value / tier.divisor();
        self.current_burn = self.burn_time;
        let fuel_left = slots
            .first()
            .and_then(Option::as_ref)
            .is_some_and(|fuel| fuel.star().is_none());
        if self.burn_time > 0 && fuel_left {
            consume(slots, 0, world);
        }
    }

    fn cook(&mut self, tier: Tier, slots: &mut Slots, speed: i32, world: &mut dyn World) {
        self.cook_time += speed;
        match tier {
            Tier::Dark => {
                if self.cook_time >= tier.threshold() {
                    self.cook_time = 0;
                    if let Some(result) = ready(tier, slots, world) {
                        smelt(tier, slots, result, world);
                    }
                }
            }
            Tier::Red => {
                while self.cook_time >= tier.threshold() {
                    let Some(result) = ready(tier, slots, world) else {
                        break;
                    };
                    self.cook_time -= tier.threshold();
                    smelt(tier, slots, result, world);
                }
            }
        }
    }
}

fn clear_overflow(tier: Tier, slots: &mut Slots, world: &mut dyn World) {
    for index in tier.overflow() {
        let full = slots
            .get(index)
            .and_then(Option::as_ref)
            .is_some_and(|item| item.stack.count >= item.stack.max_stack_size);
        if full {
            drop_to_chest(slots, index, world);
        }
    }
}

pub fn add(tier: Tier, slots: &mut Slots, mut item: Item, world: &mut dyn World) -> Option<Item> {
    let burn = fuel_value(world, &mut item, tier.klein_points(true));
    if burn > 0 && !is_log(item.id()) {
        return insert(slots, 0..1, item);
    }
    if world.smelt(&item).is_none() {
        return Some(item);
    }
    insert(slots, 1..tier.feed().end, item)
}

pub fn extract(tier: Tier, slots: &mut Slots, from: Direction, remove: bool) -> Option<Item> {
    if tier == Tier::Dark && from == Direction::Up {
        let fuel = slots.get_mut(0)?;
        let star = fuel.as_ref()?.star().is_some();
        if star {
            return if remove { fuel.take() } else { fuel.clone() };
        }
    }
    let at = (tier.output()..tier.slots()).find(|&i| matches!(slots.get(i), Some(Some(_))))?;
    let slot = slots.get_mut(at)?;
    if remove {
        take_one(slot)
    } else {
        slot.as_ref().map(|item| item.with_count(1))
    }
}
