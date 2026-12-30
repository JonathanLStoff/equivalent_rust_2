use super::kit;
use ee2::klein::Star;
use ee2::repair;
use mod_api::*;
use rekkit_hooks::Game;

pub fn result(host: &mut dyn ServerHost, event: &mut PrepareItemCraftResultEvent<'_>) {
    let Some(game) = Game::new(host) else {
        return;
    };
    if event.result.is_none() {
        *event.result = repaired(&game, event.inputs);
        return;
    }
    let Some(result) = event.result.as_mut() else {
        return;
    };
    merge_points(&game, event.inputs, result);
}

pub fn block_result(host: &mut dyn ServerHost, event: &mut PrepareBlockCraftEvent<'_>) {
    if !event.kind.ends_with("crafter") {
        return;
    }
    let Some(mut game) = Game::new(host) else {
        return;
    };
    let Some(result) = event.result.as_mut() else {
        return;
    };
    let grid = game.stored(event.pos);
    let star = Star::from_id(kit::seen(&game, result).id());
    if grid.iter().all(Option::is_none) && star.is_some_and(|star| star != Star::Ein) {

        *event.result = None;
        return;
    }
    merge_points(&game, &grid, result);
}

fn merge_points(game: &Game, inputs: &[Option<ItemStack>], result: &mut ItemStack) {
    let mut item = kit::seen(game, result);
    if Star::from_id(item.id()).is_none() {
        return;
    }
    let points = repair::merged_points(
        inputs
            .iter()
            .flatten()
            .map(|input| kit::seen(game, input).points),
    );
    if points == 0 {
        return;
    }
    item.points = points;
    if let Some(made) = kit::made(game, &item) {
        *result = made;
    }
}

fn repaired(game: &Game, inputs: &[Option<ItemStack>]) -> Option<ItemStack> {
    let cells: Vec<&ItemStack> = inputs.iter().flatten().collect();
    let mut repairs = cells.iter().filter_map(|cell| {
        let id = game.item_id(cell.item());
        repair::repair(&id).map(|found| (*cell, found))
    });
    let (damaged, (dust, count)) = repairs.next()?;
    if repairs.next().is_some() {
        return None;
    }
    let dusts = cells
        .iter()
        .filter(|cell| game.item_id(cell.item()) == dust)
        .count();
    let count = usize::try_from(count).ok()?;
    if cells.len() != count + 1 || dusts != count {
        return None;
    }
    let mut whole = kit::seen(game, damaged);
    whole.stack.damage = 0;
    kit::made(game, &whole)
}
