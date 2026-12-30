use std::collections::HashMap;

use super::charged::{self, Held, Tool};
use super::mercurial::side_index;
use ee2::emc;
use mod_api::*;
use rekkit_hooks::{Game, bridge};
use serde::{Deserialize, Serialize};

const PREFIX: &str = "equivalent_rust_2:";
const KEY: &str = "divining";

const RODS: [(&str, u8); 3] = [
    ("divining_rod", 0),
    ("divining_rod_mk2", 1),
    ("divining_rod_mk3", 2),
];

#[derive(Default, Serialize, Deserialize)]
struct Rod {
    #[serde(default)]
    mode: u8,
    #[serde(default)]
    ready_at: i64,
    #[serde(default)]
    fuel: i32,
}

pub struct Divining {
    pub tier: u8,
}

impl Tool for Divining {

    fn toggle(&self, game: &mut Game, held: &mut Held) {
        let tier = self.tier;
        let Some(mode) = edit_slot(game, held.slot, |rod| {
            if tier > 0 {
                rod.mode = next_mode(rod.mode, tier);
            }
            rod.mode
        }) else {
            return;
        };
        let line = match mode {
            0 => "Divining rod short range (3x3x3)",
            1 => "Divining rod mid range (16x3x3)",
            _ => "Divining rod long range (64x3x3)",
        };
        game.native_chat(line);
    }
}

struct Divine {
    tier: u8,
}

#[mod_api::horizon_part]
impl ItemPart for Divine {
    fn use_on(&self, host: HostSide, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else {
            return None;
        };

        if event.hand != Hand::Main {
            return None;
        }
        let Some(side) = side_index(event.face) else {
            return Some(InteractionResult::Fail);
        };
        let mut game = Game::new(host)?.with_player(event.player, Some(event.stack));
        let mut rod = rod_of(event.stack);
        if game.game_time() < rod.ready_at {
            return Some(InteractionResult::Fail);
        }
        let need = need(rod.mode);
        if rod.fuel < need {
            let _ = charged::consume_reagent(&mut game, &mut rod.fuel);
            if rod.fuel < need {
                let _ = charged::consume_reagent(&mut game, &mut rod.fuel);
            }
        }
        rod.fuel -= need;
        for line in divine(&mut game, event.pos, side, mult(rod.mode), self.tier) {
            game.native_chat(&line);
        }
        rod.ready_at = game.game_time() + i64::from(60 / (u32::from(self.tier) + 1));
        let mut next = event.stack.clone();
        save_rod(&mut next, &rod);
        let copy = game.stack(&next);
        game.set_held(&copy);
        Some(InteractionResult::Success)
    }
}

pub fn register(r: &mut dyn Registrar) {
    for (name, tier) in RODS {
        let item = r.item_key(&format!("{PREFIX}{name}"));
        r.item_part(item, Divine { tier });
    }
}

fn next_mode(mode: u8, tier: u8) -> u8 {
    let last = if tier > 1 { 2 } else { 1 };
    if mode >= last { 0 } else { mode + 1 }
}

fn need(mode: u8) -> i32 {
    match mode {
        0 => 2,
        1 => 4,
        _ => 8,
    }
}

fn mult(mode: u8) -> i32 {
    match mode {
        0 => 3,
        1 => 16,
        _ => 64,
    }
}

fn span(side: i32, low: i32, high: i32, m: i32) -> (i32, i32) {
    (
        -(if side == low { m } else { 1 }),
        if side == high { m } else { 1 },
    )
}

#[derive(Default)]
struct Ranks {
    highest: i32,
    old_highest: i32,
    second: i32,
    old_second: i32,
    third: i32,
}

impl Ranks {
    fn add(&mut self, value: i32) {
        if value > self.highest {
            self.old_highest = self.highest;
            self.highest = value;
        }
        if self.old_highest > self.second {
            self.old_second = self.second;
            self.second = self.old_highest;
        }
        if self.old_second > self.third {
            self.third = self.old_second;
        }
    }
}

fn cell_value(game: &mut Game, pos: [i32; 3]) -> i32 {
    let id = game.native_block(pos);
    let own = emc::value(&id);
    if own > 0 {
        return own;
    }
    let drops = game.block_drops(pos);
    if let Some(first) = drops.first() {
        let count: u32 = drops
            .iter()
            .filter(|drop| drop.item == first.item)
            .map(|drop| drop.count)
            .sum();
        let value =
            emc::value(&first.item).saturating_mul(i32::try_from(count).unwrap_or(i32::MAX));
        if value > 0 {
            return value;
        }
    }
    let stack = bridge::engine_stack(&rekkit_core::inventory::ItemStack::new(id, 1));
    game.smelt(&stack)
        .map_or(0, |product| emc::value(&product.item))
}

fn divine(game: &mut Game, at: [i32; 3], side: i32, mult: i32, tier: u8) -> Vec<String> {
    let (x0, x1) = span(side, 5, 4, mult);
    let (y0, y1) = span(side, 1, 0, mult);
    let (z0, z1) = span(side, 3, 2, mult);
    let mut ranks = Ranks::default();
    let mut total = 0_i32;
    let mut count = 0_i32;
    for dx in x0..=x1 {
        for dy in y0..=y1 {
            for dz in z0..=z1 {
                let value = cell_value(game, [at[0] + dx, at[1] + dy, at[2] + dz]);
                if value > 0 {
                    ranks.add(value);
                    total = total.saturating_add(value);
                    count += 1;
                }
            }
        }
    }
    let average = (f64::from(total) / f64::from(count)).floor();
    let mut lines = vec![format!("Divining suggests a value around... {average:?}")];
    if tier == 2 {
        lines.push(format!(
            " Best found: {} Second: {} Third: {}",
            ranks.highest, ranks.second, ranks.third
        ));
    } else if tier == 1 {
        lines.push(format!(" Best found: {}", ranks.highest));
    }
    lines
}

fn edit_slot<T>(game: &mut Game, slot: usize, edit: impl FnOnce(&mut Rod) -> T) -> Option<T> {
    let mut stack = game.slot(slot).and_then(|now| game.engine(&now))?;
    let mut rod = rod_of(&stack);
    let result = edit(&mut rod);
    save_rod(&mut stack, &rod);
    let copy = game.stack(&stack);
    game.set_slot(slot, Some(&copy));
    Some(result)
}

fn rod_of(stack: &ItemStack) -> Rod {
    bridge::custom_data(stack)
        .get(KEY)
        .and_then(|json| ::serde_json::from_str(json).ok())
        .unwrap_or_default()
}

fn save_rod(stack: &mut ItemStack, rod: &Rod) {
    let Ok(json) = ::serde_json::to_string(rod) else {
        return;
    };
    bridge::set_custom_data(stack, &HashMap::from([(KEY.to_string(), json)]), None);
}
