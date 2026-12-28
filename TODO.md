# Facet – Roadmap / TODO

Check items off as they land. Newest decisions go in "Notes" at the bottom.

## 1. Menus & quality of life  ✓
- [x] Pause menu (Esc): Resume, Restart, Settings, How to play, Quit to title
- [x] Settings screen: music volume, effects volume, fullscreen, graphics quality, show health bars (saved)
- [x] How to play page (rules: place, keep, combine, recipes, maze, flyers, bosses, controls)
- [x] First-game tips (short hints shown during the first run)
- [x] Hover tooltips on panel buttons and towers on the board
- [x] Confirmation before removing a rock
- [x] End-of-run summary: waves cleared, kills, damage by tower, best gem

## 2. Gameplay depth  ✓
- [x] New enemy abilities: invisible (needs detector), healers, shielded / magic-immune, sprinters, splitters
- [x] More specials, incl. a second tier (special + special/gems → stronger special)
- [x] New special effects: chain-slow, burning ground, gold on kill
- [x] Seeded daily challenge (same gem rolls for everyone)
- [x] Run mutators (double flyers, no rock removal, …)
- [x] Rebalance after new content (bot: `cd core && MAP=n DIFF=d cargo test --release bot_runs -- --nocapture`)

## 3. Maps  ✓
- [x] More maps (Riverbend, The Crucible, Frozen Crossing)
- [x] In-game map editor (checkpoints, walls, theme) writing to `data/maps.json`

## 4. Visual polish, part 2  ✓ (awaiting playtest)
- [x] Gem-specific attacks (frost bolts, fireballs, poison spit, beams)
- [x] Creature hit reactions
- [x] Ambient weather per theme (snow, leaves, embers, marsh fog)
- [x] Light shift over the course of a run (day → evening)

