//! Hotbar, inventory/crafting panel and the BAG / PAUSE buttons.
//! Everything here reads and writes the real `Inventory`.

use bevy::prelude::*;
use bevy::ui::{Display, FlexWrap};

use crate::inventory::{DroppedItem, Inventory, HOTBAR, SLOTS};
use crate::items::{ItemKind, ItemStack, RECIPES};
use crate::player::Player;
use crate::state::AppState;
use crate::survival::Toast;
use crate::ui::maps::MapState;
use crate::world::terrain;

#[derive(Resource, Default)]
pub struct PanelState {
    pub open: bool,
    /// Slot picked in the panel (tap another slot to move/swap).
    pub selected: Option<usize>,
}

#[derive(Component)]
pub struct PanelRoot;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum UiButton {
    Hotbar(usize),
    Slot(usize),
    Recipe(usize),
    Drop,
    Split,
    Close,
    Bag,
    Pause,
}

#[derive(Component, Clone, Copy)]
pub enum UiLabel {
    Hotbar(usize),
    Slot(usize),
    Recipe(usize),
    Info,
}

/// Icon image of the item in slot `.0` (hotbar and inventory share slot indices).
#[derive(Component)]
pub struct UiIcon(usize);

/// Icon image of the output of recipe `.0`.
#[derive(Component)]
pub struct UiRecipeIcon(usize);

#[derive(Resource)]
pub struct ItemIcons(Vec<Handle<Image>>);

fn icon_node(size: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        width: Val::Px(size),
        height: Val::Px(size),
        ..default()
    }
}

/// Small quantity label in the bottom-right corner of a slot.
fn qty_node() -> Node {
    Node {
        position_type: PositionType::Absolute,
        right: Val::Px(3.0),
        bottom: Val::Px(1.0),
        ..default()
    }
}

const SLOT_SIZE: f32 = 62.0;
const IDLE: Color = Color::srgba(0.12, 0.12, 0.12, 0.85);
const SELECTED: Color = Color::srgba(0.80, 0.40, 0.10, 0.95);

fn label_font(size: f32) -> TextFont {
    TextFont {
        font_size: size,
        ..default()
    }
}

pub fn setup_panels(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.insert_resource(ItemIcons(
        ItemKind::ALL
            .iter()
            .map(|k| asset_server.load(format!("icons/item_{}.png", k.id())))
            .collect(),
    ));

    // Hotbar (bottom centre).
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(10.0),
            width: Val::Percent(100.0),
            justify_content: JustifyContent::Center,
            column_gap: Val::Px(6.0),
            ..default()
        })
        .with_children(|bar| {
            for i in 0..HOTBAR {
                bar.spawn((
                    Node {
                        width: Val::Px(56.0),
                        height: Val::Px(56.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(IDLE),
                    Button,
                    UiButton::Hotbar(i),
                ))
                .with_children(|b| {
                    b.spawn((
                        icon_node(46.0),
                        ImageNode::default().with_color(Color::srgba(1.0, 1.0, 1.0, 0.0)),
                        UiIcon(i),
                    ));
                    b.spawn((
                        qty_node(),
                        Text::new(""),
                        label_font(12.0),
                        TextColor(Color::WHITE),
                        UiLabel::Hotbar(i),
                    ));
                });
            }
        });

    // BAG and PAUSE buttons (top centre).
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            top: Val::Px(8.0),
            width: Val::Percent(100.0),
            justify_content: JustifyContent::Center,
            column_gap: Val::Px(10.0),
            ..default()
        })
        .with_children(|bar| {
            for (button, text) in [(UiButton::Bag, "BAG"), (UiButton::Pause, "II")] {
                bar.spawn((
                    Node {
                        width: Val::Px(78.0),
                        height: Val::Px(38.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(IDLE),
                    Button,
                    button,
                ))
                .with_children(|b| {
                    b.spawn((Text::new(text), label_font(16.0), TextColor(Color::WHITE)));
                });
            }
        });

    // Inventory + crafting panel (hidden until BAG is pressed).
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(5.0),
                top: Val::Percent(5.0),
                width: Val::Percent(90.0),
                height: Val::Percent(90.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                column_gap: Val::Px(24.0),
                row_gap: Val::Px(16.0),
                padding: UiRect::all(Val::Px(14.0)),
                overflow: Overflow::scroll_y(),
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.88)),
            PanelRoot,
        ))
        .with_children(|root| {
            // Left: inventory grid.
            root.spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(8.0),
                ..default()
            })
            .with_children(|left| {
                left.spawn((
                    Text::new("INVENTORY  (first row = hotbar)"),
                    label_font(18.0),
                    TextColor(Color::srgb(0.9, 0.5, 0.2)),
                ));
                left.spawn(Node {
                    width: Val::Px(6.0 * (SLOT_SIZE + 4.0)),
                    flex_direction: FlexDirection::Row,
                    flex_wrap: FlexWrap::Wrap,
                    row_gap: Val::Px(4.0),
                    column_gap: Val::Px(4.0),
                    ..default()
                })
                .with_children(|grid| {
                    for i in 0..SLOTS {
                        grid.spawn((
                            Node {
                                width: Val::Px(SLOT_SIZE),
                                height: Val::Px(SLOT_SIZE),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            BackgroundColor(IDLE),
                            Button,
                            UiButton::Slot(i),
                        ))
                        .with_children(|b| {
                            b.spawn((
                                icon_node(52.0),
                                ImageNode::default().with_color(Color::srgba(1.0, 1.0, 1.0, 0.0)),
                                UiIcon(i),
                            ));
                            b.spawn((
                                qty_node(),
                                Text::new(""),
                                label_font(12.0),
                                TextColor(Color::WHITE),
                                UiLabel::Slot(i),
                            ));
                        });
                    }
                });
                left.spawn((
                    Text::new(""),
                    label_font(14.0),
                    TextColor(Color::srgb(0.85, 0.85, 0.85)),
                    UiLabel::Info,
                ));
            });

            // Right: recipes and actions.
            root.spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(3.0),
                ..default()
            })
            .with_children(|right| {
                right.spawn((
                    Text::new("CRAFTING  (select to craft)"),
                    label_font(18.0),
                    TextColor(Color::srgb(0.9, 0.5, 0.2)),
                ));
                for i in 0..RECIPES.len() {
                    right
                        .spawn((
                            Node {
                                height: Val::Px(30.0),
                                padding: UiRect::horizontal(Val::Px(8.0)),
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            BackgroundColor(IDLE),
                            Button,
                            UiButton::Recipe(i),
                        ))
                        .with_children(|b| {
                            b.spawn((
                                Node {
                                    width: Val::Px(24.0),
                                    height: Val::Px(24.0),
                                    margin: UiRect::right(Val::Px(6.0)),
                                    ..default()
                                },
                                ImageNode::default(),
                                UiRecipeIcon(i),
                            ));
                            b.spawn((
                                Text::new(""),
                                label_font(14.0),
                                TextColor(Color::WHITE),
                                UiLabel::Recipe(i),
                            ));
                        });
                }
                right
                    .spawn(Node {
                        column_gap: Val::Px(8.0),
                        margin: UiRect::top(Val::Px(6.0)),
                        ..default()
                    })
                    .with_children(|row| {
                        for (button, text) in [
                            (UiButton::Drop, "DROP"),
                            (UiButton::Split, "SPLIT"),
                            (UiButton::Close, "CLOSE"),
                        ] {
                            row.spawn((
                                Node {
                                    width: Val::Px(110.0),
                                    height: Val::Px(36.0),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    ..default()
                                },
                                BackgroundColor(IDLE),
                                Button,
                                button,
                            ))
                            .with_children(|b| {
                                b.spawn((
                                    Text::new(text),
                                    label_font(16.0),
                                    TextColor(Color::WHITE),
                                ));
                            });
                        }
                    });
            });
        });
}

