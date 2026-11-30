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

use crate::player::PlayerPlugin;
use crate::settings::SettingsPlugin;
use crate::ui::UiPlugin;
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
                        backends: Some(Backends::VULKAN),
                        ..default()
                    }
                    .into(),
                    ..default()
                }),
        )
        .add_plugins((
            SettingsPlugin,
            WorldPlugin,
            PlayerPlugin,
            UiPlugin,
        ));

    #[cfg(target_os = "android")]
    app.sub_app_mut(RenderApp)
        .insert_resource(GpuPreprocessingSupport {
            max_supported_mode: GpuPreprocessingMode::None,
        });

    app.run();
}
