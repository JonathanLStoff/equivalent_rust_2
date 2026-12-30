use std::ops::RangeInclusive;

use rekkit_core::side::Direction;
use serde::{Deserialize, Serialize};

use crate::item::{take_one, Item, Slots};
use crate::klein::Star;
use crate::pace::{
    klein_bar, klein_points, reciprocal, set_slot, sides_where, slot, slot_mut, take_copy,
    take_slot, World, ENERGY_SIDES,
};

const UNIT: i32 = 80;

const BURN_TICKS: i32 = 20;
const DRAIN_BAR: i32 = 30;
const ENERGY_BAR: i32 = 102;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    Mk1,
    Mk2,
    Mk3,
}

impl Tier {
    pub fn from_name(name: &str) -> Option<Tier> {
        Some(match name {
            "antimatter_relay_mk1" => Tier::Mk1,
            "antimatter_relay_mk2" => Tier::Mk2,
            "antimatter_relay_mk3" => Tier::Mk3,
            _ => return None,
        })
    }

    pub fn output(self) -> f32 {
        match self {
            Tier::Mk1 => 64.0,
            Tier::Mk2 => 192.0,
            Tier::Mk3 => 640.0,
        }
    }

    pub fn maximum(self) -> i32 {
        match self {
            Tier::Mk1 => 100_000,
            Tier::Mk2 => 1_000_000,
            Tier::Mk3 => 10_000_000,
        }
    }

    pub fn scaled_maximum(self) -> i32 {
        self.maximum() * UNIT
    }

    pub fn relay_bonus(self) -> i32 {
        match self {
            Tier::Mk1 => 4,
            Tier::Mk2 => 12,
            Tier::Mk3 => 40,
        }
    }

    pub fn slots(self) -> usize {
        match self {
            Tier::Mk1 => 8,
            Tier::Mk2 => 14,
            Tier::Mk3 => 22,
        }
    }

    pub fn charge(self) -> usize {
        self.slots() - 1
    }

    fn last_input(self) -> usize {
        self.slots() - 2
    }

    fn inputs(self) -> RangeInclusive<usize> {
        1..=self.last_input()
    }
}

#[derive(Serialize, Deserialize, Default, Debug, Clone, PartialEq)]
pub struct Relay {
    #[serde(default)]
    pub scaled_energy: i32,
    #[serde(default)]
    pub array_counter: i32,
    #[serde(default)]
    pub time_factor: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gauges {

    pub energy: i32,

    pub drain: i32,

    pub charge: i32,

    pub energy_points: i32,

    pub drain_points: i32,

    pub charge_points: i32,
}

impl Relay {

    fn latent(&self) -> i32 {
        self.scaled_energy / UNIT
    }

    pub fn tick(
        &mut self,
        tier: Tier,
        slots: &mut Slots,
        factor: f32,
        world: &mut dyn World,
    ) -> bool {
        if slots.len() < tier.slots() {
            return false;
        }
        self.time_factor = factor;
        let productivity = (tier.output() * reciprocal(factor)) as i32;
        let mut changed = false;
        if let Some(level) = slot(slots, 0).and_then(Item::star).map(Star::level) {
            let mut cycles = productivity * i32::from(level);
            while cycles > 0
                && self.latent() < tier.maximum()
                && slot_mut(slots, 0).is_some_and(|star| star.drain(1))
            {
                self.scaled_energy += UNIT;
                cycles -= 1;
                changed = true;
            }
        }
        if self.array_counter <= 0 && self.can_destroy(tier, slots) {
            self.array_counter = BURN_TICKS;
            self.destroy(slots);
            changed = true;
        }
        if self.scaled_energy >= productivity {
            changed |= self.send_all(productivity, world);
            if self.scaled_energy > UNIT {
                if let Some(level) = slot(slots, tier.charge())
                    .and_then(Item::star)
                    .map(Star::level)
                {
                    let mut cycles = productivity * i32::from(level);
                    while cycles > 0
                        && self.scaled_energy >= UNIT
                        && slot_mut(slots, tier.charge()).is_some_and(|star| star.charge(1))
                    {
                        self.scaled_energy -= UNIT;
                        cycles -= 1;
                        changed = true;
                    }
                }
            }
        }
        if self.array_counter > 0 {
            self.array_counter -= 1;
        }
        changed
    }