#[allow(clippy::too_many_arguments)]
pub fn ui_actions(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Query<(&UiButton, &Interaction), Changed<Interaction>>,
    mut inventory: ResMut<Inventory>,
    mut panel: ResMut<PanelState>,
    mut map: ResMut<MapState>,
    mut toast: ResMut<Toast>,
    mut next: ResMut<NextState<AppState>>,
    mut roots: Query<&mut Node, With<PanelRoot>>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    player: Query<&Player>,
) {
    let mut toggle = false;
    let mut close = false;
    let mut drop = false;
    let mut split = false;
    let mut pause = false;

    for (button, interaction) in &buttons {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match *button {
            UiButton::Hotbar(i) => inventory.selected = i,
            UiButton::Slot(i) => {
                let current = panel.selected;
                match current {
                    None => panel.selected = Some(i),
                    Some(s) if s == i => panel.selected = None,
                    Some(s) => {
                        inventory.slots.swap(s, i);
                        panel.selected = None;
                    }
                }
            }
            UiButton::Recipe(i) => match inventory.craft(&RECIPES[i]) {
                Ok(()) => toast.show(format!("Crafted {}", RECIPES[i].output.name())),
                Err(message) => toast.show(message),
            },
            UiButton::Drop => drop = true,
            UiButton::Split => split = true,
            UiButton::Close => close = true,
            UiButton::Bag => toggle = true,
            UiButton::Pause => pause = true,
        }
    }

    if keys.just_pressed(KeyCode::Tab) {
        toggle = true;
    }
    if keys.just_pressed(KeyCode::KeyQ) {
        drop = true;
    }
    if keys.just_pressed(KeyCode::Escape) {
        if panel.open {
            close = true;
        } else if map.open {
            map.open = false;
        } else {
            pause = true;
        }
    }
    for (i, key) in [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
    ]
    .into_iter()
    .enumerate()
    {
        if keys.just_pressed(key) {
            inventory.selected = i;
        }
    }

    if toggle {
        panel.open = !panel.open;
    }
    if close {
        panel.open = false;
    }
    if !panel.open && panel.selected.is_some() {
        panel.selected = None;
    }
    if pause {
        panel.open = false;
        panel.selected = None;
        next.set(AppState::Paused);
    }
    let display = if panel.open {
        Display::Flex
    } else {
        Display::None
    };
    for mut node in &mut roots {
        if node.display != display {
            node.display = display;
        }
    }

    if split {
        match panel
            .selected
            .and_then(|i| inventory.slots[i].map(|s| (i, s)))
        {
            None => toast.show("Select a stack first"),
            Some((_, stack)) if stack.qty < 2 => toast.show("Nothing to split"),
            Some((i, stack)) => match inventory.slots.iter().position(|s| s.is_none()) {
                None => toast.show("No free slot"),
                Some(empty) => {
                    let half = stack.qty / 2;
                    inventory.slots[i] = Some(ItemStack {
                        kind: stack.kind,
                        qty: stack.qty - half,
                    });
                    inventory.slots[empty] = Some(ItemStack {
                        kind: stack.kind,
                        qty: half,
                    });
                    toast.show("Stack split");
                }
            },
        }
        panel.selected = None;
    }

    if drop {
        let index = panel.selected.unwrap_or(inventory.selected);
        if let Ok(p) = player.single() {
            if let Some(stack) = inventory.slots[index].take() {
                let facing = Vec3::new(-p.yaw.sin(), 0.0, -p.yaw.cos());
                let x = p.feet.x + facing.x * 1.2;
                let z = p.feet.z + facing.z * 1.2;
                let y = terrain::ground_height(x, z) + 0.2;
                commands.spawn((
                    Mesh3d(meshes.add(Cuboid::new(0.3, 0.3, 0.3))),
                    MeshMaterial3d(materials.add(StandardMaterial {
                        base_color: stack.kind.color(),
                        ..default()
                    })),
                    Transform::from_xyz(x, y, z),
                    DroppedItem { stack },
                ));
                toast.show(format!("Dropped {} x{}", stack.kind.name(), stack.qty));
            }
        }
        panel.selected = None;
    }
}

