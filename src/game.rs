use bevy::prelude::*;
use bevy::render::{
    RenderApp,
    RenderPlugin,
    settings::{Backends, WgpuSettings},
    batching::gpu_preprocessing::{
        GpuPreprocessingMode,
        GpuPreprocessingSupport,
    },
};

use crate::building::BuildingPlugin;
use crate::character::CharacterPlugin;
use crate::interact::InteractPlugin;
use crate::inventory::InventoryPlugin;
use crate::menu::MenuPlugin;
use crate::perf::PerfPlugin;
use crate::player::PlayerPlugin;
use crate::settings::SettingsPlugin;
use crate::settings_menu::SettingsMenuPlugin;
use crate::save::SavePlugin;
use crate::state::StatePlugin;
use crate::survival::SurvivalPlugin;
use crate::ui::UiPlugin;
use crate::viewmodel::ViewmodelPlugin;
use crate::world::WorldPlugin;

pub fn sky_color() -> Color {
    Color::srgb(0.60, 0.74, 0.90)
}

fn primary_window() -> Window {
    #[cfg(target_os = "android")]
    {
        Window {
            resizable: false,
            ..default()
        }
    }

    #[cfg(not(target_os = "android"))]
    {
        Window {
            title: "Rust Survival".into(),
            resolution: (1280.0, 720.0).into(),
            ..default()
        }
    }
}

pub fn run() {
    let mut app = App::new();

    app.insert_resource(ClearColor(sky_color()))
        .insert_resource(AmbientLight {
            color: Color::srgb(0.75, 0.82, 1.0),
            brightness: 450.0,
            ..default()
        })
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(primary_window()),
                    ..default()
                })
                .set(RenderPlugin {
                    render_creation: WgpuSettings {
                        backends: Some(Backends::GL),
                        ..default()
                    }
                    .into(),
                    ..default()
                }),
        )
        .add_plugins((
            SettingsPlugin,
            StatePlugin,
            WorldPlugin,
            PlayerPlugin,
            SurvivalPlugin,
            InventoryPlugin,
            BuildingPlugin,
            InteractPlugin,
            SavePlugin,
            MenuPlugin,
            UiPlugin,
            ViewmodelPlugin,
            CharacterPlugin,
            PerfPlugin,
            SettingsMenuPlugin,
        ));

    #[cfg(target_os = "android")]
    app.sub_app_mut(RenderApp)
        .insert_resource(GpuPreprocessingSupport {
            max_supported_mode: GpuPreprocessingMode::None,
        });

    app.run();
}
