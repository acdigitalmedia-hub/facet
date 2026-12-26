# Light and World Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give all eight maps side light, painted ground, hills into mist, soft marsh mist and real-looking lakes, inside the frame limit.

**Architecture:** Everything stays generated in code, using Bevy's standard material (no custom shaders). New focused modules build solids, painted textures, ground plants and water; `terrain.rs`, `atmosphere.rs`, `theme.rs` and `view.rs` use them. `core/` is not touched.

**Tech Stack:** Rust 2024, Bevy 0.20.

**Spec:** `docs/superpowers/specs/2026-12-26-light-and-world-design.md`. Working reference code: the `.patch` beside it.

## Global Constraints

- No change to rules, balance, map layouts, routes, saves, replays, bots or music. No new dependencies or paid assets.
- At 5120×1440, High, wave 16, every map: slowest 1% under 16.7 ms; typical frame at most 1 ms above the old look.
- Medium drops soft shading; Low also drops small ground plants; handheld leaves soft shading out.
- Gems, special towers, effects and enemy models keep their current look (parts 2 to 4).
- Work stays uncommitted until Austin asks for a commit.

## Review Focus

- Custom map with walls touching the border, or 15×15 / 51×51: terrain, shore and far land still build. (Task 3, 4)
- Camera zoomed fully out, low, on 32:9, or panned to a corner: no edge of land. (Task 3)
- Changing Quality mid-run: plants and shading switch without a restart. (Task 2, 5)
- Last wave of a run on ash: enemies still readable. (Task 1)
- Map changes many times in a session: textures are made once, not every time. (Task 2)

### Task 1: Side light

**Files:** Modify `src/theme.rs`, `src/atmosphere.rs`, `src/view.rs` (`FACET3D_CAM` holds the view), `src/main.rs` (`FACET3D_FRAMES` timer), `README.md`. Test: `src/atmosphere.rs`.

**Produces:** `atmosphere::evening(base: &SunBase, t: f32) -> Evening { to_sun: Vec3, color: Vec3, lux: f32, ambient: f32 }`, used by `light_shift`.

- [x] Test `sun_comes_from_the_side`: each theme at t = 0 and 1 has `to_sun.z > 0.0`, `to_sun.x.abs() > to_sun.z`, elevation ≥ 25°.
- [x] Test `last_wave_is_as_readable`: `lux` and `ambient` at t = 1 are ≥ 0.85 of t = 0.
- [x] See both fail; add `evening`, set the new theme values, see both pass.

### Task 2: Solids, paint and plants

**Files:** Create `src/solid.rs`, `src/paint.rs`, `src/dressing.rs`. Modify `src/mesh.rs`, `src/view.rs`.

**Produces:** `solid::{hull, chiseled, solid, rock, leaves}`, `Mb::tri_n`, UVs from `Mb::build`; `paint::Paint { Grass, Litter, Ash, Moss, Snow, Dirt, Stone }` and `paint::image(Paint) -> Image` (each made once per session, cached in `Gfx`); `dressing::mesh(&Terrain, &MapDef, road: &[Vec2], &Theme) -> Mesh`, spawned with a `Plants` marker hidden on Low.

- [x] Test `solids_have_no_holes` (500 seeds × 8, 15, 24 cuts) and `every_prop_is_finite` (no NaN position or normal in any tree, bush or rock).
- [x] Test `plants_keep_off_road_and_water` for all built-in maps.
- [x] Implement; boulders, trees and bushes use the solids; ground, road and props use the paints.

### Task 3: Land without an edge

**Files:** Modify `src/terrain.rs`, `src/atmosphere.rs`, `src/view.rs`, `src/main.rs`.

**Produces:** `terrain::{FAR: f32, hill(x, z, w, h, seed) -> f32}`, `Terrain::far_mesh() -> Mesh`, `atmosphere::fog_range(dist: f32, size: f32) -> (f32, f32)`.

- [x] Test `no_edge_in_view`: camera distances 6 to 90, pitch 0.35 to 1.53, aspects 1.6, 1.78, 3.56, boards 15 and 51, focus at every corner ±4: every ground point in view beyond `FAR` is past the fog's end.
- [x] Test `hills_stay_under_the_camera` for the same cameras.
- [x] Implement; far trees without shadows.

### Task 4: Lakes, cliffs and mist

**Files:** Create `src/water.rs`. Modify `src/terrain.rs`, `src/atmosphere.rs`, `src/view.rs`.

**Produces:** `terrain::shore(map, x, z) -> f32` (signed distance to the wall cells, corners rounded, negative inside), `water::{mesh, material, ripple}`.

- [x] Test `shore_matches_the_cells`: for every built-in map, each wall cell's centre is inside and each open cell's centre is outside.
- [x] Test `shore_handles_border_walls` on a 15×15 and a 51×51 map with walls on every border cell.
- [x] Implement; mist becomes soft textured banks.

### Task 5: Quality levels and speed

**Files:** Modify `src/main.rs`, `src/view.rs`.

**Produces:** `smoothing(q: Quality, handheld: bool) -> (Msaa, bool)`. (Soft shading was over the limit and became dark patches under rocks and towers; see the result in the spec.)

- [x] Test `edges_are_smoothed_one_way_only`.
- [x] Time all eight maps in wave 16, old and new, one at a time. Find the cause of the slow frames in the close corner view. Bring everything inside the limit.

### Task 6: Prove it

- [x] Before and after pictures: eight maps, plus 5120×1440 and 1280×800, start and last wave. Look for holes, floating props, edges, unreadable enemies.
- [x] `cargo test --release --locked --workspace` passes. Update `README.md`, `CLAUDE.md` and `TODO.md`.
