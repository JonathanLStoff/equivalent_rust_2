use rekkit_core::side::Direction;

use crate::item::{Item, Slots};

pub const ENERGY_SIDES: [Direction; 6] = [
    Direction::Up,
    Direction::Down,
    Direction::South,
    Direction::North,
    Direction::East,
    Direction::West,
];

pub fn reciprocal(factor: f32) -> f32 {
    1.0 / factor
}

pub fn factor(pedestals: u32, watches: i32) -> f32 {
    let pedestal = 0.9_f32
        .powi(i32::try_from(pedestals).unwrap_or(i32::MAX))
        .max(0.1);
    pedestal * 0.9_f32.powi(watches)
}

pub fn sides_where(mut keep: impl FnMut(Direction) -> bool) -> i32 {
    i32::try_from(ENERGY_SIDES.into_iter().filter(|&side| keep(side)).count()).unwrap_or(0)
}

pub trait World {

    fn accepts(&mut self, side: Direction, amount: i32) -> bool;

    fn send(&mut self, side: Direction, amount: i32) -> bool;

    fn neighbour_bonus(&mut self, side: Direction) -> i32;

    fn is_relay(&mut self, side: Direction) -> bool;

    fn to_chest(&mut self, item: Item) -> bool;

    fn drop(&mut self, item: Item);
}

pub fn slot(slots: &Slots, i: usize) -> Option<&Item> {
    slots.get(i).and_then(Option::as_ref)
}

pub fn slot_mut(slots: &mut Slots, i: usize) -> Option<&mut Item> {
    slots.get_mut(i).and_then(Option::as_mut)
}

pub fn take_slot(slots: &mut Slots, i: usize) -> Option<Item> {
    slots.get_mut(i).and_then(Option::take)
}

pub fn set_slot(slots: &mut Slots, i: usize, item: Option<Item>) {
    if let Some(cell) = slots.get_mut(i) {
        *cell = item;
    }
}

pub fn take_copy(slots: &mut Slots, i: usize, simulate: bool) -> Option<Item> {
    let cell = slots.get_mut(i)?;
    if simulate {
        cell.clone()
    } else {
        cell.take()
    }
}

pub fn klein_points(item: Option<&Item>) -> i32 {
    item.filter(|held| held.star().is_some())
        .map_or(0, |held| held.points)
}

pub fn klein_bar(item: Option<&Item>, scale: i32) -> i32 {
    let Some((held, star)) = item.and_then(|held| Some((held, held.star()?))) else {
        return 0;
    };
    let bar = i64::from(held.points) * i64::from(scale) / i64::from(star.capacity());
    i32::try_from(bar).unwrap_or(scale)
}
