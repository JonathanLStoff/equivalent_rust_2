use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, RwLock};

type Table = HashMap<&'static str, i32>;

static BASE: LazyLock<Table> = LazyLock::new(|| {
    let read: HashMap<String, i32> =
        serde_json::from_str(include_str!("emc.json")).expect("src/emc.json holds item values");
    read.into_iter()
        .map(|(id, value)| (intern(&id), value))
        .collect()
});

static TABLE: LazyLock<RwLock<Table>> = LazyLock::new(|| RwLock::new(BASE.clone()));

const ROUNDS: usize = 64;

pub struct Made {
    pub from: Vec<Vec<(String, i32)>>,
    pub gives: String,
    pub count: u32,
}

fn intern(id: &str) -> &'static str {
    static SEEN: LazyLock<RwLock<HashSet<&'static str>>> = LazyLock::new(RwLock::default);
    let mut seen = SEEN.write().unwrap_or_else(|e| e.into_inner());
    if let Some(known) = seen.get(id) {
        return known;
    }
    let kept: &'static str = Box::leak(id.to_owned().into_boxed_str());
    seen.insert(kept);
    kept
}

pub fn seeds() -> Vec<(String, i32)> {
    let seeds: HashMap<String, i32> =
        serde_json::from_str(include_str!("seeds.json")).expect("src/seeds.json holds item values");
    let mut seeds: Vec<_> = seeds.into_iter().collect();
    seeds.sort_by_key(|(id, _)| (id.starts_with('#'), id.clone()));
    seeds
}

pub fn learn(seeds: &[(String, i32)], recipes: &[Made]) {
    let mut table = BASE.clone();
    for (id, value) in seeds {
        table.entry(intern(id)).or_insert(*value);
    }
    let fixed: HashSet<&'static str> = table.keys().copied().collect();
    for _ in 0..ROUNDS {
        let mut changed = false;
        for recipe in recipes {
            if fixed.contains(recipe.gives.as_str()) {
                continue;
            }
            let Some(each) = cost(&table, recipe) else {
                continue;
            };
            if table
                .get(recipe.gives.as_str())
                .is_none_or(|now| each < *now)
            {
                table.insert(intern(&recipe.gives), each);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    *TABLE.write().unwrap_or_else(|e| e.into_inner()) = table;
}

fn cost(table: &Table, recipe: &Made) -> Option<i32> {
    let mut total = 0i64;
    for choices in &recipe.from {
        total += choices
            .iter()
            .filter_map(|(id, back)| {
                let worth = i64::from(*table.get(id.as_str())?);
                Some((worth - i64::from(*back)).max(0))
            })
            .min()?;
    }
    let each = total / i64::from(recipe.count.max(1));
    i32::try_from(each).ok().filter(|each| *each > 0)
}

const FUEL_CHAIN: [&str; 10] = [
    "minecraft:charcoal",
    "minecraft:redstone",
    "minecraft:coal",
    "minecraft:gunpowder",
    "minecraft:glowstone_dust",
    "equivalent_rust_2:alchemical_coal",
    "minecraft:blaze_powder",
    "minecraft:glowstone",
    "equivalent_rust_2:mobius_fuel",
    "equivalent_rust_2:aeternalis_fuel",
];

pub fn value(id: &str) -> i32 {
    let table = TABLE.read().unwrap_or_else(|e| e.into_inner());
    table.get(id).copied().unwrap_or(0)
}

pub fn ids() -> impl Iterator<Item = &'static str> {
    let table = TABLE.read().unwrap_or_else(|e| e.into_inner());
    let mut ids: Vec<&'static str> = table.keys().copied().collect();
    ids.sort_unstable();
    ids.into_iter()
}

pub fn of(id: &str, damage: u32, max_damage: u32) -> i32 {
    let base = value(id);
    if max_damage == 0 {
        return base;
    }
    let left = i64::from(max_damage.saturating_sub(damage));
    i32::try_from(i64::from(base) * left / i64::from(max_damage)).unwrap_or(0)
}

pub fn is_fuel(id: &str) -> bool {
    FUEL_CHAIN.contains(&id)
}

pub fn next_fuel(id: &str) -> Option<&'static str> {
    let at = FUEL_CHAIN.iter().position(|fuel| *fuel == id)?;
    FUEL_CHAIN.get(at + 1).copied()
}
