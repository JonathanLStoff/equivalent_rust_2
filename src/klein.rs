#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Star {
    Ein,
    Zwei,
    Drei,
    Vier,
    Sphere,
    Omega,
}

const BAR: i32 = 1001;

impl Star {

    pub fn from_id(id: &str) -> Option<Star> {
        Some(match id {
            "equivalent_rust_2:klein_star_ein" => Star::Ein,
            "equivalent_rust_2:klein_star_zwei" => Star::Zwei,
            "equivalent_rust_2:klein_star_drei" => Star::Drei,
            "equivalent_rust_2:klein_star_vier" => Star::Vier,
            "equivalent_rust_2:klein_star_sphere" => Star::Sphere,
            "equivalent_rust_2:klein_star_omega" => Star::Omega,
            _ => return None,
        })
    }

    pub fn level(self) -> u8 {
        match self {
            Star::Ein => 1,
            Star::Zwei => 2,
            Star::Drei => 3,
            Star::Vier => 4,
            Star::Sphere => 5,
            Star::Omega => 6,
        }
    }

    pub fn capacity(self) -> i32 {
        match self {
            Star::Ein => 50_000,
            Star::Zwei => 200_000,
            Star::Drei => 800_000,
            Star::Vier => 3_200_000,
            Star::Sphere => 12_800_000,
            Star::Omega => 51_200_000,
        }
    }

    pub fn add(self, points: i32, amount: i32) -> Option<i32> {
        (points <= self.capacity() - amount).then_some(points + amount)
    }

    pub fn take(self, points: i32, amount: i32) -> Option<i32> {
        (points >= amount).then_some(points - amount)
    }

    pub fn damage(self, points: i32) -> u32 {
        if points == 0 {
            return 0;
        }
        let capacity = self.capacity();
        if points > capacity {
            return 1;
        }
        u32::try_from(BAR - points / (capacity / 1000)).unwrap_or(0)
    }
}
