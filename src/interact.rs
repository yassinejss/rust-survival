//! The USE action: doors, storage boxes, dropped items, then trees/rocks.
//!
//! Known limitation: harvested trees/rocks stay visible (they are baked into
//! the chunk mesh) and just yield nothing for `HARVEST_COOLDOWN` seconds.

use std::collections::HashMap;

use bevy::prelude::*;

use crate::building::{self, structure_transform, StructureKind, StructureVisual, Structures};
use crate::inventory::{DroppedItem, Inventory};
use crate::items::{ItemKind, ItemStack};
use crate::player::input::PlayerInput;
use crate::player::{Player, PlayerSet};
use crate::state::AppState;
use crate::survival::Toast;
use crate::ui::panels::PanelState;
use crate::viewmodel::ViewSwing;
use crate::world::chunk::{find_prop, PropKind};

const REACH: f32 = 3.5;
const PICKUP_REACH: f32 = 2.5;
const HARVEST_COOLDOWN: f32 = 90.0;
const ACTION_INTERVAL: f32 = 0.5;
const BOX_SLOTS: usize = 12;

#[derive(Resource, Default)]
struct Harvested {
    last: HashMap<(i32, i32), f32>,
}

pub struct InteractPlugin;

impl Plugin for InteractPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Harvested>().add_systems(
            Update,
            interact
                .after(PlayerSet::Movement)
                .run_if(in_state(AppState::Playing)),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn interact(
    time: Res<Time>,
    input: Res<PlayerInput>,
    panel: Res<PanelState>,
    mut commands: Commands,
    player: Query<&Player>,
    mut inventory: ResMut<Inventory>,
    mut harvested: ResMut<Harvested>,
    mut toast: ResMut<Toast>,
    mut swing: ResMut<ViewSwing>,
    mut structures: ResMut<Structures>,
    mut visuals: Query<&mut Transform, With<StructureVisual>>,
    dropped: Query<(Entity, &DroppedItem, &Transform), Without<StructureVisual>>,
    mut cooldown: Local<f32>,
) {
    *cooldown = (*cooldown - time.delta_secs()).max(0.0);
    if panel.open || !input.interact || *cooldown > 0.0 {
        return;
    }
    let Ok(p) = player.single() else {
        return;
    };
    *cooldown = ACTION_INTERVAL;
    let facing = Vec3::new(-p.yaw.sin(), 0.0, -p.yaw.cos());

    // 1. Doors and storage boxes.
    if let Some(i) = building::nearest_interactable(&structures, p.feet, facing) {
        let kind = structures.list[i].kind;
        if kind == StructureKind::Door {
            let s = &mut structures.list[i];
            s.open = !s.open;
            let transform = structure_transform(s.kind, s.base, s.quarter, s.open);
            if let Ok(mut t) = visuals.get_mut(s.entity) {
                *t = transform;
            }
            toast.show(if s.open { "Door opened" } else { "Door closed" });
        } else {
            let selected = inventory.selected;
            if let Some(stack) = inventory.slots[selected].take() {
                let s = &mut structures.list[i];
                if s.storage.len() >= BOX_SLOTS {
                    inventory.slots[selected] = Some(stack);
                    toast.show("Box is full");
                } else {
                    toast.show(format!("Stored {} x{}", stack.kind.name(), stack.qty));
                    s.storage.push(stack);
                }
            } else {
                let s = &mut structures.list[i];
                if s.storage.is_empty() {
                    toast.show("Box is empty (select an item to store it)");
                } else {
                    let items = std::mem::take(&mut s.storage);
                    let mut moved = 0;
                    for stack in items {
                        let left = inventory.add(stack.kind, stack.qty);
                        moved += stack.qty - left;
                        if left > 0 {
                            s.storage.push(ItemStack {
                                kind: stack.kind,
                                qty: left,
                            });
                        }
                    }
                    toast.show(format!("Took {} items", moved));
                }
            }
        }
        return;
    }

    // 2. Items lying on the ground.
    let mut nearest: Option<(f32, Entity, ItemStack)> = None;
    for (entity, item, tf) in &dropped {
        let dist = Vec2::new(tf.translation.x - p.feet.x, tf.translation.z - p.feet.z).length();
        if dist <= PICKUP_REACH && nearest.map_or(true, |(d, _, _)| dist < d) {
            nearest = Some((dist, entity, item.stack));
        }
    }
    if let Some((_, entity, stack)) = nearest {
        let left = inventory.add(stack.kind, stack.qty);
        if left == 0 {
            commands.entity(entity).despawn();
        } else {
            commands.entity(entity).insert(DroppedItem {
                stack: ItemStack {
                    kind: stack.kind,
                    qty: left,
                },
            });
        }
        if left == stack.qty {
            toast.show("Inventory full");
        } else {
            toast.show(format!(
                "Picked up {} x{}",
                stack.kind.name(),
                stack.qty - left
            ));
        }
        return;
    }

    // 3. Trees and rocks.
    swing.requested = true;
    let Some(prop) = find_prop(p.feet, facing, REACH) else {
        toast.show("Nothing to use here");
        return;
    };
    let now = time.elapsed_secs();
    if let Some(last) = harvested.last.get(&prop.key) {
        if now - *last < HARVEST_COOLDOWN {
            toast.show("Already harvested");
            return;
        }
    }
    harvested.last.insert(prop.key, now);

    let tool = inventory.selected_kind();
    let mut parts: Vec<String> = Vec::new();
    let mut overflow = false;
    let mut give = |inventory: &mut Inventory, kind: ItemKind, qty: u32| {
        let left = inventory.add(kind, qty);
        if left > 0 {
            overflow = true;
        }
        if qty > left {
            parts.push(format!("+{} {}", qty - left, kind.short()));
        }
    };
    match prop.kind {
        PropKind::Tree => {
            let wood = if tool == Some(ItemKind::StoneHatchet) {
                8
            } else {
                4
            };
            give(&mut inventory, ItemKind::Wood, wood);
            if prop.variation > 0.5 {
                give(&mut inventory, ItemKind::Berries, 2);
            } else if prop.variation < 0.15 {
                give(&mut inventory, ItemKind::Cloth, 2);
            }
        }
        PropKind::Rock => {
            let pick = tool == Some(ItemKind::StonePickaxe);
            give(&mut inventory, ItemKind::Stone, if pick { 6 } else { 3 });
            if prop.variation > 0.7 {
                give(
                    &mut inventory,
                    ItemKind::MetalFragments,
                    if pick { 2 } else { 1 },
                );
            }
        }
    }
    if overflow {
        parts.push("(inventory full)".to_string());
    }
    toast.show(parts.join(", "));
}
