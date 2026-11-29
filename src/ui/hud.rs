use bevy::prelude::*;

use crate::world::{ChunkViewer, LoadedChunks};

#[derive(Component)]
pub struct DebugText;

pub fn setup_hud(mut commands: Commands) {
    // Debug overlay (fps, position, loaded chunks). Survival bars arrive in Milestone 2.
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(24.0),
            top: Val::Px(12.0),
            ..default()
        },
        Text::new(""),
        TextFont {
            font_size: 16.0,
            ..default()
        },
        TextColor(Color::WHITE),
        DebugText,
    ));

    // Crosshair.
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(50.0),
            top: Val::Percent(50.0),
            width: Val::Px(4.0),
            height: Val::Px(4.0),
            margin: UiRect::all(Val::Px(-2.0)),
            ..default()
        },
        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.8)),
    ));
}

pub fn update_debug_text(
    time: Res<Time>,
    loaded: Res<LoadedChunks>,
    viewer: Query<&Transform, With<ChunkViewer>>,
    mut text: Query<&mut Text, With<DebugText>>,
    mut elapsed: Local<f32>,
    mut smoothed_fps: Local<f32>,
) {
    let fps = 1.0 / time.delta_secs().max(1e-4);
    *smoothed_fps = if *smoothed_fps == 0.0 {
        fps
    } else {
        *smoothed_fps * 0.95 + fps * 0.05
    };
    *elapsed += time.delta_secs();
    if *elapsed < 0.25 {
        return;
    }
    *elapsed = 0.0;

    let (Ok(tf), Ok(mut text)) = (viewer.single(), text.single_mut()) else {
        return;
    };
    text.0 = format!(
        "{:.0} fps | chunks {} | x {:.0} y {:.0} z {:.0}",
        *smoothed_fps,
        loaded.map.len(),
        tf.translation.x,
        tf.translation.y,
        tf.translation.z
    );
}
