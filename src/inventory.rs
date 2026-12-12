//! Slot-based inventory: 6 hotbar slots followed by 18 backpack slots.
//! Slots hold real stacks with per-item stack limits.

use bevy::prelude::*;

use crate::items::{ItemKind, ItemStack, Recipe};

pub const HOTBAR: usize = 6;
pub const SLOTS: usize = 24;

#[derive(Resource, Clone, Debug)]
pub struct Inventory {
    pub slots: Vec<Option<ItemStack>>,
    /// Selected hotbar slot, `0..HOTBAR`.
    pub selected: usize,
}

impl Default for Inventory {
    fn default() -> Self {
        Self {
            slots: vec![None; SLOTS],
            selected: 0,
        }
    }
}

impl Inventory {
    /// Adds items, filling existing stacks first. Returns what did not fit.
    pub fn add(&mut self, kind: ItemKind, mut qty: u32) -> u32 {
        let limit = kind.stack_limit();
        for stack in self.slots.iter_mut().flatten() {
            if stack.kind == kind && stack.qty < limit {
                let n = (limit - stack.qty).min(qty);
                stack.qty += n;
                qty -= n;
                if qty == 0 {
                    return 0;
                }
            }
        }
        for slot in self.slots.iter_mut() {
            if slot.is_none() {
                let n = limit.min(qty);
                *slot = Some(ItemStack { kind, qty: n });
                qty -= n;
                if qty == 0 {
                    return 0;
                }
            }
        }
        qty
    }

    pub fn count(&self, kind: ItemKind) -> u32 {
        self.slots
            .iter()
            .flatten()
            .filter(|s| s.kind == kind)
            .map(|s| s.qty)
            .sum()
    }

    /// Removes `qty` items if that many are available.
    pub fn remove(&mut self, kind: ItemKind, mut qty: u32) -> bool {
        if self.count(kind) < qty {
            return false;
        }
        for slot in self.slots.iter_mut() {
            if qty == 0 {
                break;
            }
            let mut emptied = false;
            if let Some(stack) = slot.as_mut() {
                if stack.kind == kind {
                    let n = stack.qty.min(qty);
                    stack.qty -= n;
                    qty -= n;
                    emptied = stack.qty == 0;
                }
            }
            if emptied {
                *slot = None;
            }
        }
        true
    }

    pub fn selected_kind(&self) -> Option<ItemKind> {
        self.slots[self.selected].map(|s| s.kind)
    }

    /// Uses up one item of the selected hotbar slot.
    pub fn consume_selected(&mut self) -> bool {
        let index = self.selected;
        let mut emptied = false;
        match self.slots[index].as_mut() {
            Some(stack) => {
                stack.qty -= 1;
                emptied = stack.qty == 0;
            }
            None => return false,
        }
        if emptied {
            self.slots[index] = None;
        }
        true
    }

    pub fn can_craft(&self, recipe: &Recipe) -> bool {
        recipe
            .cost
            .iter()
            .all(|(kind, qty)| self.count(*kind) >= *qty)
    }

    /// Checks resources and free space, then deducts the cost and adds the output.
    pub fn craft(&mut self, recipe: &Recipe) -> Result<(), &'static str> {
        if !self.can_craft(recipe) {
            return Err("Not enough resources");
        }
        let mut trial = self.clone();
        for (kind, qty) in recipe.cost {
            trial.remove(*kind, *qty);
        }
        if trial.add(recipe.output, recipe.qty) > 0 {
            return Err("Inventory full");
        }
        *self = trial;
        Ok(())
    }
}

/// An item lying in the world; picked up with USE.
#[derive(Component)]
pub struct DroppedItem {
    pub stack: ItemStack,
}

pub struct InventoryPlugin;

impl Plugin for InventoryPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Inventory>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::RECIPES;

    #[test]
    fn add_respects_stack_limit() {
        let mut inv = Inventory::default();
        assert_eq!(inv.add(ItemKind::Berries, 45), 0);
        assert_eq!(inv.count(ItemKind::Berries), 45);
        assert_eq!(inv.slots.iter().flatten().count(), 3);
    }

    #[test]
    fn remove_and_craft() {
        let mut inv = Inventory::default();
        assert!(inv.craft(&RECIPES[0]).is_err());
        inv.add(ItemKind::Wood, 10);
        inv.add(ItemKind::Stone, 3);
        assert!(inv.craft(&RECIPES[0]).is_ok());
        assert_eq!(inv.count(ItemKind::Wood), 5);
        assert_eq!(inv.count(ItemKind::Stone), 0);
        assert_eq!(inv.count(ItemKind::StoneHatchet), 1);
    }
}
