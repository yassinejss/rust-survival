//! Persistence: settings (preset + render distance) and the game save
//! (position, vitals, inventory, built structures and box contents), stored as
//! small text files. On Android they live in the app's private data directory.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use bevy::prelude::*;

use crate::building::{spawn_structure, BuildAssets, Structure, StructureKind, Structures};
use crate::inventory::{Inventory, HOTBAR, SLOTS};
use crate::items::{ItemKind, ItemStack};
use crate::player::Player;
use crate::settings::{GameSettings, GraphicsPreset, CHUNK_OPTIONS};
use crate::state::{game_not_started, AppState};
use crate::survival::{Toast, Vitals};

const AUTOSAVE_SECONDS: f32 = 60.0;

fn data_dir() -> Option<PathBuf> {
    #[cfg(target_os = "android")]
    {
        Some(PathBuf::from("/data/data/com.rustsurvival.game/files"))
    }
    #[cfg(target_os = "linux")]
    {
        let xdg_data_home = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from);
        if let Some(path) = xdg_data_home.filter(|path| path.is_absolute()) {
            return Some(path.join("rust-survival"));
        }

        std::env::var_os("HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .map(|path| path.join(".local/share/rust-survival"))
    }
    #[cfg(not(any(target_os = "android", target_os = "linux")))]
    {
        Some(PathBuf::from("."))
    }
}

#[cfg(target_os = "linux")]
fn migrate_legacy_file(name: &str, destination: &Path) -> io::Result<()> {
    if destination.try_exists()? {
        return Ok(());
    }

    let legacy = Path::new(name);
    if legacy == destination {
        return Ok(());
    }
    let contents = match fs::read(legacy) {
        Ok(contents) => contents,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };

    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)?;
    }

    let mut file = match OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)
    {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => return Ok(()),
        Err(error) => return Err(error),
    };

    if let Err(error) = file.write_all(&contents) {
        drop(file);
        if let Err(cleanup_error) = fs::remove_file(destination) {
            warn!(
                "Could not remove incomplete migrated file {}: {cleanup_error}",
                destination.display()
            );
        }
        return Err(error);
    }

    info!("Migrated legacy {name} to {}", destination.display());
    Ok(())
}

fn write_file(name: &str, text: String) -> bool {
    let Some(dir) = data_dir() else {
        error!("Cannot resolve a writable save directory for {name}");
        return false;
    };
    let path = dir.join(name);

    #[cfg(target_os = "linux")]
    if let Err(error) = migrate_legacy_file(name, &path) {
        warn!("Could not migrate legacy {name}: {error}");
    }

    if let Err(error) = fs::create_dir_all(&dir) {
        error!("Could not create save directory {}: {error}", dir.display());
        return false;
    }
    match fs::write(&path, text) {
        Ok(()) => true,
        Err(error) => {
            error!("Could not write {}: {error}", path.display());
            false
        }
    }
}

