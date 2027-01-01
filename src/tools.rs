#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Matter {
    Dark,
    Red,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    Pickaxe,
    Shovel,
    Axe,
    Hoe,
    Shears,
    Hammer,
    Sword,
    Katar,
    Mace,
}

pub fn of(name: &str) -> Option<(Matter, Job)> {
    match name {
        "red_katar" => return Some((Matter::Red, Job::Katar)),
        "red_morning_star" => return Some((Matter::Red, Job::Mace)),
        _ => {}
    }
    let (matter, job) = name.split_once("_matter_")?;
    let matter = match matter {
        "dark" => Matter::Dark,
        "red" => Matter::Red,
        _ => return None,
    };
    let job = match job {
        "pickaxe" => Job::Pickaxe,
        "shovel" => Job::Shovel,
        "axe" => Job::Axe,
        "hoe" => Job::Hoe,
        "shears" => Job::Shears,
        "hammer" => Job::Hammer,
        "sword" => Job::Sword,
        _ => return None,
    };
    Some((matter, job))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Down,
    Up,
    South,
    West,
    North,
    East,
}

impl Side {

    pub fn from_index(index: u8) -> Option<Side> {
        Some(match index {
            0 => Side::Down,
            1 => Side::Up,
            2 => Side::South,
            3 => Side::West,
            4 => Side::North,
            5 => Side::East,
            _ => return None,
        })
    }

    pub fn step(self) -> [i32; 3] {
        match self {
            Side::Down => [0, -1, 0],
            Side::Up => [0, 1, 0],
            Side::South => [0, 0, 1],
            Side::West => [-1, 0, 0],
            Side::North => [0, 0, -1],
            Side::East => [1, 0, 0],
        }
    }

    pub fn of_look(yaw: f32, pitch: f32) -> Side {
        if pitch > 45.0 {
            return Side::Down;
        }
        if pitch < -45.0 {
            return Side::Up;
        }
        let yaw = f64::from(yaw).to_radians();
        let (dx, dz) = (-yaw.sin(), yaw.cos());
        match (dz.abs() >= dx.abs(), dz >= 0.0, dx >= 0.0) {
            (true, true, _) => Side::South,
            (true, false, _) => Side::North,
            (false, _, true) => Side::East,
            (false, _, false) => Side::West,
        }
    }
}

pub fn next_tool_mode(mode: u8) -> u8 {
    (mode + 1) % 4
}

pub fn tool_mode_line(mode: u8) -> &'static str {
    match mode {
        1 => "Breaks three blocks, one above another",
        2 => "Breaks three blocks side by side",
        3 => "Breaks three blocks, straight ahead",
        _ => "Breaks one block",
    }
}

pub fn hammer_mode_line(on: bool) -> &'static str {
    if on {
        "Hammer: wide smash on"
    } else {
        "Hammer: wide smash off"
    }
}

pub fn sword_mode_line(all: bool) -> &'static str {
    if all {
        "Sweep hits every creature nearby"
    } else {
        "Sweep hits hostile creatures only"
    }
}

pub fn mode_neighbours(mode: u8, look: Side, heading: Side) -> [[i32; 3]; 2] {
    let along = |axis: [i32; 3]| [axis, axis.map(|v| -v)];
    let [dx, dy, dz] = look.step();
    let faces_z = matches!(heading, Side::South | Side::North);
    match mode {
        1 if matches!(look, Side::Down | Side::Up) => {
            along(if faces_z { [0, 0, 1] } else { [1, 0, 0] })
        }
        1 => along([0, 1, 0]),
        2 if faces_z => along([1, 0, 0]),
        2 => along([0, 0, 1]),
        3 => [[dx, dy, dz], [2 * dx, 2 * dy, 2 * dz]],
        _ => [[0; 3]; 2],
    }
}

pub fn spade_square(charge: i32, face: u8) -> Vec<[i32; 3]> {
    let shift = match face {
        2 => [0, 0, charge],
        3 => [0, 0, -charge],
        4 => [charge, 0, 0],
        5 => [-charge, 0, 0],
        _ => [0; 3],
    };
    let mut out = Vec::new();
    for dx in -charge..=charge {
        for dz in -charge..=charge {
            out.push([dx + shift[0], 0, dz + shift[2]]);
        }
    }
    out
}