    fn can_destroy(&self, tier: Tier, slots: &mut Slots) -> bool {
        if slot(slots, 0).is_none() {
            let found = tier
                .inputs()
                .rev()
                .find(|&i| slot(slots, i).is_some_and(|held| held.emc() > 0));
            if let Some(i) = found {
                let moved = take_slot(slots, i);
                set_slot(slots, 0, moved);
            }
            if slot(slots, 0).is_none() {
                return false;
            }
        }
        let Some(held) = slot(slots, 0) else {
            return false;
        };
        if held.star().is_some() {
            return true;
        }
        held.emc() > 0 && self.latent().saturating_add(held.emc()) <= tier.maximum()
    }

    fn destroy(&mut self, slots: &mut Slots) {
        let emc = match slot(slots, 0) {
            Some(held) if held.star().is_none() => held.emc(),
            _ => return,
        };
        slots.get_mut(0).and_then(take_one);
        self.scaled_energy = self.scaled_energy.saturating_add(emc.saturating_mul(UNIT));
    }

    fn send_all(&mut self, amount: i32, world: &mut dyn World) -> bool {
        let split = sides_where(|side| may_send(world, side, amount));
        if split == 0 || amount / split < 1 {
            return false;
        }
        let drain = amount / split;
        let mut changed = false;
        for side in ENERGY_SIDES {
            if self.scaled_energy - drain <= 0 {
                break;
            }
            if !world.is_relay(side) && world.send(side, drain) {
                self.scaled_energy -= drain;
                changed = true;
            }
        }
        changed
    }

    pub fn receive(
        &mut self,
        tier: Tier,
        amount: i32,
        simulate: bool,
        world: &mut dyn World,
    ) -> bool {
        if pass_all(amount, simulate, world) {
            return true;
        }
        if self.scaled_energy <= tier.scaled_maximum().saturating_sub(amount) {
            if !simulate {
                self.scaled_energy = self.scaled_energy.saturating_add(amount);
            }
            return true;
        }
        false
    }

    pub fn gauges(&self, tier: Tier, slots: &Slots) -> Gauges {
        let drain = slot(slots, 0);
        let charge = slot(slots, tier.charge());
        Gauges {
            energy: self.latent().saturating_mul(ENERGY_BAR) / tier.maximum(),
            drain: klein_bar(drain, DRAIN_BAR),
            charge: klein_bar(charge, DRAIN_BAR),
            energy_points: self.latent(),
            drain_points: klein_points(drain),
            charge_points: klein_points(charge),
        }
    }
}

fn may_send(world: &mut dyn World, side: Direction, amount: i32) -> bool {
    !world.is_relay(side) && world.accepts(side, amount)
}

fn pass_all(amount: i32, simulate: bool, world: &mut dyn World) -> bool {
    let split = sides_where(|side| may_send(world, side, amount));
    if split == 0 {
        return false;
    }
    if simulate {
        return true;
    }
    let drain = amount / split;
    if drain < 1 {
        return false;
    }
    for side in ENERGY_SIDES {
        if !world.is_relay(side) {
            world.send(side, drain);
        }
    }
    true
}

pub fn insert_from(
    tier: Tier,
    slots: &mut Slots,
    side: Direction,
    item: Item,
    simulate: bool,
) -> Option<Item> {
    let from_top = side == Direction::Up;
    if simulate {
        let mut scratch = slots.to_vec();
        return place(tier, &mut scratch, from_top, item);
    }
    place(tier, slots, from_top, item)
}

fn place(tier: Tier, slots: &mut Slots, from_top: bool, mut rest: Item) -> Option<Item> {
    for i in 0..slots.len() {
        if let Some(there) = slot_mut(slots, i) {
            if there.same(&rest) {
                let moved = there.room().min(rest.stack.count);
                there.stack.count += moved;
                rest.stack.count -= moved;
                if rest.stack.count == 0 {
                    return None;
                }
            }
        } else if fits_empty(tier, from_top, i, &rest) {
            set_slot(slots, i, Some(rest));
            return None;
        }
    }
    Some(rest)
}

fn fits_empty(tier: Tier, from_top: bool, i: usize, rest: &Item) -> bool {
    match rest.star() {
        None => true,
        Some(star) if from_top => i == tier.charge() && rest.points != star.capacity(),
        Some(_) => i == 0 && rest.points == 0,
    }
}

pub fn extract_from(
    tier: Tier,
    slots: &mut Slots,
    side: Direction,
    simulate: bool,
) -> Option<Item> {
    if side == Direction::Up {
        let charge = slot(slots, tier.charge())?;
        if charge.star().is_some() {
            return take_copy(slots, tier.charge(), simulate);
        }
    }
    if slot(slots, 0).is_some_and(|held| held.star().is_some()) {
        return take_copy(slots, 0, simulate);
    }
    None
}
