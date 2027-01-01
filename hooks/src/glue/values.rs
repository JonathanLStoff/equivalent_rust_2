use std::collections::HashMap;

use ee2::emc::{self, Made};
use mod_api::*;
use rekkit_hooks::game::seen;

use super::power;

const KEEPS: &str = include_str!("../../../src/crafting_keeps.json");
const YELLOW: u32 = 0xFF55_FFFF;

pub fn learn(host: &dyn Host) {
    let mut seeds = Vec::new();
    for (id, value) in emc::seeds() {
        if !id.starts_with('#') {
            seeds.push((id, value));
            continue;
        }
        if let Ok(Some(tagged)) = host.recipe_ingredient(&format!("\"{id}\"")) {
            seeds.extend(tagged.items.into_iter().map(|item| (item, value)));
        }
    }
    let kept = kept();
    let mut recipes = Vec::new();
    for kind in host.recipe_types().iter() {
        for recipe in host.recipes_of_type(kind).iter() {
            recipes.extend(made(host, recipe, &kept));
        }
    }
    emc::learn(&seeds, &recipes);
    power::learn(host);
    let all = host.item_ids();
    let missing: Vec<String> = all
        .iter()
        .map(ToString::to_string)
        .filter(|id| emc::value(id) == 0)
        .collect();
    log::info!(
        "equivalent_rust_2: {} of {} items have an EMC value",
        all.len() - missing.len(),
        all.len()
    );
    log::debug!("equivalent_rust_2: no EMC value: {}", missing.join(" "));
}

fn kept() -> HashMap<String, String> {
    let read: Vec<HashMap<String, String>> = serde_json::from_str(KEEPS).unwrap_or_default();
    read.into_iter()
        .filter_map(|mut entry| Some((entry.remove("recipe")?, entry.remove("why")?)))
        .filter(|(_, why)| why.starts_with("keeps: "))
        .collect()
}

fn made(host: &dyn Host, recipe: &Recipe, kept: &HashMap<String, String>) -> Option<Made> {
    let result = recipe.results.first()?;
    let stays = kept.get(&recipe.id).map_or("", String::as_str);
    let from = recipe
        .ingredients
        .iter()
        .map(|one| {
            one.order
                .iter()
                .map(|id| (id.clone(), given_back(host, id, stays)))
                .collect()
        })
        .collect::<Vec<Vec<(String, i32)>>>();
    (!from.is_empty()).then(|| Made {
        from,
        gives: result.item().id(host),
        count: result.count(),
    })
}

fn given_back(host: &dyn Host, id: &str, stays: &str) -> i32 {
    let path = id.rsplit(':').next().unwrap_or(id);
    if stays.split([' ', ',']).any(|word| word == path) {
        return i32::MAX;
    }
    let left = item_key(host, id)
        .and_then(|key| ItemStack::new(key, 1))
        .and_then(|stack| host.item_crafting_remainder(&stack));
    left.map_or(0, |left| emc::value(&left.item().id(host)))
}

pub fn item_key(host: &dyn Host, id: &str) -> Option<ItemKey> {
    host.item_key(&Identifier::parse(id).ok()?)
}

pub fn tooltip(host: &dyn ClientHost, event: &mut ItemTooltipEvent<'_>) {
    let stack = seen(host, event.stack);
    let most = host.max_damage(event.stack.item()).unwrap_or(0);
    let each = emc::of(&stack.item, stack.damage, most);
    if each <= 0 {
        return;
    }
    let mut line = |text: String| event.lines.push((Text::literal(text), YELLOW));
    line(format!("EMC: {}", thousands(i64::from(each))));
    if stack.count > 1 {
        let all = i64::from(each) * i64::from(stack.count);
        line(format!("Stack EMC: {}", thousands(all)));
    }
}

fn thousands(value: i64) -> String {
    let digits = value.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    out
}
