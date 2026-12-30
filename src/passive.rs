pub const FOOD_BELOW: i32 = 19;
pub const FOOD_MAX: i32 = 20;
pub const HEALTH_MAX: f32 = 20.0;

pub const FUEL_PER_HEAL: i32 = 4;

pub const RADIUS: f64 = 10.0;

const EVERY: i64 = 10;

pub fn due(game_time: i64) -> bool {
    game_time.rem_euclid(EVERY) == 0
}

pub fn feeds(food: i32) -> bool {
    food < FOOD_BELOW
}

pub fn heals(health: f32) -> bool {
    health < HEALTH_MAX
}

pub fn fed(food: i32, saturation: f32) -> (i32, f32) {
    let level = (food + 1).min(FOOD_MAX);
    let cap = f32::from(u8::try_from(level).unwrap_or(0));
    (level, (saturation + 2.0).min(cap))
}

pub fn healed(health: f32, by: f32) -> f32 {
    (health + by).min(HEALTH_MAX)
}

pub fn points_to_next(level: i32) -> i32 {
    if level >= 30 {
        112 + (level - 30) * 9
    } else if level >= 15 {
        37 + (level - 15) * 5
    } else {
        7 + level * 2
    }
}

pub fn total_at(level: i32) -> i32 {
    (0..level).map(points_to_next).fold(0, i32::saturating_add)
}

pub fn split(total: i32) -> (i32, i32) {
    let mut level = 0;
    let mut left = total.max(0);
    while left >= points_to_next(level) {
        left -= points_to_next(level);
        level += 1;
    }
    (level, left)
}

pub fn give_level(stored: i32, total: i32) -> (i32, i32) {
    let (level, _) = split(total);
    let need = total_at(level + 1) - total;
    let moved = need.min(stored).max(0);
    (stored - moved, total + moved)
}

pub fn take_point(stored: i32, total: i32) -> Option<(i32, i32)> {
    (total > 0).then(|| (stored.saturating_add(1), total - 1))
}

pub fn mend(damage: u32, value: i32) -> Option<u32> {
    let value = u32::try_from(value).ok()?;
    (damage >= value).then(|| damage - value)
}

pub fn watch_factor(charge: u8) -> f64 {
    let i = u32::from(charge) + 1;
    let divisor = if i < 4 { i * (i + 1) } else { i.pow(4) + 1 };
    f64::from(divisor)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dust {
    Low,
    Medium,
    High,
}

impl Dust {
    pub fn id(self) -> &'static str {
        match self {
            Dust::Low => "equivalent_rust_2:low_covalence_dust",
            Dust::Medium => "equivalent_rust_2:medium_covalence_dust",
            Dust::High => "equivalent_rust_2:high_covalence_dust",
        }
    }
}

const REPAIR: [(&str, i32, Dust); 49] = [
    ("minecraft:wooden_pickaxe", 20, Dust::Low),
    ("minecraft:wooden_shovel", 50, Dust::Low),
    ("minecraft:wooden_sword", 30, Dust::Low),
    ("minecraft:wooden_axe", 20, Dust::Low),
    ("minecraft:wooden_hoe", 30, Dust::Low),
    ("minecraft:stone_pickaxe", 44, Dust::Low),
    ("minecraft:stone_sword", 120, Dust::Low),
    ("minecraft:stone_shovel", 65, Dust::Low),
    ("minecraft:stone_axe", 44, Dust::Low),
    ("minecraft:stone_hoe", 65, Dust::Low),
    ("minecraft:iron_pickaxe", 85, Dust::Medium),
    ("minecraft:iron_shovel", 250, Dust::Medium),
    ("minecraft:iron_sword", 125, Dust::Medium),
    ("minecraft:iron_axe", 85, Dust::Medium),
    ("minecraft:iron_hoe", 125, Dust::Medium),
    ("minecraft:golden_pickaxe", 10, Dust::Medium),
    ("minecraft:golden_shovel", 25, Dust::Medium),
    ("minecraft:golden_sword", 15, Dust::Medium),
    ("minecraft:golden_axe", 10, Dust::Medium),
    ("minecraft:golden_hoe", 15, Dust::Medium),
    ("minecraft:diamond_pickaxe", 520, Dust::High),
    ("minecraft:diamond_shovel", 1550, Dust::High),
    ("minecraft:diamond_sword", 785, Dust::High),
    ("minecraft:diamond_axe", 520, Dust::High),
    ("minecraft:diamond_hoe", 785, Dust::High),
    ("minecraft:leather_helmet", 8, Dust::Low),
    ("minecraft:leather_chestplate", 6, Dust::Low),
    ("minecraft:leather_leggings", 7, Dust::Low),
    ("minecraft:leather_boots", 7, Dust::Low),
    ("minecraft:iron_helmet", 31, Dust::Medium),
    ("minecraft:iron_chestplate", 24, Dust::Medium),
    ("minecraft:iron_leggings", 26, Dust::Medium),
    ("minecraft:iron_boots", 33, Dust::Medium),
    ("minecraft:chainmail_helmet", 16, Dust::Medium),
    ("minecraft:chainmail_chestplate", 12, Dust::Medium),
    ("minecraft:chainmail_leggings", 13, Dust::Medium),
    ("minecraft:chainmail_boots", 16, Dust::Medium),
    ("minecraft:golden_helmet", 16, Dust::Medium),
    ("minecraft:golden_chestplate", 12, Dust::Medium),
    ("minecraft:golden_leggings", 13, Dust::Medium),
    ("minecraft:golden_boots", 16, Dust::Medium),
    ("minecraft:diamond_helmet", 78, Dust::High),
    ("minecraft:diamond_chestplate", 46, Dust::High),
    ("minecraft:diamond_leggings", 52, Dust::High),
    ("minecraft:diamond_boots", 64, Dust::High),
    ("minecraft:flint_and_steel", 60, Dust::Medium),
    ("minecraft:fishing_rod", 60, Dust::Low),
    ("minecraft:shears", 235, Dust::Medium),
    ("minecraft:bow", 128, Dust::Low),
];

pub fn repair_of(id: &str) -> Option<(i32, Dust)> {
    REPAIR
        .iter()
        .find(|(item, _, _)| *item == id)
        .map(|&(_, value, dust)| (value, dust))
}
