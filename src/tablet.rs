use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::emc;
use crate::item::{self, Item};
use crate::klein::Star;

const TOME: &str = "equivalent_rust_2:alchemical_tome";

pub const TARGET: usize = 8;
const INPUT_SLOTS: usize = 8;

pub const FIRST_RESULT: usize = 10;
pub const RESULT_COUNT: usize = 16;

const LEARN_TICKS: u8 = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotClass {
    Input,
    Target,
    Consume,
    Result,
}

pub const SLOTS: [(usize, i32, i32, SlotClass); 26] = [
    (0, 43, 29, SlotClass::Input),
    (1, 34, 47, SlotClass::Input),
    (2, 52, 47, SlotClass::Input),
    (3, 16, 56, SlotClass::Input),
    (4, 70, 56, SlotClass::Input),
    (5, 34, 65, SlotClass::Input),
    (6, 52, 65, SlotClass::Input),
    (7, 43, 83, SlotClass::Input),
    (8, 158, 56, SlotClass::Target),
    (9, 107, 103, SlotClass::Consume),
    (10, 158, 15, SlotClass::Result),
    (11, 140, 19, SlotClass::Result),
    (12, 176, 19, SlotClass::Result),
    (13, 123, 36, SlotClass::Result),
    (14, 158, 37, SlotClass::Result),
    (15, 193, 36, SlotClass::Result),
    (16, 116, 56, SlotClass::Result),
    (17, 139, 56, SlotClass::Result),
    (18, 177, 56, SlotClass::Result),
    (19, 199, 56, SlotClass::Result),
    (20, 123, 76, SlotClass::Result),
    (21, 158, 75, SlotClass::Result),
    (22, 193, 76, SlotClass::Result),
    (23, 140, 93, SlotClass::Result),
    (24, 176, 93, SlotClass::Result),
    (25, 158, 97, SlotClass::Result),
];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Tablet {
    #[serde(default)]
    pub latent: i64,
    #[serde(default)]
    pub current: i64,

    #[serde(default)]
    pub learned: u8,
    #[serde(default)]
    pub fuel_locked: bool,
    #[serde(default)]
    pub matter_locked: bool,
    #[serde(default)]
    pub read_tome: bool,
    #[serde(default)]
    pub known: BTreeSet<String>,

    #[serde(default, with = "saved_items")]
    pub items: Vec<Option<Item>>,

    #[serde(default, with = "saved_items")]
    pub shown: Vec<Option<Item>>,
}

impl Tablet {
    pub fn new() -> Self {
        Self {
            items: vec![None; TARGET + 1],
            shown: vec![None; RESULT_COUNT],
            ..Self::default()
        }
    }

    pub fn display_energy(&self) -> i64 {
        self.latent + self.current
    }