fn slot_text(slot: &Option<ItemStack>) -> String {
    match slot {
        Some(stack) if stack.qty > 1 => format!("{}", stack.qty),
        _ => String::new(),
    }
}

pub fn refresh_ui(
    inventory: Res<Inventory>,
    panel: Res<PanelState>,
    icons: Option<Res<ItemIcons>>,
    mut labels: Query<(&mut Text, &UiLabel)>,
    mut buttons: Query<(&UiButton, &mut BackgroundColor)>,
    mut slot_icons: Query<(&mut ImageNode, &UiIcon), Without<UiRecipeIcon>>,
    mut recipe_icons: Query<(&mut ImageNode, &UiRecipeIcon), Without<UiIcon>>,
) {
    let icons_changed = icons.as_ref().is_some_and(|i| i.is_changed());
    if !(inventory.is_changed() || panel.is_changed() || icons_changed) {
        return;
    }
    if let Some(icons) = icons.as_ref() {
        for (mut image, icon) in &mut slot_icons {
            match inventory.slots[icon.0] {
                Some(stack) => {
                    let handle = &icons.0[stack.kind.id() as usize];
                    if image.image != *handle {
                        image.image = handle.clone();
                    }
                    if image.color != Color::WHITE {
                        image.color = Color::WHITE;
                    }
                }
                None => {
                    let clear = Color::srgba(1.0, 1.0, 1.0, 0.0);
                    if image.color != clear {
                        image.color = clear;
                    }
                }
            }
        }
        for (mut image, icon) in &mut recipe_icons {
            let handle = &icons.0[RECIPES[icon.0].output.id() as usize];
            if image.image != *handle {
                image.image = handle.clone();
            }
        }
    }

    for (mut text, label) in &mut labels {
        let wanted = match *label {
            UiLabel::Hotbar(i) | UiLabel::Slot(i) => slot_text(&inventory.slots[i]),
            UiLabel::Recipe(i) => {
                format!("{}: {}", RECIPES[i].output.name(), RECIPES[i].describe())
            }
            UiLabel::Info => match panel.selected.and_then(|i| inventory.slots[i]) {
                Some(stack) => format!(
                    "Selected: {} x{}. Tap another slot to move it, or DROP.",
                    stack.kind.name(),
                    stack.qty
                ),
                None => "Select a slot, then select another to move or swap.".to_string(),
            },
        };
        if text.0 != wanted {
            text.0 = wanted;
        }
    }

    for (button, mut background) in &mut buttons {
        let wanted = match *button {
            UiButton::Hotbar(i) => {
                if inventory.selected == i {
                    SELECTED
                } else {
                    IDLE
                }
            }
            UiButton::Slot(i) => {
                if panel.selected == Some(i) {
                    SELECTED
                } else if inventory.slots[i].is_some() {
                    Color::srgba(0.22, 0.22, 0.22, 0.92)
                } else {
                    IDLE
                }
            }
            UiButton::Recipe(i) => {
                if inventory.can_craft(&RECIPES[i]) {
                    Color::srgba(0.15, 0.40, 0.15, 0.9)
                } else {
                    Color::srgba(0.35, 0.12, 0.12, 0.9)
                }
            }
            _ => continue,
        };
        if background.0 != wanted {
            background.0 = wanted;
        }
    }
}
