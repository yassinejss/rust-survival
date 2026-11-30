//! Survival loop: vitals, foraging/gathering, eating, death and respawn.
//!
//! Gathering works on the same deterministic props that chunk meshes draw
//! (`chunk::find_prop`). Known limitation: a harvested tree/rock stays visible
//! (it is baked into the chunk mesh) but yields nothing for `HARVEST_COOLDOWN`
//! seconds.

use std::collections::HashMap;

use bevy::prelude::*;

use crate::player::input::PlayerInput;
use crate::player::{Player, PlayerSet};
use crate::state::AppState;
use crate::world::chunk::{find_prop, PropKind};
use crate::world::terrain::{self, SEA_LEVEL};

const REACH: f32 = 3.5;
const HARVEST_COOLDOWN: f32 = 90.0;
const ACTION_INTERVAL: f32 = 0.5;

#[derive(Resource, Debug, Clone)]
pub struct Vitals {
    pub health: f32,
    pub hunger: f32,
    pub thirst: f32,
    pub stamina: f32,
}

impl Default for Vitals {
    fn default() -> Self {
        Self {
            health: 100.0,
            hunger: 100.0,
            thirst: 100.0,
            stamina: 100.0,
        }
    }
}

#[derive(Resource, Default, Debug, Clone)]
pub struct Inventory {
    pub wood: u32,
    pub stone: u32,
    pub food: u32,
}

#[derive(Resource, Default)]
struct Harvested {
    last: HashMap<(i32, i32), f32>,
}

#[derive(Resource, Default)]
pub struct Toast {
    pub text: String,
    pub timer: f32,
}

impl Toast {
    pub fn show(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.timer = 2.5;
    }
}

pub struct SurvivalPlugin;

impl Plugin for SurvivalPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Vitals>()
            .init_resource::<Inventory>()
            .init_resource::<Harvested>()
            .init_resource::<Toast>()
            .add_systems(OnEnter(AppState::Playing), reset_survival)
            .add_systems(
                Update,
                (update_vitals, gather, eat, respawn, tick_toast)
                    .chain()
                    .after(PlayerSet::Movement)
                    .run_if(in_state(AppState::Playing)),
            );
    }
}

fn reset_survival(mut vitals: ResMut<Vitals>, mut inventory: ResMut<Inventory>) {
    *vitals = Vitals::default();
    *inventory = Inventory::default();
}

fn update_vitals(
    time: Res<Time>,
    input: Res<PlayerInput>,
    player: Query<&Player>,
    mut vitals: ResMut<Vitals>,
) {
    let Ok(p) = player.single() else {
        return;
    };
    let dt = time.delta_secs().min(0.1);

    let sprinting = input.sprint && input.move_axis.y > 0.1 && !input.crouch;
    if sprinting && vitals.stamina > 0.0 {
        vitals.stamina -= 18.0 * dt;
    } else {
        vitals.stamina += 12.0 * dt;
    }
    vitals.hunger -= 0.07 * dt;
    vitals.thirst -= 0.10 * dt;

    // Crouch while standing in water to drink.
    let in_water = terrain::ground_height(p.feet.x, p.feet.z) < SEA_LEVEL - 0.2;
    if in_water && input.crouch {
        vitals.thirst += 25.0 * dt;
    }

    if vitals.hunger <= 0.0 || vitals.thirst <= 0.0 {
        vitals.health -= 2.0 * dt;
    } else if vitals.hunger > 40.0 && vitals.thirst > 40.0 {
        vitals.health += 1.5 * dt;
    }

    vitals.stamina = vitals.stamina.clamp(0.0, 100.0);
    vitals.hunger = vitals.hunger.clamp(0.0, 100.0);
    vitals.thirst = vitals.thirst.clamp(0.0, 100.0);
    vitals.health = vitals.health.min(100.0);
}

fn gather(
    time: Res<Time>,
    input: Res<PlayerInput>,
    player: Query<&Player>,
    mut inventory: ResMut<Inventory>,
    mut harvested: ResMut<Harvested>,
    mut toast: ResMut<Toast>,
    mut cooldown: Local<f32>,
) {
    *cooldown = (*cooldown - time.delta_secs()).max(0.0);
    if !input.interact || *cooldown > 0.0 {
        return;
    }
    let Ok(p) = player.single() else {
        return;
    };
    *cooldown = ACTION_INTERVAL;

    let facing = Vec3::new(-p.yaw.sin(), 0.0, -p.yaw.cos());
    let Some(prop) = find_prop(p.feet, facing, REACH) else {
        toast.show("Nothing to gather here");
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

    match prop.kind {
        PropKind::Tree => {
            inventory.wood += 4;
            if prop.variation > 0.5 {
                inventory.food += 2;
                toast.show("+4 wood, +2 berries");
            } else {
                toast.show("+4 wood");
            }
        }
        PropKind::Rock => {
            inventory.stone += 3;
            toast.show("+3 stone");
        }
    }
}

fn eat(
    time: Res<Time>,
    input: Res<PlayerInput>,
    mut vitals: ResMut<Vitals>,
    mut inventory: ResMut<Inventory>,
    mut toast: ResMut<Toast>,
    mut cooldown: Local<f32>,
) {
    *cooldown = (*cooldown - time.delta_secs()).max(0.0);
    if !input.eat || *cooldown > 0.0 {
        return;
    }
    *cooldown = ACTION_INTERVAL;
    if inventory.food == 0 {
        toast.show("No food");
        return;
    }
    inventory.food -= 1;
    vitals.hunger = (vitals.hunger + 30.0).min(100.0);
    toast.show("Ate berries (+30 hunger)");
}

fn respawn(
    mut vitals: ResMut<Vitals>,
    mut inventory: ResMut<Inventory>,
    mut player: Query<&mut Player>,
    mut toast: ResMut<Toast>,
) {
    if vitals.health > 0.0 {
        return;
    }
    let Ok(mut p) = player.single_mut() else {
        return;
    };
    let (x, z) = terrain::find_spawn();
    p.feet = Vec3::new(x, terrain::ground_height(x, z), z);
    p.velocity = Vec3::ZERO;
    *vitals = Vitals::default();
    *inventory = Inventory::default();
    toast.show("You died. Items lost.");
}

fn tick_toast(time: Res<Time>, mut toast: ResMut<Toast>) {
    if toast.timer > 0.0 {
        toast.timer -= time.delta_secs();
    }
}
