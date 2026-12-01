use bevy::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraphicsPreset {
    VeryLow,
    Low,
    Medium,
    High,
}

impl GraphicsPreset {
    pub fn index(self) -> i32 {
        match self {
            GraphicsPreset::VeryLow => 0,
            GraphicsPreset::Low => 1,
            GraphicsPreset::Medium => 2,
            GraphicsPreset::High => 3,
        }
    }

    pub fn from_index(i: i32) -> Option<Self> {
        match i {
            0 => Some(GraphicsPreset::VeryLow),
            1 => Some(GraphicsPreset::Low),
            2 => Some(GraphicsPreset::Medium),
            3 => Some(GraphicsPreset::High),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            GraphicsPreset::VeryLow => "VERY LOW",
            GraphicsPreset::Low => "LOW",
            GraphicsPreset::Medium => "MEDIUM",
            GraphicsPreset::High => "HIGH",
        }
    }

    pub fn next(self) -> Self {
        match self {
            GraphicsPreset::VeryLow => GraphicsPreset::Low,
            GraphicsPreset::Low => GraphicsPreset::Medium,
            GraphicsPreset::Medium => GraphicsPreset::High,
            GraphicsPreset::High => GraphicsPreset::VeryLow,
        }
    }

    /// Radius, in chunks, that is kept loaded around the player.
    pub fn view_distance_chunks(self) -> i32 {
        match self {
            GraphicsPreset::VeryLow => 2,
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
        // Android defaults to Low: the target phone (PowerVR GE8320) is fill-rate bound.
        let preset = if cfg!(target_os = "android") {
            GraphicsPreset::Low
        } else {
            GraphicsPreset::Medium
        };
        Self {
            preset,
            view_distance_chunks: preset.view_distance_chunks(),
            look_sensitivity: 1.0,
        }
    }
}

/// Render-distance choices (in chunks of 64 m) offered in the Graphics menu.
pub const CHUNK_OPTIONS: [i32; 5] = [2, 4, 6, 8, 12];

impl GameSettings {
    /// Next larger render distance, wrapping back to the smallest.
    pub fn cycle_view_distance(&mut self) {
        let current = self.view_distance_chunks;
        self.view_distance_chunks = CHUNK_OPTIONS
            .iter()
            .copied()
            .find(|&c| c > current)
            .unwrap_or(CHUNK_OPTIONS[0]);
    }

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

/// Desktop testing only: F1..F4 switch between Very Low / Low / Medium / High.
#[cfg(not(target_os = "android"))]
fn desktop_preset_keys(keys: Res<ButtonInput<KeyCode>>, mut settings: ResMut<GameSettings>) {
    if keys.just_pressed(KeyCode::F1) {
        settings.apply_preset(GraphicsPreset::VeryLow);
    } else if keys.just_pressed(KeyCode::F2) {
        settings.apply_preset(GraphicsPreset::Low);
    } else if keys.just_pressed(KeyCode::F3) {
        settings.apply_preset(GraphicsPreset::Medium);
    } else if keys.just_pressed(KeyCode::F4) {
        settings.apply_preset(GraphicsPreset::High);
    }
}