## 5. Packaging
- [x] Retire the 2D version (removed; it's in git history). 3D client moved to the project root
- [x] Installed-game paths: built-in maps/balance embedded, custom maps in the user folder
- [x] Linux AppImage (`scripts/build-appimage.sh`)
- [x] Windows build (zip, from CI) – needs testing in a VM
- [x] Automatic releases: GitHub Actions on `v*` tags (`.github/workflows/release.yml`)
- [x] First CI run checked, first release (v0.1.0) tagged

## 6. Steam Deck & controller  ✓
- [x] Controller support: board cursor, face-button actions, camera on right stick/triggers (`src/pad.rs`)
- [x] Menus navigable by controller (focus highlight, A/B, sliders, scrolling) (`src/nav.rs`)
- [x] Controller button hints that switch with the last input device; Controller section in How to Play
- [x] Small screens: Interface size setting (100/115/130%), compact title layout, scrolling side panel
- [x] Fullscreen by default on the Deck; Steam library artwork (`packaging/steam/`); Deck guide in README
- [x] Controller on the PC: 8BitDo Ultimate 2 had X/Y swapped (missing SDL mapping), fixed
- [x] Playtest on the Deck (Game Mode, non-Steam game): works fine (user, 2026-12-04)
- [ ] Map editor stays mouse/touch only (by choice)

## 7. In-game updater  ✓
- [x] Title screen checks GitHub releases; Update / What's new / Not now; progress; restart
- [x] AppImage replaces itself in place; Windows zip swaps files (*.old removed next start)
- [x] Downloads checked against SHA256SUMS (published by CI); fixed release file names
- [x] Tested end to end against a local server (update installs; bad checksum refused)
- [x] Tagged v0.1.1 (release has AppImage, Windows zip, SHA256SUMS)
- [x] Install v0.1.1 once by hand on each device (user, 2026-12-04)
- [ ] Windows update path tested in the VM

## 8. Playtest fixes (2026-11-26)
- [x] Leviathan's regeneration only works after 2 s without damage (2%/s, was 3%/s always):
      in endless its HP outgrew any maze's damage
- [x] Misclicks: optional "Click twice to place" (gems are rolled on placement, so an undo
      would leak the gem or allow re-rolls; preventing the misclick is the fair fix)
- [x] Quit buttons: title screen, pause menu (Save & Quit to Title / Save & Quit Game)
- [x] Saved runs: on leaving, closing the window and each round start; continue prompt at startup
- [x] Playtest: endless Leviathan, click twice to place, quit and continue a run: all fine (user, 2026-12-04)

## 9. UI overhaul (2026-11-26)
- [x] Board view: wave/lives/gold card (top left), speed (top right), gem tray (bottom)
- [x] Gem tray: this round's gems, click to select (beam on the board while hovered), Keep/Combine
- [x] Quality pips (1–5 diamonds) on gems in the tray, panel and tooltips; quality ladder
      worst → best with odds in Gem Quality
- [x] Side panel: selected, recipes, gem quality, next wave; book and camera at the bottom
- [x] Full board: a round that runs out of room goes to choosing; none placed → Start the wave
- [x] Playtested; released v0.1.2

## 13. Mender balance (2026-11-27, released v0.1.5)
- [x] Endless wave 27 (Menders, ~224k HP each) was unkillable: heals stacked (each mender
      healed 4%/s to everything near it). Now heals don't stack, skip enemies hit in the last
      second or poisoned, rate 3%/s, Menders 0.5× HP. Bot: wave 27 now cleared in every run
      that reaches it (was: all 10 escaped)
- [x] Playtest: fine for a while (user, 2026-12-04)

## 12. Prompts and reminders (2026-11-27, released v0.1.5)
- [x] Checkpoint / Start / Exit labels drawn under the interface (they showed over the tray)
- [x] Reminder above the tray when a gem quality upgrade is affordable before placing
- [x] Reminder above the tray when a recipe is ready, with Show me / Forge (new key: F)
- [x] Button prompts drawn as keycaps and controller buttons (src/glyph.rs, `{K|A}` in text)
- [x] Help lists keyboard and controller controls with the same icons
- [x] Playtest

## 11. Targeting, upcoming waves, Tab (2026-11-26, released v0.1.3)
- [x] Per-tower targeting: First / Last / Strongest / Weakest (panel buttons, T, controller Y)
- [x] Next Wave shows the 4 waves after it (boss / flying tags, details on hover)
- [x] Tab / Shift+Tab cycle towers (new gems while choosing), shared with LB/RB
- [x] Playtest

## 14. Longer runs + New Run page (2026-11-29, released v0.1.6)
- [x] Run length: 20 (classic) / 30 / 40 waves; waves 21–40 from `long_sequence` (bosses at
      25 Juggernaut, 30 Hydra, 35 Wraith, 40 Leviathan); records kept per length (20 = old keys)
- [x] HP curve eases after wave 20 (`hp_growth_late`, `ease_from`, `ease_waves`): the first
      20 waves are unchanged, endless no longer hits a wall
- [x] Title split into a main menu and a New Run page (map, difficulty, length, mutators,
      record, Start); controller: up/down rows, left/right change, Start starts; choices saved
      (redesigned 2026-12-06: every choice visible as pills, mutator checklist with help line, summary line;
      Contest row dimmed/skipped with no rivals, Length when Last One Standing; rollback tag `pre-newrun-redesign`)
- [x] Playtest a 40-wave run: pacing feels fine (user, 2026-12-04)
- [ ] Later: late-game depth (6th quality / special tier, in-place upgrades, new bosses, mixed waves)

## 15. Bot skill levels, bench, race mode (2026-11-29, released v0.1.6)
- [x] Bots: Amateur / Proficient (the old bot) / Expert (`core/src/bot.rs`, `bot::act_as`)
- [x] Each game has its own combat random stream: a seeded run with the same moves replays
      exactly (also needed for leaderboards)
- [x] Bench: `cargo run --release --bin bench -- --skill all --len 40 --diff 0 --seeds 6`
      (all maps, parallel; table of wins / median wave / lives per skill)
- [x] Race against bots (`core/src/race.rs`): New Run → Race (vs Amateur / Proficient / Expert /
      all three). Same map, rules and gem seed; rivals build on a background thread and start
      each wave only once the player has; scoreboard in the HUD; peek at a rival's board
      (click, O, or L3); the field plays out at full speed after the player's run ends;
      standings on the summary; races save and resume
- [x] Controller: Y forges first (on a pink-ringed gem; elsewhere it jumps to one, like F), so a
      gem that could both combine and forge no longer combines by accident; while choosing, the
      cursor selects the new gem it's on so the prompts match
- [x] Playtest a race: fair rivals (user, 2026-12-04)
- [x] Expert deeper maze search (`9a9b68c`): Normal wins 47/45/26 of 48 at
      20/40/50 (was 47/39/16), seeds 7-18 92/76/32 of 96 (was 90/66/28); Mazer unchanged;
      Expert 50-wave decisions 33.1 ms mean / 151 ms max (budget 74 / 352). `docs/bench/README.md`
- [x] Later: race records (wins vs each skill)
      Notes: `Record.rivals` per skill (core/save.rs), settled contests only; the New Run page shows
      `vs Amateur 2 of 3 · Expert 1 of 4` under the record line; a won results screen adds `Beat ...`

## 10. Online leaderboards (on hold: user wants no multiplayer / online for now, 2026-12-04)
- [ ] Deterministic runs: all randomness (crits etc.) from the run's own seeded stream, plus a
      move log (placements, keeps, combines, forges, purchases, rock removals)
- [ ] Server on Cloudflare Workers + D1 (free tier): submit, verify by replaying the move log
      with facet-core, top-N queries; rate limits and a name filter
- [ ] In game: opt-in + display name (hidden random player id, no accounts), leaderboard page
      on the title screen, results queued while offline
- [ ] Boards: Daily Challenge first (today's top + your rank), then best per map / difficulty
- [ ] User sets up a free Cloudflare account and runs one login command

## 16. Watch rivals in full 3D (2026-11-30)
- [x] The 3D view can show a rival's board in place of yours (`Sim::watch`): same terrain, its
      towers, enemies, effects and sounds; your HUD and side panel stay yours
- [x] Clearly marked: blue frame, "Watching X's board" tag, bottom bar (prev / your board / next)
      that also says when your gems are waiting or lives run low; your leaks/wave calls still play
- [x] O / Shift+O, scoreboard click, Esc back; pad L3 / RB / LB, B back, left stick pans
- [x] After your run ends, Watch on the results follows a rival to the end at normal speed
- [x] Playtest on the Deck: works, frame obvious (user, 2026-12-04)

## 17. Long-game enemies (2026-11-30)
- [x] 11 models from Quaternius' "Ultimate Monsters" (CC0) via `scripts/import_ultimate.py`
      (source zip kept in the gitignored `Reference/` folder)
- [x] Waves 21-40 are all new: Slimes (split), Revenants (rise once), Ninjas (blink when struck),
      Gremlins (armored flyers), Phantoms (invisible flyers), Sporelings; bosses Mushroom King
      (Sporeling bursts per quarter HP), Elder Dragon (splits into Drakes), Warlord (rally +
      Revenants per quarter HP); Leviathan stays the finale
- [x] Elites: Dread Guardians, Hellions, Archmenders, Ironclads, Elder Shades (two traits each,
      ELITE tag, gold crown + embers); endless rotation mixes old and new
- [x] Bench: `losses by wave` histogram; Normal-40 Expert 35/48, Proficient 6/48 (was 39, 6);
      Normal-20 unchanged. Debug: `FACET3D_GALLERY=17` model line-up, `FACET3D_SKILL=expert`
- [x] Playtest a 40-wave run: blinks and revives readable (user, 2026-12-04)

## 18. Bug sweep (2026-11-30)
- [x] Amateur bot underflow (crashed races in debug, picked path-shortening spots in release)
- [x] Enemies killed by burn/poison no longer walk on and leak in the same step
- [x] Bots place anywhere legal when no spot near the path is left (rivals no longer stall)
- [x] Tower cooldowns carry the overshoot (towers fired 2-5% slower than listed); bench:
      Normal-20 E 47/48, P 37/48, A 11/48; Normal-40 E 36/48, P 8/48 (within noise)
- [x] save.json written atomically; balance.json and custom maps validated at load
- [x] Faster: pooled projectiles/flames only touched on change, Expert spending, recipe lookups

## 19. Long-game diagnosis + wave forecast (2026-11-30)
- [x] Playtest: 40-wave Normal not beaten yet (Crossroads lost on 38 Phantoms, Serpent Pass on
      24 Ninjas); race mode works well; Mender/Leviathan changes feel fine
- [x] `Mazer` bot (bench only, `--skill mazer`): plays like the user (maze first, keep the
      biggest damage number, always forge, quality and special upgrades ASAP). Normal-40: 31/48
      (Expert 36, Proficient 8): the strategy is fine
- [x] Finding: long-game losses are almost all flying waves (they skip the maze). Elder Dragon
      (30) leaks in 42/43 Mazer runs (~4 lives), Gremlins 23/33 and Phantoms 38 finish runs off
- [x] Wave forecast (`core/src/game/forecast.rs`, `src/forecast.rs`): the next 5 waves played
      against your board on a background thread (with the selected gem kept while choosing).
      Next Wave shows the verdict + what's missing (detection / flight-line reach / anti-air
      damage / armor / boss focus); Coming up rows show holds or −N lives; a warning above the
      tray for prep-able gaps or a wave that would end the run. Check vs real outcomes: no
      missed leaks in 109 waves, 7 false alarms (it doesn't count this round's kept gem)
- [x] Flight line (dashed) shows between waves whenever a flying wave is within 3 waves
- [x] Playtest: forecast liked; not too pessimistic, not too much (user, 2026-12-04)
- [ ] Next: late-game tools (6th quality, in-place special upgrades), then tune flying waves
      (Elder Dragon first) with the bench + playtest

## 20. Maze readouts, medals, achievements (2026-11-30)
- [x] HUD: path length and how many times the shortest route it is; hovering a free cell
      while placing shows Path +N (or that it would block)
- [x] Towers (tooltip + panel): road cells in range and ~seconds per enemy of the next wave
      (flight line when the next wave flies)
- [x] Side panel: damage by tower this wave / last wave (click a row to select the tower)
- [x] Medals per map × difficulty × length from the records (no mutators): bronze win,
      silver ≥ half lives, gold no lives lost; on map cards, the New Run record line and the
      Trophies page. Old records count
- [x] 24 achievements (`core/src/trophy.rs`), checked on placements, keeps, forges, wave ends;
      unlock toast; Trophies page (title menu). Record-provable ones unlock at startup.
      Never in debug runs or editor playtests. Run counters in `Game::stats` (saved with runs)
- [x] Playtest: achievement thresholds fine (user, 2026-12-04)

## 21. Achievements, Xbox-style; 8× speed (2026-12-02)
- [x] Tiers (easy / medium / hard): bronze, silver, gold badges; a pop, a chime, a rare fanfare
- [x] Notice: badge pops in, banner slides open wide enough for the whole text, rare ones glow,
      shimmer and stay longer; shown on the title screen too
- [x] 23 more achievements (47): By a Thread, Less Is More, Team Effort, One-Gem Army, Clutch,
      All In, Spirit Ward, Grand Prix, Old Favorites, lifetime counts (kills, bosses, combines,
      rocks, waves) in `Trophies::counts`, saved once a wave
- [x] 8× speed (key 4, D-pad); step cap raised to 64 a frame. Sim steps cost ~2 µs even late
      (`cargo run --release -p facet-core --example steptime`), so slowdowns are render-side
- [x] Playtest: thresholds fine (user, 2026-12-04)

## 22. Racing: rival presence, lineups, Last One Standing (2026-12-02)
- [x] Lineup of 1–5 rivals, each Amateur / Proficient / Expert / Mazer (chips on the New Run
      page; old "vs …" choice migrated). Rivals get gem names (Opal, Jasper, …) and skill colours
- [x] Presence: your place on the HUD ("2nd of 4", flashes ▲/▼ with a sound), rival notices
      (forged X, out on wave N, cleared all waves), results strip after each wave, scoreboard
      rows flash red when a board loses lives. No rival forecast (user said no)
- [x] Last One Standing (`Contest` on `Game`): on into endless past the last wave; last board
      left wins; same-wave tiebreak by time held (`stats.wave_time`), then damage
      (`stats.damage`). Achievements Last One Standing and Sole Survivor (5 Experts);
      Grand Prix is now "against five rivals"
- [x] Race (`Contest::Race`): first to clear every wave on one shared clock (`stats.clock`,
      f64 so it can't drift); +5s per life lost; no lockstep. Rivals paced per round by skill
      (`race::pace`: place/keep seconds, ±25% per round). Paused race = no building
      (`Game::hold`). HUD clock, finish notices, results show build vs wave time. Fast Lane
      achievement. `cargo run --release -p facet-core --example racetime -- 20` times the bots:
      Normal 20 ≈ Expert 16:08, Mazer 18:08, Proficient 23:37 (7/8), Amateur DNF
- [x] Fix (playtest): in a Race your building runs at 1× whatever the speed setting (8× had
      burned the shared clock 8× faster while you placed gems in real time; bots blew past)
- [x] Fix: controller X acts on the rock/tower under the cursor, like Y (a selection left
      from an earlier round removed a different rock)
- [x] Fix: a gem with two ready recipes, or a recipe and a combine, opens a "What will you
      make?" menu on Y / F (was: always the first recipe; combine unreachable on a controller)
- [x] Playtest: bots' build pace fair (a bit more testing to come) (user, 2026-12-04). Ghost race dropped
      (not needed); Versus on hold with all multiplayer

## 23. Gold sinks for long runs (2026-12-02)
User: gold piles up in the second half (quality maxed ~wave 16, specials cap at Lv 3), so
there's no tradeoff. Measured (`cargo run --release -p facet-core --example gold -- all mazer 40`):
Mazer banked ~1,500 by wave 40; income 450–600/wave in the 30s.
- [x] Refine: a gem from an earlier round goes up one quality in place (`refine_costs`
      60/150/350/800). X / L / side panel upgrade whatever's selected (`Game::upgrade`)
- [x] Mastery: specials Lv 4 and 5 (800 → ×1.5, 1,500 → ×1.33; each dearer, adding less)
- [x] Bots spend on both. Expert now ranks special levels by gain per gold (ranking by tower
      value alone saved for Mastery and starved cheaper levels: 36 → 26 wins; now 36/48 again,
      median 13.8 lives). Mazer 32/48, Proficient 10/48. Bank at wave 40 now ~400
- [x] Achievements Polished (refine a gem) and Master Craftsman (a special at Lv 5)
- [x] Recut: a gem from an earlier round goes one quality down (25 gold), because at top gem
      quality Rough is 0% and Cut 20%, so Frostfire, Venom Spire and Sky Lance became
      unreachable. `Game::recut_paths` finds recipes a recut away: shown in the panel's
      Recipes, a "Recut for X" card above the tray (Y goes there, Y again recuts), Shift+L,
      controller X on a gem asks Refine or Recut. Mazer recuts for recipes (32/48 unchanged);
      the Expert doesn't (it cost it 36 → 33). Achievement Against the Grain
- [x] Emergency powers (`core/src/game/powers.rs`): Starfall (auto-aimed at the thickest
      crowd nearest the gate, 3× the wave's HP through armor/shields), Frost (all ½ speed 6s),
      Revealing Light (rest of wave), Skyhook (flyers ½ speed, ×2 damage 8s, incl. arrivals).
      Once per wave each; `power_costs` base + per_wave × wave (20+5w, 15+4w, 10+3w, 15+4w).
      Bar at the bottom during waves, keys 5–8, controller Y during a wave opens a menu (Y no
      longer cycles targeting mid-wave). Forecast advice names the matching power. Full
      Arsenal achievement. `cargo run --release -p facet-core --example powers -- expert`
- [x] Bots: Expert/Mazer use powers only when ≥3 lives are about to go (enemies past 85% with
      most HP left). Tuning: first prices (40+12w…) plus a gold reserve sank Expert to 16/48
      and Mazer to 10/48 (gold held back starves upgrades); eager use without a reserve
      still cost Mazer ~9 wins. Now Normal 40: Expert 39/48 (was 36), Mazer 29/48 (was 32)
- [x] Balance check vs v0.1.9, all bots × Normal/Hard/Nightmare × 20/30/40 (8 maps × 6 seeds).
      Found and fixed: Recut suggestions now only when the special beats the gems given up
      (`recut_worth_it`; Mazer had lost 6 on Normal 30 recutting for weak early specials);
      Mazer refines only spare gold (keeps up with special levels); bots save Starfall for
      crowds (it only dents bosses) and hold powers until quality is maxed unless a boss would
      end the run (Nightmare early gold). Old v0.1.9 mid-wave saves had no `powers_used`, so a
      power could be cast repeatedly: fixed (`examples/loadold.rs`). Result vs v0.1.9: equal or
      better everywhere (Expert Hard 30 16→22, Normal 40 36→39; Mazer Normal 40 31→35) except
      Mazer Nightmare 20 10→8 (noise). Amateur/Proficient unchanged. Hard 40 and Nightmare
      30/40 stay nearly unwinnable for every bot, as before
- [x] Best Race time per record (`Record::best_race`: time incl. lives penalty + build time),
      shown on the results screen ("New Best Race Time!") and the New Run record line. First
      user race (20 waves, vs Amateur/Mazer/Proficient/Expert): won, pacing felt better; time
      not kept (before this). Tests can no longer write the real save (`save::path` is None
      under `cfg(test)`)
- [x] Controller remap (user: Y asked too much and misfired; camera took many buttons):
      X = a menu of everything for the tower/rock under the cursor (`ui::all_options`; the
      highlight starts on a constructive choice or Cancel, never Recut/remove/retarget);
      Y = powers in a wave, else go to the next ready recipe / useful recut / affordable
      upgrade (`ui::attention_spots`, cursor only); LT/RT speed; D-pad ↓ pause, ←/→ rivals;
      right stick turns + zooms with tilt following zoom; R3 top-down toggle; L3 rivals.
      No single press spends gold or ends a round. Hints, tips, help text updated
- [x] Playtest: powers help a little; the user rarely needs them but likes them as a
      gold sink. Keep as is (user, 2026-12-04)

## 24. Steam Deck handheld layout (2026-12-03)
User played handheld: playable, but the side panel only half fit (scrolling needed the
touchscreen), and the UI looked small / soft even at 130%. PC layout must stay as is.
- [x] Settings → Layout: Auto (handheld on Deck / gamescope) / Desktop / Handheld (`ui::handheld`)
- [x] Handheld side panel: two pages, Tower (selected, recipes) and Run (gem quality, waves,
      damage), tabs + D-pad ←/→ (L3 still watches rivals); page follows selection / wave start;
      compact "Part of" line, 3 upcoming waves, 4 damage rows; bottom block is a hint line only
- [x] Panel 316 pt wide in handheld; Interface size 145% there (game only; menus cap at 130%,
      `ui::zoom`); one-button speed control; power bar wraps; recipe book uses the full screen
- [x] Settings shows the drawing resolution on handheld (blur check: should be 1280×800)
- [x] `FACET3D_DECK=1` imitates the Deck on the desktop; `FACET3D_SELECT`, `FACET3D_SETTINGS`
- [x] Playtest on the Deck (2026-12-04, 20-wave run): pages switch when expected, layout liked,
      145% big enough, no blur (resolution line not checked)

## 25. Effects pass: shots and gems (2026-12-04)
User asked for visual improvements; agreed to start with shots (barely visible from the
default camera) and gems (bloom flattened them into bright discs).
- [x] Shots about twice the size with an additive halo, trails for every style (cap 160),
      muzzle flash per shot (`Event::Shot { src }`), hits per style: embers, ice shards, a
      poison cloud, sparks; lightning as a thick bolt (`BoltGizmos`, 7 px) with a white core
- [x] Gems: lower self-glow (dimmer still for bright colors), less sky reflection, tilted to
      show crown facets, ~15% bigger; glints (`view::glints`, more often at higher quality,
      off on Low); Radiant gets a halo ring; specials' crystals glow less
- [x] Additive glows dimmed for bright colors (white Diamond flashes washed out)
- [x] Playtest of shots and gems (user, 2026-12-05: looks good)
- [x] Status on enemies: a frost ring at the feet while slowed (fades in/out), frost motes
      falling, poison bubbles rising, shredded armour flaking off (cap 36 particles a frame)
- [x] Boss death: flash, pillar, two rings, embers and a shower of gold coins; ordinary
      kills toss 3 coins (cap 24 kills' worth a frame)
- [x] Forge: flare, sparks spiralling up, taller pillar, two rings; combines get a flare
- [x] Playtest round 2, on the Deck too (frame rate in busy late waves) (v0.1.16)
- [ ] Playtest the v0.1.16 bot races (Amateur, Proficient, Expert at 20 and 40 waves)

## Done
- [x] M1–M3: core loop, recipes/specials, bosses, difficulties, endless, synth audio, records (2D)
- [x] Maps + art pass (5 maps)
- [x] 3D: Bevy prototype → full port (egui UI, title, panel, recipe book, overlays)
- [x] Camera reset / top-down views; fixed road + live path dots; steady health bars
- [x] CC0 creature models (Quaternius), Kenney SFX, Junkala music with crossfades, effects pass
- [x] New, calmer soundtrack (Settings → Soundtrack, Classic kept): editor, final-wave and late-wave
      music, victory/defeat stings and results loops
- [x] Crossroads 4th checkpoint; smoothed roads and path dots

## Notes
- Map editor: Title → Map Editor. Custom maps save to ~/.local/share/facet/maps.json (backup .bak) and are excluded from the daily rotation. Built-in maps are only editable when run from the project folder (data/maps.json exists in cwd); otherwise they can be saved as a renamed copy. Playtests don't record.
- Adding built-in maps changes which map the daily picks (pool size) – avoid mid-day.
- Item 2 content: Shades (invisible; Amethyst/Obsidian Eye/All-Seeing Eye detect, towers see within 1.6), Menders (heal), Guardians (shield), Imps (sprint), Broodmothers (split), Warded (immune). Specials: Ember Crown (burn), Glacier Arc (chain slow), Gilded Idol (bounty); ascended: Inferno, Tempest, Philosopher's Stone, All-Seeing Eye. Mutator records are keyed separately; daily = 'Daily YYYY-MM-DD'.
- Debug runs (any FACET3D_* env var) never write records.
- Playtest feedback so far: Coil Normal lost at wave 20 (Hydra); synth audio replaced; likes 3D.
- Crossroads got easier after the extra checkpoint (bot 6/6 on Normal) – watch in playtests.
- Bot ladder (v0.1.16, docs/bench/gen1-phase1.2): Proficient spot coverage weight 0.15 -> 0.0. Wins /48 at 20/40/50: Amateur 24/5/2, Proficient 37/8/1, Expert 47/45/26, Mazer 48/35/6; seeds 7-18 /96 at 20/40: Amateur 52/3, Proficient 79/29, Expert 92/76, Mazer 95/49.

## 26. Music less repetitive (2026-12-05)
User: the openings of the build and wave tracks repeat every phase (worse at 4x/8x, where a
wave lasts seconds).
- [x] In a run, each track carries on where it left off last time (`Audio::left_off`); its
      first play in a session starts somewhere in its first three quarters. Title, editor
      and results music still start from the top
- [x] Ogg decoding switched to Symphonia (`symphonia-vorbis`): lewton can't seek. A track
      that starts partway plays its first pass on its own, then loops from the top
- [x] Playtest (user, 2026-12-06): resuming works, but in 0.1.14 the title music was silent
      and build music cut out after its first pass. Bevy's looping buffers the track, and
      with Symphonia that buffer plays nothing (rodio 0.22). Fixed with our own looping source
      (`audio::Music`: a fresh decoder at the end, seekable); tests check that every file
      decodes fully and that a loop still has sound
- [x] Playtest the fix (v0.1.16)
- v0.1.16: audit fixes (12 of 29; status in AUDIT.md), endless Last One Standing, 50-wave runs, bot changes, New Run redesign, Expert maze spot, Proficient coverage weight 0.0, race records per rival.

## 27. Readable board, first minutes, late-game specials (2026-12-11)
- [x] Towers stand out from rocks: pedestals tinted with the tower's color, a soft glow on the
      ground around them, gems about a quarter larger
- [x] Preset views fit the board to the view left of the side panel (ultrawide too) and
      reframe on resize unless the camera was moved
- [x] Settings → Interface size → Auto (default): grows with the window's height up to 150%
- [x] No forecast alarm on an empty board or in the first two build rounds; the panel explains
      the forecast instead
- [x] Four more first-game tips: forecast, emergency powers, upgrading specials, targeting
- [x] New specials: Wayfinder (+5% per road cell in range), Bloodstone (+1% per kill, up to
      +150%), Skyreaver (ascended anti-air); bench in docs/bench/v0.1.17
- [x] A paused Race blocks every gold spend, not only placing and keeping
- [ ] Playtest v0.1.17: board readability (gems vs rocks, framing on the ultrawide and the
      Deck), Auto interface size, the new tips, and the three new specials
- v0.1.17: readable board, Auto interface size, gentler first minutes, three new specials.

## 28. Light and world (2026-12-26)
Part 1 of 5 of the new look (then special towers, gems and effects, enemies, sound).
- [x] Side light, painted ground, new rocks, trees and cliffs, natural lakes, soft mist, hills and
      woods all round (design and timings in docs/superpowers/specs)
- [ ] Playtest on the PC (ultrawide) and the Deck; time the Deck with `FACET3D_FRAMES=1`

## 29. The rest of the new look and sound (2026-12-26)
Parts 2 to 5 (designs in docs/superpowers/specs).
- [x] Special towers with models and movement of their own
- [x] Gems cut as gems, a shot and hit for each tower, bigger moments
- [x] Repainted enemies, elites that show what they are, states drawn on the body
- [x] Every sound effect a recording, surroundings for each kind of map, a Surroundings slider,
      classic tracks at one loudness
- [ ] Playtest v0.3.0 on the PC and the Deck: enemies in motion, sound over a long run, frame rate in
      late waves
- v0.3.0: new look and sound.

## 30. Clearer menus (2026-12-26)
Pick a mode first, then only its settings (design in docs/superpowers/specs/2026-12-26-menus-design.md).
- [x] Title down to Play, Trophies, Create, Settings, How to Play and Quit
- [x] Play: a card per mode with what it is and where you stand; Start Here for a new player
- [x] Solo and Versus each remember map, difficulty, length and options; old saves carry over
- [x] Draft, mutators and seed under More Options, explained, with what is on always shown
- [x] A test walks every page with the controller at the Deck's largest menu size
- [x] Only a save loaded by the game can be written (a client test had overwritten the real one)
- [ ] Playtest on the PC and the Deck
- v0.3.1: clearer menus.

## 31. Orchestral soundtrack (2026-12-26)
Design in docs/superpowers/specs/2026-12-26-orchestral-music-design.md.
- [x] Scores for all 16 tracks, one melody through all of them, performed by CC0 recordings of real instruments
- [x] Checks on paper and on the result: bars, reach, clashes, tuning, timing, loudness, seams, tune over the rest
- [x] The soundtrack before it is Classic now; the oldest one (Junkala) is gone
- [ ] Listen through all 16 in the game, on headphones and on the Deck's speakers
- v0.3.2: orchestral soundtrack.

## 32. Night experiments (2026-12-27)
Things tried while the user slept. Each is its own commit, so any can be dropped.
- [x] Two new maps with looks, weather, music and surroundings of their own: Red Canyon (desert) and
      Four Chambers (a cave with glowing crystals). They join the daily rotation on 1 January 2027 and
      count for the achievements about every map
- [x] Bestiary (Trophies page and pause menu): all 33 enemies with pictures, what they do, what works
      against them and how many you've defeated; unknown until met (old records count). A card
      introduces each new enemy before its first wave, the Next Wave panel shows its picture, and one
      achievement is for defeating every kind. Pictures: `scripts/portraits.py`
- [x] Boss Rush, a mode of its own under Play: eight rounds to build with 350 extra gold, then the
      seven bosses with two rounds before each. Balance with bots (15 to 16 games each): Normal is won
      by Amateur 12/15 and by all others 15/15; Hard by Proficient 8/15, Mazer 11/15, Expert 12/15;
      Nightmare by one game in 60. Numbers under `rush` in `data/balance.json`. Two achievements
- [x] Time-lapse of your maze on the results screen: the board round by round with the path's length
      as a chart, also for resumed runs. Not for puzzles and expeditions
- [x] High Stakes, a seventh mutator: gamble one new gem a round, which gains a quality or cracks into
      a rock; enemies have 15% more HP. Bots use it too. 60 bot games each, without and with it: Normal
      Amateur 29 and 28, Proficient 47 and 54, Mazer 60 and 60; Hard 8 and 4, 21 and 27, 47 and 43. Not
      in the Daily Challenge, so its days stay as they were
- [x] Fixed: challenge codes and replays didn't know the two new maps
- [ ] Playtest on the PC and the Deck: the new music and sounds by ear, speed of the new maps on the Deck
- v0.4.0: Boss Rush, two maps, Bestiary, maze time-lapse, High Stakes.

## 33. Second night (2026-12-27, released as v0.5.0 on 2026-12-28)
- [x] Maze planner (`src/plan.rs`): sketch a maze, see its path length, build along the outlines. One
      plan per map, in the save. The results screen can keep the finished maze as the plan
- [x] Longest Mazes on the Trophies page: the longest path built on each map, with its picture, usable
      as a plan. Counts from now on; a maze has to hold for a whole wave
- [x] Random clumsy games as a test (2,500 played without a fault), and a check on replay codes: one
      with an impossible gamble could have crashed the game
- [x] A test that a controller reaches every button on every page over a run
- [x] Maze Trials (`core/src/game/trial.rs`, `src/trials.rs`): build the longest path from a few rocks.
      One a day and twelve standing ones, medals, three achievements (61 now)
- [x] Boss Rush on Nightmare: 20% less enemy health (`rush.health`). Bots on the same 24 games: Expert
      3 to 7 wins, Mazer 0 but mostly out on bosses 5 to 7 instead of 5 (Hard: Expert 23, Mazer 16)
