//! Item definitions and crafting recipes (original data, no external assets).

use bevy::prelude::*;

use crate::building::StructureKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ItemKind {
    Wood,
    Stone,
    Cloth,
    MetalFragments,
    Berries,
    StoneHatchet,
    StonePickaxe,
    WoodenSpear,
    BuildingHammer,
    Campfire,
    Foundation,
    Wall,
    Door,
    StorageBox,
    Clothing,
    Torch,
}

impl ItemKind {
    pub const ALL: [ItemKind; 16] = [
        ItemKind::Wood,
        ItemKind::Stone,
        ItemKind::Cloth,
        ItemKind::MetalFragments,
        ItemKind::Berries,
        ItemKind::StoneHatchet,
        ItemKind::StonePickaxe,
        ItemKind::WoodenSpear,
        ItemKind::BuildingHammer,
        ItemKind::Campfire,
        ItemKind::Foundation,
        ItemKind::Wall,
        ItemKind::Door,
        ItemKind::StorageBox,
        ItemKind::Clothing,
        ItemKind::Torch,
    ];

    pub fn id(self) -> u8 {
        Self::ALL.iter().position(|k| *k == self).unwrap_or(0) as u8
    }

    pub fn from_id(id: u8) -> Option<Self> {
        Self::ALL.get(id as usize).copied()
    }

    pub fn name(self) -> &'static str {
        match self {
            ItemKind::Wood => "Wood",
            ItemKind::Stone => "Stone",
            ItemKind::Cloth => "Cloth",
            ItemKind::MetalFragments => "Metal Fragments",
            ItemKind::Berries => "Berries",
            ItemKind::StoneHatchet => "Stone Hatchet",
            ItemKind::StonePickaxe => "Stone Pickaxe",
            ItemKind::WoodenSpear => "Wooden Spear",
            ItemKind::BuildingHammer => "Building Hammer",
            ItemKind::Campfire => "Campfire",
            ItemKind::Foundation => "Wood Foundation",
            ItemKind::Wall => "Wood Wall",
            ItemKind::Door => "Wood Door",
            ItemKind::StorageBox => "Storage Box",
            ItemKind::Clothing => "Clothing",
            ItemKind::Torch => "Torch",
        }
    }

    /// Short label that fits in a slot.
    pub fn short(self) -> &'static str {
        match self {
            ItemKind::Wood => "Wood",
            ItemKind::Stone => "Stone",
            ItemKind::Cloth => "Cloth",
            ItemKind::MetalFragments => "Metal",
            ItemKind::Berries => "Berry",
            ItemKind::StoneHatchet => "Hatchet",
            ItemKind::StonePickaxe => "Pick",
            ItemKind::WoodenSpear => "Spear",
            ItemKind::BuildingHammer => "Hammer",
            ItemKind::Campfire => "Fire",
            ItemKind::Foundation => "Found.",
            ItemKind::Wall => "Wall",
            ItemKind::Door => "Door",
            ItemKind::StorageBox => "Box",
            ItemKind::Clothing => "Shirt",
            ItemKind::Torch => "Torch",
        }
    }

    pub fn color(self) -> Color {
        match self {
            ItemKind::Wood => Color::srgb(0.45, 0.30, 0.15),
            ItemKind::Stone => Color::srgb(0.50, 0.50, 0.52),
            ItemKind::Cloth => Color::srgb(0.80, 0.78, 0.65),
            ItemKind::MetalFragments => Color::srgb(0.62, 0.45, 0.35),
            ItemKind::Berries => Color::srgb(0.70, 0.12, 0.30),
            ItemKind::StoneHatchet | ItemKind::StonePickaxe | ItemKind::WoodenSpear => {
                Color::srgb(0.35, 0.50, 0.65)
            }
            ItemKind::BuildingHammer => Color::srgb(0.55, 0.55, 0.30),
            ItemKind::Campfire => Color::srgb(0.85, 0.40, 0.10),
            ItemKind::Foundation | ItemKind::Wall | ItemKind::Door | ItemKind::StorageBox => {
                Color::srgb(0.55, 0.38, 0.20)
            }
            ItemKind::Clothing => Color::srgb(0.30, 0.45, 0.30),
            ItemKind::Torch => Color::srgb(0.95, 0.55, 0.15),
        }
    }

    pub fn stack_limit(self) -> u32 {
        match self {
            ItemKind::Wood | ItemKind::Stone => 200,
            ItemKind::Cloth | ItemKind::MetalFragments => 100,
            ItemKind::Berries => 20,
            ItemKind::Foundation | ItemKind::Wall | ItemKind::Door => 10,
            ItemKind::StorageBox | ItemKind::Campfire => 5,
            _ => 1,
        }
    }

    /// The structure this item places, if it is a building item.
    pub fn structure(self) -> Option<StructureKind> {
        match self {
            ItemKind::Foundation => Some(StructureKind::Foundation),
            ItemKind::Wall => Some(StructureKind::Wall),
            ItemKind::Door => Some(StructureKind::Door),
            ItemKind::StorageBox => Some(StructureKind::StorageBox),
            ItemKind::Campfire => Some(StructureKind::Campfire),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemStack {
    pub kind: ItemKind,
    pub qty: u32,
}

pub struct Recipe {
    pub output: ItemKind,
    pub qty: u32,
    pub cost: &'static [(ItemKind, u32)],
}

impl Recipe {
    pub fn describe(&self) -> String {
        self.cost
            .iter()
            .map(|(kind, qty)| format!("{} {}", qty, kind.short()))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

pub const RECIPES: [Recipe; 11] = [
    Recipe {
        output: ItemKind::StoneHatchet,
        qty: 1,
        cost: &[(ItemKind::Wood, 5), (ItemKind::Stone, 3)],
    },
    Recipe {
        output: ItemKind::StonePickaxe,
        qty: 1,
        cost: &[(ItemKind::Wood, 5), (ItemKind::Stone, 5)],
    },
    Recipe {
        output: ItemKind::WoodenSpear,
        qty: 1,
        cost: &[(ItemKind::Wood, 6)],
    },
    Recipe {
        output: ItemKind::BuildingHammer,
        qty: 1,
        cost: &[(ItemKind::Wood, 4), (ItemKind::Stone, 2)],
    },
    Recipe {
        output: ItemKind::Campfire,
        qty: 1,
        cost: &[(ItemKind::Wood, 10), (ItemKind::Stone, 5)],
    },
    Recipe {
        output: ItemKind::Foundation,
        qty: 1,
        cost: &[(ItemKind::Wood, 20)],
    },
    Recipe {
        output: ItemKind::Wall,
        qty: 1,
        cost: &[(ItemKind::Wood, 10)],
    },
    Recipe {
        output: ItemKind::Door,
        qty: 1,
        cost: &[(ItemKind::Wood, 8), (ItemKind::MetalFragments, 2)],
    },
    Recipe {
        output: ItemKind::StorageBox,
        qty: 1,
        cost: &[(ItemKind::Wood, 12)],
    },
    Recipe {
        output: ItemKind::Clothing,
        qty: 1,
        cost: &[(ItemKind::Cloth, 6)],
    },
    Recipe {
        output: ItemKind::Torch,
        qty: 1,
        cost: &[(ItemKind::Wood, 3), (ItemKind::Cloth, 1)],
    },
];