fn read_file(name: &str) -> Option<String> {
    let Some(dir) = data_dir() else {
        warn!("Cannot resolve a save directory while reading {name}");
        return None;
    };
    let path = dir.join(name);

    #[cfg(target_os = "linux")]
    if let Err(error) = migrate_legacy_file(name, &path) {
        warn!("Could not migrate legacy {name}: {error}");
    }

    match fs::read_to_string(&path) {
        Ok(text) => Some(text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => {
            warn!("Could not read {}: {error}", path.display());
            None
        }
    }
}

pub fn save_exists() -> bool {
    let Some(dir) = data_dir() else {
        error!("Cannot resolve a save directory");
        return false;
    };
    let path = dir.join("save.txt");

    #[cfg(target_os = "linux")]
    if let Err(error) = migrate_legacy_file("save.txt", &path) {
        warn!("Could not migrate legacy save.txt: {error}");
    }

    match path.try_exists() {
        Ok(exists) => exists,
        Err(error) => {
            warn!("Could not check for {}: {error}", path.display());
            false
        }
    }
}

#[derive(Clone)]
pub struct SavedStructure {
    pub kind: StructureKind,
    pub base: Vec3,
    pub quarter: u8,
    pub open: bool,
    pub stored: Vec<ItemStack>,
}

#[derive(Clone, Default)]
pub struct SaveData {
    pub pos: Option<Vec3>,
    pub vitals: Vitals,
    pub selected: usize,
    pub slots: Vec<(usize, ItemKind, u32)>,
    pub structures: Vec<SavedStructure>,
}

/// Set by the menu: `Some` = continue a saved game, `None` = new game.
#[derive(Resource, Default)]
pub struct LoadRequest(pub Option<SaveData>);

pub fn write_save(
    feet: Vec3,
    vitals: &Vitals,
    inventory: &Inventory,
    structures: &Structures,
) -> bool {
    let mut out = String::from("version 1\n");
    out.push_str(&format!("pos {} {} {}\n", feet.x, feet.y, feet.z));
    out.push_str(&format!(
        "vitals {} {} {} {}\n",
        vitals.health, vitals.hunger, vitals.thirst, vitals.stamina
    ));
    out.push_str(&format!("selected {}\n", inventory.selected));
    for (i, slot) in inventory.slots.iter().enumerate() {
        if let Some(stack) = slot {
            out.push_str(&format!("slot {} {} {}\n", i, stack.kind.id(), stack.qty));
        }
    }
    for (i, s) in structures.list.iter().enumerate() {
        out.push_str(&format!(
            "struct {} {} {} {} {} {}\n",
            s.kind.id(),
            s.base.x,
            s.base.y,
            s.base.z,
            s.quarter,
            s.open as u8
        ));
        for stack in &s.storage {
            out.push_str(&format!("stored {} {} {}\n", i, stack.kind.id(), stack.qty));
        }
    }
    write_file("save.txt", out)
}

pub fn read_save() -> Option<SaveData> {
    let text = read_file("save.txt")?;
    let mut data = SaveData::default();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let Some(key) = parts.next() else {
            continue;
        };
        let n: Vec<f32> = parts.filter_map(|t| t.parse().ok()).collect();
        match (key, n.len()) {
            ("pos", 3) => data.pos = Some(Vec3::new(n[0], n[1], n[2])),
            ("vitals", 4) => {
                data.vitals = Vitals {
                    health: n[0],
                    hunger: n[1],
                    thirst: n[2],
                    stamina: n[3],
                }
            }
            ("selected", 1) => data.selected = n[0] as usize,
            ("slot", 3) => {
                if let Some(kind) = ItemKind::from_id(n[1] as u8) {
                    data.slots.push((n[0] as usize, kind, n[2] as u32));
                }
            }
            ("struct", 6) => {
                if let Some(kind) = StructureKind::from_id(n[0] as u8) {
                    data.structures.push(SavedStructure {
                        kind,
                        base: Vec3::new(n[1], n[2], n[3]),
                        quarter: n[4] as u8,
                        open: n[5] > 0.5,
                        stored: Vec::new(),
                    });
                }
            }
            ("stored", 3) => {
                let index = n[0] as usize;
                if let (Some(kind), Some(s)) = (
                    ItemKind::from_id(n[1] as u8),
                    data.structures.get_mut(index),
                ) {
                    s.stored.push(ItemStack {
                        kind,
                        qty: n[2] as u32,
                    });
                }
            }
            _ => {}
        }
    }
    data.pos?;
    Some(data)
}

fn write_settings(settings: &GameSettings) {
    write_file(
        "settings.txt",
        format!(
            "preset {}\nchunks {}\nfps {}\nshadows {}\nadaptive {}\nsens {}\n",
            settings.preset.index(),
            settings.view_distance_chunks,
            settings.fps_limit,
            settings.shadows as u8,
            settings.adaptive_quality as u8,
            settings.look_sensitivity
        ),
    );
}

fn load_settings(mut settings: ResMut<GameSettings>) {
    let Some(text) = read_file("settings.txt") else {
        return;
    };
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let (Some(key), Some(value)) = (parts.next(), parts.next()) else {
            continue;
        };
        let Ok(raw) = value.parse::<f32>() else {
            continue;
        };
        let value = raw as i32;
        match key {
            "fps" if crate::settings::FPS_OPTIONS.contains(&(value as u32)) => {
                settings.fps_limit = value as u32;
            }
            "shadows" => settings.shadows = value != 0,
            "adaptive" => settings.adaptive_quality = value != 0,
            "sens" if (0.25..=3.0).contains(&raw) => settings.look_sensitivity = raw,
            "preset" => {
                if let Some(preset) = GraphicsPreset::from_index(value) {
                    settings.apply_preset(preset);
                }
            }
            "chunks" if CHUNK_OPTIONS.contains(&value) || (2..=12).contains(&value) => {
                settings.view_distance_chunks = value;
            }
            _ => {}
        }
    }
}

