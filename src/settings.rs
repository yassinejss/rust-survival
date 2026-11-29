use bevy::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraphicsPreset {
    Low,
    Medium,
    High,
}

impl GraphicsPreset {
    /// Radius, in chunks, that is kept loaded around the player.
    pub fn view_distance_chunks(self) -> i32 {
        match self {
            GraphicsPreset::Low => 3,
            GraphicsPreset::Medium => 4,
            GraphicsPreset::High => 6,
        }
    }
}

#[derive(Resource, Debug, Clone)]
pub struct GameSettings {
    pub preset: GraphicsPreset,
    pub view_distance_chunks: i32,
    /// Multiplier on the base look speed (1.0 = default).
    pub look_sensitivity: f32,
}

impl Default for GameSettings {
    fn default() -> Self {
        let preset = GraphicsPreset::Medium;
        Self {
            preset,
            view_distance_chunks: preset.view_distance_chunks(),
            look_sensitivity: 1.0,
        }
    }
}

impl GameSettings {
    pub fn apply_preset(&mut self, preset: GraphicsPreset) {
        self.preset = preset;
        self.view_distance_chunks = preset.view_distance_chunks();
    }
}

pub struct SettingsPlugin;

impl Plugin for SettingsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GameSettings>();
        #[cfg(not(target_os = "android"))]
        app.add_systems(Update, desktop_preset_keys);
    }
}

/// Desktop testing only: F1 / F2 / F3 switch between Low / Medium / High.
#[cfg(not(target_os = "android"))]
fn desktop_preset_keys(keys: Res<ButtonInput<KeyCode>>, mut settings: ResMut<GameSettings>) {
    if keys.just_pressed(KeyCode::F1) {
        settings.apply_preset(GraphicsPreset::Low);
    } else if keys.just_pressed(KeyCode::F2) {
        settings.apply_preset(GraphicsPreset::Medium);
    } else if keys.just_pressed(KeyCode::F3) {
        settings.apply_preset(GraphicsPreset::High);
    }
}
