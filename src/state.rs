//! Top-level application state.

use bevy::prelude::*;

#[derive(States, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AppState {
    #[default]
    Menu,
    Playing,
    Paused,
}

/// True once the first game session has been set up (gameplay UI spawned), so
/// resuming from pause does not spawn it a second time.
#[derive(Resource, Default)]
pub struct GameStarted(pub bool);

pub fn game_not_started(started: Res<GameStarted>) -> bool {
    !started.0
}

fn mark_started(mut started: ResMut<GameStarted>) {
    started.0 = true;
}

pub struct StatePlugin;

impl Plugin for StatePlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<AppState>()
            .init_resource::<GameStarted>()
            .add_systems(OnExit(AppState::Playing), mark_started);
    }
}