fn save_settings_on_change(settings: Res<GameSettings>) {
    if settings.is_changed() && !settings.is_added() {
        write_settings(&settings);
    }
}

/// Runs once when the first session starts: new game, or load the request.
#[allow(clippy::too_many_arguments)]
fn begin_game(
    mut commands: Commands,
    mut request: ResMut<LoadRequest>,
    assets: Res<BuildAssets>,
    mut vitals: ResMut<Vitals>,
    mut inventory: ResMut<Inventory>,
    mut structures: ResMut<Structures>,
    mut player: Query<&mut Player>,
) {
    *vitals = Vitals::default();
    *inventory = Inventory::default();
    structures.list.clear();

    let Some(data) = request.0.take() else {
        return;
    };
    *vitals = data.vitals;
    for (index, kind, qty) in data.slots {
        if index < SLOTS {
            inventory.slots[index] = Some(ItemStack { kind, qty });
        }
    }
    inventory.selected = data.selected.min(HOTBAR - 1);
    for s in data.structures {
        let entity = spawn_structure(&mut commands, &assets, s.kind, s.base, s.quarter, s.open);
        structures.list.push(Structure {
            kind: s.kind,
            base: s.base,
            quarter: s.quarter,
            open: s.open,
            storage: s.stored,
            entity,
        });
    }
    if let (Some(pos), Ok(mut p)) = (data.pos, player.single_mut()) {
        p.feet = pos;
        p.velocity = Vec3::ZERO;
    }
}

fn autosave(
    time: Res<Time>,
    vitals: Res<Vitals>,
    inventory: Res<Inventory>,
    structures: Res<Structures>,
    player: Query<&Player>,
    mut timer: Local<f32>,
) {
    *timer += time.delta_secs();
    if *timer < AUTOSAVE_SECONDS {
        return;
    }
    *timer = 0.0;
    if let Ok(p) = player.single() {
        write_save(p.feet, &vitals, &inventory, &structures);
    }
}

/// Used by the pause menu.
pub fn save_now(
    player: &Query<&Player>,
    vitals: &Vitals,
    inventory: &Inventory,
    structures: &Structures,
    toast: &mut Toast,
) {
    let ok = match player.single() {
        Ok(p) => write_save(p.feet, vitals, inventory, structures),
        Err(_) => false,
    };
    toast.show(if ok { "Game saved" } else { "Save failed" });
}

pub struct SavePlugin;

impl Plugin for SavePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LoadRequest>()
            .add_systems(Startup, load_settings)
            .add_systems(
                OnEnter(AppState::Playing),
                begin_game.run_if(game_not_started),
            )
            .add_systems(
                Update,
                (
                    save_settings_on_change,
                    autosave.run_if(in_state(AppState::Playing)),
                ),
            );
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn legacy_migration_copies_without_overwriting_or_deleting() {
        let id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "rust-survival-save-migration-{}-{id}",
            std::process::id()
        ));
        let legacy = root.join("legacy/save.txt");
        let destination = root.join("xdg/rust-survival/save.txt");
        fs::create_dir_all(legacy.parent().unwrap()).unwrap();
        fs::write(&legacy, "legacy contents").unwrap();

        migrate_legacy_file(legacy.to_str().unwrap(), &destination).unwrap();
        assert_eq!(fs::read_to_string(&destination).unwrap(), "legacy contents");
        assert_eq!(fs::read_to_string(&legacy).unwrap(), "legacy contents");

        fs::write(&destination, "newer contents").unwrap();
        migrate_legacy_file(legacy.to_str().unwrap(), &destination).unwrap();
        assert_eq!(fs::read_to_string(&destination).unwrap(), "newer contents");

        fs::remove_dir_all(root).unwrap();
    }
}