    pub fn lock_label(&self) -> &'static str {
        match (self.fuel_locked, self.matter_locked) {
            (true, true) => "Full Lock",
            (true, false) => "Fuel",
            (false, true) => "Matter",
            (false, false) => "No Lock",
        }
    }

    pub fn learned_banner(&self) -> bool {
        self.learned > 0
    }

    pub fn tick_learned(&mut self) {
        self.learned = self.learned.saturating_sub(1);
    }

    pub fn fuel_lock(&mut self) {
        self.fuel_locked = true;
    }

    pub fn matter_lock(&mut self) {
        self.matter_locked = true;
    }

    pub fn unlock(&mut self) {
        self.fuel_locked = false;
        self.matter_locked = false;
    }

    pub fn matches_lock(&self, id: &str) -> bool {
        if self.fuel_locked {
            emc::is_fuel(id)
        } else if self.matter_locked {
            !emc::is_fuel(id)
        } else {
            true
        }
    }

    pub fn knows(&self, id: &str) -> bool {
        self.read_tome || self.known.contains(id)
    }

    pub fn learn(&mut self, id: &str) -> bool {
        if (Star::from_id(id).is_none() && emc::value(id) <= 0) || self.knows(id) {
            return false;
        }
        self.known.insert(id.to_string());
        self.learned = LEARN_TICKS;
        true
    }

    pub fn slot_accepts_input(&self, id: &str) -> bool {
        if Star::from_id(id).is_some() {
            return true;
        }
        if emc::value(id) == 0 && id != TOME {
            return false;
        }
        self.matches_lock(id) || id == TOME
    }

    pub fn slot_accepts_consume(&self, id: &str) -> bool {
        if Star::from_id(id).is_some() {
            return false;
        }
        if emc::value(id) == 0 && id != TOME {
            return false;
        }
        self.matches_lock(id) || id == TOME
    }

    pub fn feed(&mut self, item: &Item) -> u32 {
        let id = item.id();
        if !self.slot_accepts_consume(id) || !self.matches_lock(id) {
            return 0;
        }
        if !self.fuel_locked && !self.matter_locked {
            if emc::is_fuel(id) {
                self.fuel_lock();
            } else {
                self.matter_lock();
            }
        }
        if !self.knows(id) {
            if id == TOME {
                self.read_tome = true;
            }
            self.known.insert(id.to_string());
            self.learned = LEARN_TICKS;
        }
        let count = item.stack.count;
        self.latent += i64::from(item.emc()) * i64::from(count);
        count
    }

    fn top_up(&mut self, item: &mut Item) {
        let Some(star) = item.star() else { return };
        let room = i64::from(star.capacity()) - i64::from(item.points);
        let moved = room.min(self.latent).max(0);
        item.points += i32::try_from(moved).unwrap_or(0);
        self.latent -= moved;
    }

    pub fn calculate(&mut self) -> Vec<Item> {
        let mut grid = std::mem::take(&mut self.items);
        grid.resize(TARGET + 1, None);
        let mut dropped = Vec::new();
        let mut emc_sum = 0i64;
        for slot in grid.iter_mut().take(INPUT_SLOTS) {
            let Some((id, klein, unit)) = slot
                .as_ref()
                .map(|item| (item.id().to_string(), item.star().is_some(), item.emc()))
            else {
                continue;
            };
            if klein {
                if let Some(item) = slot.as_mut() {
                    self.learn(&id);
                    self.top_up(item);
                    emc_sum += i64::from(item.points);
                }
                continue;
            }
            if unit == 0 {
                dropped.extend(slot.take());
                continue;
            }
            self.learn(&id);
            if !self.fuel_locked && !self.matter_locked {
                if emc::is_fuel(&id) {
                    self.fuel_lock();
                } else {
                    self.matter_lock();
                }
            }
            if !self.matches_lock(&id) {
                dropped.extend(slot.take());
                continue;
            }
            emc_sum += i64::from(unit);
        }
        self.current = emc_sum;
        self.items = grid;
        dropped
    }

    pub fn take_result(&mut self, slot: usize) -> Option<(Item, Vec<Item>)> {
        let index = slot.checked_sub(FIRST_RESULT)?;
        let cost = i64::from(self.shown.get(index)?.as_ref()?.emc());

        let (stars, rest): (Vec<&Item>, Vec<&Item>) = self
            .items
            .iter()
            .take(INPUT_SLOTS)
            .flatten()
            .partition(|item| item.star().is_some());
        let klein: i64 = stars.iter().map(|item| i64::from(item.points)).sum();
        let consumed: i64 = rest.iter().map(|item| i64::from(item.emc())).sum();
        if self.latent + consumed + klein < cost {
            return None;
        }
        self.latent += consumed - cost;
        for slot in self.items.iter_mut().take(INPUT_SLOTS) {
            match slot.as_mut() {
                Some(item) if item.star().is_some() => {
                    let drain = i64::from(item.points).min(-self.latent).max(0);
                    item.points -= i32::try_from(drain).unwrap_or(0);
                    self.latent += drain;
                }
                Some(_) => {
                    item::take_one(slot);
                }
                None => {}
            }
        }
        let result = self.shown.get_mut(index)?.take()?;
        let dropped = self.calculate();
        Some((result, dropped))
    }

    pub fn shown(&self) -> &[Option<Item>] {
        &self.shown
    }

    pub fn close(&mut self) -> Vec<Item> {
        let out = self.items.iter_mut().filter_map(Option::take).collect();
        self.shown = vec![None; RESULT_COUNT];
        self.current = 0;
        out
    }

    pub fn tick(&mut self) -> Vec<Item> {
        if self.display_energy() == 0 {
            self.unlock();
        }
        let dropped = self.calculate();
        self.display();
        dropped
    }

    fn others(&self, index: usize) -> Vec<String> {
        let player = self
            .items
            .iter()
            .flatten()
            .map(|item| item.id().to_string());
        let shown = self
            .shown
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != index)
            .filter_map(|(_, item)| item.as_ref())
            .map(|item| item.id().to_string());
        player.chain(shown).collect()
    }

    fn display(&mut self) {
        self.shown.resize(RESULT_COUNT, None);
        let energy = self.display_energy();
        let target = self
            .items
            .get(TARGET)
            .and_then(Option::as_ref)
            .map(|item| (item.id().to_string(), i64::from(item.emc())));
        let limit = target.as_ref().map(|(_, value)| *value);
        let candidates: Vec<(i64, &'static str)> = emc::ids()
            .filter(|id| self.knows(id))
            .map(|id| (i64::from(emc::value(id)), id))
            .filter(|&(value, id)| {
                value != 0 && limit.is_none_or(|top| value <= top) && self.matches_lock(id)
            })
            .collect();
        for index in 0..RESULT_COUNT {
            let others = self.others(index);
            let taken = |id: &str| others.iter().any(|other| other.as_str() == id);
            let existing = self.shown[index]
                .as_ref()
                .map(|item| (i64::from(item.emc()), item.id().to_string()));
            let mut best = 0i64;
            match existing {
                Some((value, id))
                    if energy >= value
                        && self.matches_lock(&id)
                        && !taken(&id)
                        && limit.is_none_or(|top| value <= top) =>
                {
                    best = value;
                }
                _ => self.shown[index] = None,
            }
            if index == 0 {
                if let Some((id, value)) = target.as_ref() {
                    if *value > 0 && energy >= *value && self.matches_lock(id) {
                        self.shown[0] = Some(Item::new(id, 1));
                        best = *value;
                    }
                }
            }
            for &(value, id) in &candidates {
                if value <= best || energy < value || taken(id) {
                    continue;
                }
                best = value;
                self.shown[index] = Some(Item::new(id, 1));
            }
        }
    }
}

mod saved_items {
    use rekkit_core::inventory::ItemStack;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use crate::item::Item;

    #[derive(Serialize, Deserialize)]
    struct Saved {
        stack: ItemStack,
        #[serde(default)]
        points: i32,
    }

    pub fn serialize<S: Serializer>(
        items: &[Option<Item>],
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        items
            .iter()
            .map(|slot| {
                slot.as_ref().map(|item| Saved {
                    stack: item.stack.clone(),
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
                    max_damage: 0,
                    points: saved.points,
                })
            })
            .collect())
    }
}