pub fn hammer_box(charge: i32, face: u8) -> Vec<[i32; 3]> {

    let axis = |minus: u8, plus: u8| -> (i32, i32) {
        if face == plus {
            (-2 * charge, 0)
        } else if face == minus {
            (0, 2 * charge)
        } else {
            (-charge, charge)
        }
    };
    let (x0, x1) = axis(4, 5);
    let (y0, y1) = axis(0, 1);
    let (z0, z1) = axis(2, 3);
    let mut out = Vec::new();
    for x in x0..=x1 {
        for y in y0..=y1 {
            for z in z0..=z1 {
                out.push([x, y, z]);
            }
        }
    }
    out
}

pub fn tree_box(charge: i32) -> Vec<[i32; 3]> {
    let mut out = Vec::new();
    for x in (1 - 2 * charge)..=(2 * charge - 1) {
        for y in -2..=(2 * charge + 1) {
            for z in (1 - 2 * charge)..=(2 * charge - 1) {
                out.push([x, y, z]);
            }
        }
    }
    out
}

pub fn cube(r: i32) -> Vec<[i32; 3]> {
    let mut out = Vec::new();
    for x in -r..=r {
        for y in -r..=r {
            for z in -r..=r {
                out.push([x, y, z]);
            }
        }
    }
    out
}

pub fn hoe_area(charge: i32) -> Vec<[i32; 3]> {
    let r = charge * charge + 1;
    let mut out = Vec::new();
    for x in (-r)..=r {
        for z in (-r)..=r {
            out.push([x, 0, z]);
        }
    }
    out
}

pub fn mega_plane(look: Side) -> Vec<[i32; 3]> {
    let mut out = Vec::new();
    for a in -1..=1 {
        for b in -1..=1 {
            if (a, b) == (0, 0) {
                continue;
            }
            out.push(match look {
                Side::Down | Side::Up => [a, 0, b],
                Side::South | Side::North => [a, b, 0],
                Side::West | Side::East => [0, a, b],
            });
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    Rock,
    Wood,
    Earth,
    Other,
}

pub fn charge_speed(matter: Matter, job: Job, charge: u8, block: Material) -> f32 {
    if charge == 0 {
        return 1.0;
    }
    let c = f32::from(charge);
    let list = match matter {
        Matter::Dark => 14.0,
        Matter::Red => 18.0,
    };
    match (job, block) {
        (Job::Pickaxe | Job::Mace, Material::Rock) => 1.0 + c,
        (Job::Hammer, Material::Rock) => 30.0 / 14.0,
        (Job::Axe | Job::Katar, Material::Wood) => (list + 2.0 * c) / list,
        (Job::Hoe | Job::Katar | Job::Mace, Material::Earth) => (list + 4.0 * c) / list,
        (Job::Mace, _) => (2.0 + 4.0 * c) / 2.0,
        _ => 1.0,
    }
}

pub fn area_damage(matter: Matter, job: Job, charge: u8) -> Option<f32> {
    let base = match (job, matter) {
        (Job::Sword, Matter::Dark) => 12.0,
        (Job::Sword, Matter::Red) => 14.0,
        (Job::Katar, _) => 23.0,
        _ => return None,
    };
    Some(base + 2.0 * f32::from(charge))
}

pub fn sword_radius(paid: u8) -> f64 {
    f64::from(paid) / 1.5 + 2.0
}

pub const LEVEL_FUEL: i32 = 16;
pub const SHEAR_FUEL: i32 = 10;

pub fn shear_class(name: &str) -> (u32, u32) {
    match name {
        "red_matter_shears" => (2, 4),
        "red_katar" => (3, 2),
        _ => (1, 8),
    }
}

pub fn clone_chance(per: u32, shears: u32) -> u32 {
    per * shears
}

pub fn wool_count(roll: u32, charge: u32, div: u32) -> u32 {
    3 + roll + charge / div
}
pub const BLOCK_FUEL: i32 = 1;

pub const VEIN_LIMIT: usize = 512;

pub fn neighbours26() -> Vec<[i32; 3]> {
    cube(1).into_iter().filter(|d| *d != [0; 3]).collect()
}

pub fn sword_hits(all_mode: bool, is_player: bool, monster: bool) -> bool {
    !is_player && (all_mode || monster)
}
