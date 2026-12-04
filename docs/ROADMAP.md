# RustSurvival: audit and roadmap

Audit of the repository as uploaded (about 1,400 lines of Rust, Bevy 0.16.1,
Android ARMv7 + OpenGL ES). Preserved on purpose: `Backends::GL`,
`GpuPreprocessingMode::None` on Android, `armeabi-v7a`, the pinned Bevy version.

## What exists and works
- Procedural height-field terrain (`world/terrain.rs`), pure functions of position.
- Chunk streaming (64 m chunks, one merged mesh per chunk = one draw call).
- Collision against the same height field the mesh uses.
- First-person controller (walk, sprint, crouch, jump, swim, head bob).
- Touch controls: floating joystick, look swipe, Jump/Crouch/Run buttons.
- Debug HUD, crosshair, linear distance fog, one translucent water plane.

## What is missing (honest list)
No menu, no inventory, no items, no gathering, no crafting, no weapons, no
building, no day/night, no weather, no animals, no audio, no save system, no
textures or 3D models (everything is vertex-coloured cones). `assets/` is empty.

## Performance findings (16 FPS device)
1. Chunk meshes were built on the main thread (~35 K `height_at` calls per
   chunk plus `slope_at` per prop): frame hitches while walking. FIXED in this
   change: generation now runs on `AsyncComputeTaskPool`.
2. Default preset on Android was Medium (4 chunks = 256 m). Now Low (3 chunks)
   and a Very Low preset (2 chunks) exists. FIXED.
3. Fill-rate is the likely main cost on a PowerVR GE8320: full-screen fog,
   alpha-blended 6000 m water plane, per-pixel PBR lighting. NOT YET FIXED.
   Next: render at a reduced resolution scale (render-to-texture), cheaper
   unlit/simple terrain material on VeryLow/Low, smaller water plane.
4. No per-object LOD; far chunks use the same 33x33 grid. NOT YET FIXED.

## Plan
- Phase 1 (this commit): audit, async chunks, 4 presets. Needs a CI build to confirm.
- Phase 2: reduced render scale + cheaper materials, chunk LOD, simple sky/sun cycle.
- Phase 3: state machine (Menu / Loading / Playing), main menu, settings screen
  that really switches presets.
- Phase 4: touch layout polish (attack/interact/inventory buttons, hotbar).
- Phase 5: items, inventory, hotbar, gathering trees/rocks, crafting.
- Phase 6: weapons (melee first, then ranged), hit detection, then glTF models.
- Phase 7: building, hunger/thirst, animals, weather.
- Phase 8: save/load, final optimisation.

## Assets
Nothing downloaded yet. Candidates (check each license before use, record it in
`ASSET_LICENSES.md`): Kenney, Quaternius, Poly Haven, ambientCG (CC0).
Any glTF must be low-poly and texture-compressed for this GPU.

## Status after update 2 (still uncompiled, see README/chat)
Done in code: AppState (Menu/Playing), main menu over a live orbiting world
(PLAY / GRAPHICS preset cycle / QUIT), vitals (health, hunger, thirst,
stamina) with HUD bars, gathering wood/stone/berries from the trees and rocks
in front of you (USE button / E), eating (EAT button / F), drinking
(crouch in water), death and respawn (items lost).
Known limits: harvested props stay visible (baked into chunk meshes); no
settings screen beyond the preset button; no save/load; no crafting, weapons,
building, animals, weather, audio, 3D models or textures yet.

## Update 3 (uncompiled)
Added: player collides with trees (trunk circle) and rocks (jump-over-able);
Render Distance button in the menu cycles 2/4/6/8/12 chunks and changes the
live streaming radius and fog immediately. Not done: persistence of settings,
FPS limit, vsync toggle, resolution scale, shadows/texture/grass settings
(nothing to apply them to yet), inventory grid, crafting, building, models, audio.

## Update 4 (uncompiled): one consolidated pass
New modules: `state`, `items`, `inventory`, `building`, `interact`, `save`,
`ui/panels`. Menu: CONTINUE (if a save exists), NEW GAME, GRAPHICS preset,
RENDER DISTANCE (2/4/6/8/12), QUIT; pause menu (RESUME / SAVE / SAVE & QUIT).
Inventory: 24 slots (6 hotbar), stack limits, swap/move, drop, pick up.
Crafting: 10 recipes with real cost checks. Building: foundation, wall, door,
storage box, campfire with preview, snapping, validation and collision.
Persistence: settings, position, vitals, inventory, structures, box contents.
Limitations: placeholder cube look; campfire/clothing have no gameplay effect;
no roofs/door frames; no assets, audio, weapons, animals, weather, day/night;
no FPS limit / VSync / resolution scale / shadow-texture-grass settings.

## Update 5 (uncompiled): real texture pipeline
`scripts/fetch_assets.py` downloads a real CC0 PBR ground texture from the
ambientCG API into `assets/textures/terrain_albedo.png` and records its license.
`build.rs` enables the textured terrain only if that file exists at build time
(a missing texture would otherwise stall rendering). Only the albedo map is used
so far (no normal/roughness/AO maps, no 3D models, no viewmodel arms).

## Update 6: launcher icon
Generated from the owner's supplied image: PNGs for mdpi..xxxhdpi (legacy,
round, adaptive foreground), adaptive XML (incl. monochrome for Android 13
themed icons), `roundIcon` in the manifest, background colour #CD412B.
Resource set is verified by file listing only; not built or seen on a device.

## Update 7 (uncompiled): first-person arms, tools, icons
- `src/viewmodel.rs`: two arms (sleeve, forearm, palm, 4 fingers x 3 joints,
  thumb x 2) parented to the camera, with joint-driven grip poses (relaxed /
  gripping), two-handed hold for axe, pickaxe and spear, one-handed hammer and
  torch, equip/unequip lowering, swing/thrust on USE or PLACE, walk/run bob,
  sprint pose, idle breathing, look sway, jump lag and landing dip.
- Held models (cubes/cylinders): stone hatchet, stone pickaxe, wooden spear,
  building hammer, torch (new item + recipe, emissive flame, one point light).
- 16 original item icons in `assets/icons`, shown in hotbar, inventory, recipes.
Limits: not a skinned mesh from a modelling tool; stylised low-poly look;
no durability; hit timing is not synced to the swing; no sounds.

## Update 8 (uncompiled): settings, performance, third person
- `settings_menu.rs`: Settings screen (from main and pause menu), all rows real and
  saved: graphics preset, render distance 2/4/6/8/12, FPS limit 30/40/50/60,
  shadows on/off, adaptive quality, look sensitivity.
- `perf.rs`: frame limiter (sleeps at end of frame), adaptive quality (lowers the
  render distance one step when FPS stays under 80% of the cap for 6 s), sun
  shadows toggle (2 cascades, 70 m).
- CPU: cached prop lookups for per-frame collision/gathering; inventory UI refresh
  only when inventory/panel change.
- `character.rs`: full low-poly body (head+face, beanie, hoodie, hands, trousers,
  boots) with walk/run/jump/crouch/swing animation and the held tool; F5 or the CAM
  touch button toggles first/third person with a 0.25 s camera blend; body and
  first-person arms are never visible together.
- Inventory: SPLIT button halves the selected stack into a free slot.
Not done: resolution scale (no safe render-scale API on the GL path), texture
quality, audio settings, drag and drop, crafting queue/time/categories, UI restyle
beyond the settings screen, real PBR texture/model assets, any measured FPS.
