# Facet roadmap

Updated 2026-12-24. Checked items are implemented. Unchecked items are follow-up playtests and proposals.

## Shipped

### v0.2.0

#### Release checks

- [x] Preserve Expedition and Daily records across restarts, including recovery of entries previously filed under Crossroads. Test two successive reloads and legacy difficulty records.
- [x] Resume a four-rival v0.1.19 save on wave 7 with three placements, 20 lives and 22 gold. Use the published Linux package and isolated test files.
- [x] Separate New Run buttons and controller hints at large UI scales. Add LB and RB navigation to Expedition reports and test wraparound after each possible final map.
- [x] Check Blitz across all eight maps and four bot skills using gem seed 5 and bot seed 9. Normal, Hard and Nightmare cleared 30, 22 and 17 of 32 attempts respectively.
- [x] Compare Expedition shop strategies on seeds 34–45 with Amateur and Proficient, alternating all-normal and all-elite routes by seed. Prioritizing training produced 15/24 clears and sharpening produced 11/24. Each strategy then attempted healing. Keep current prices pending broader playtesting.

#### Expedition framework and economy

- [x] Add a solo journey across four seeded maps with five waves each, Blitz starting resources and escalating health. Branch between normal and elite battles. Finish at the Hydra, whose escape ends the run.
- [x] Carry lives and gold to each fresh board. Award 20 gold for a normal clear or 85 for an elite clear with 45% more enemy health. Offer healing, training and sharpening on shop routes and before the boss.
- [x] Offer three distinct, unowned relics after each of the first three battles. Include Jeweler’s Lens, Philosopher’s Purse, Frozen Heart, Twin Prism, Dragon’s Eye, Stonebreaker and Blood Diamond. Keep these effects out of all other modes.
- [x] Preserve the board, offers, route, inventory and purchases on resume. Track clears, lives and waves separately. Exclude assisted runs from standard medals, achievements, challenges and ghosts.
- [x] Run both paths on seed 9427 with Expert, reloading during each fight and between maps. Check the shop and reload a saved shop visit in the 1280×800 desktop Deck preview.
- [x] Sample 48 bot runs on seeds 10–21, taking the first offered relic, buying training and then healing if affordable. Amateur cleared 10/12 normal and 5/12 elite routes. Proficient cleared 12/12 normal and 10/12 elite routes. Of 40 runs reaching the Hydra, 37 won.

#### Expedition stage 3

- [x] Preview seven seeded wave 3 enemy pairs across the route map. Add the Juggernaut’s armor break and charge, Hydra broods and frenzy, phase warnings and live boss stats.
- [x] Score waves, clean waves, elite wins, power-free battles, full clears and lives remaining. Save a separate high score. Preserve earlier suspended runs under their original unscored rules.
- [x] Add Journey, Score and map tabs on victory and defeat. Track wave history, relics, shop purchases, kills, damage, powers and top tower for each board.
- [x] Check boss transitions across saves, simultaneous thresholds, score accounting, pack previews and legacy saves. Inspect the route, fights, rewards, shop, resume and results at 1280×800 in the desktop Deck preview. Check the last shop and score breakdown at 145% scale.
- [x] Repeat the 48 earlier bot runs with the new encounters. Amateur cleared 7/12 normal and 5/12 elite routes. Proficient cleared 12/12 normal and 11/12 elite routes. Of 41 runs reaching the Hydra, 35 won.
- [x] Alternate normal and elite choices on seeds 22–33 with the same purchase and relic strategy. Amateur cleared 5/12 starting normal and 7/12 starting elite. Proficient cleared 10/12 and 11/12 respectively. Of 41 runs reaching the Hydra, 33 won.
- [ ] Play on a physical Deck. Check readability, controller navigation, first-battle difficulty, relic value, shop prices and duration. Compare more seeds and player strategies before adjusting balance.

#### Puzzles and replays

- [x] Add eight one-wave puzzles with a preset route, two towers, three rocks, a fixed hand, a limited budget and a no-leak objective. Retry instantly and track the most gold left on a clear.
- [x] Rotate the weekly puzzle each Monday at 00:00 UTC. Include an editor with playtesting, P1 import and export. Check map, wave, budget, hand, tier, route and placement space. Verify a leak-free solution for each built-in scenario in tests.
- [x] Record the F1 setup and fixed-tick decisions in R1 replays. Keep local personal bests by map and mode. Watch the player’s board or challenge a ghost with the original seed, rules and rival lineup. Share a run from results or the replay library.
- [x] Add per-wave lives, damage and spending charts to results. Show each surviving tower’s kills, damage share and DPS averaged across all combat time.
- [x] Check that a resumed Draft Blitz recording matches every split and that invalid decisions stop playback. Verify one-click Retry and separation from suspended runs.
- [x] Inspect the 1280×800 desktop Deck preview, including the editor at 145%, puzzle hand, retry, results, replay library, playback and ghost challenge. Verify a sample 106-decision Draft Blitz replay across all ten waves.
- [ ] Playtest with a physical Deck. Check clipboard sharing between Linux and Windows, controller navigation and difficulty across a full eight-week rotation.

#### Draft and recipe tracking

- [x] Add optional Draft to New Run for all lengths, solo and rivals. Each valid placement commits one of three gems. Preserve standard placement and keep records separate.
- [x] Share deterministic offers by wave and slot. Quality levels affect tiers on each board. Give all four bot styles their own choices and allow extra decision time in Race.
- [x] Pin or unpin a recipe in the book. Show exact tiers, provisional and kept ingredients, missing pieces and matching cells. Highlight Draft offers that advance a pin, complete a recipe or enable a combine.
- [x] Save the seed, highlighted choice and pin. Check invalid moves, duplicate ingredients, reloading between picks and different bot decisions.

#### Shared challenges

- [x] Accept a number or a versioned F1 challenge from a keyboard, clipboard or controller keypad. Reject invalid combinations before changing setup. Support Same Seed and New Seed on results.
- [x] Include built-in map, difficulty, length, Draft, mutators, contest and rival skills in a code. Custom maps use a number with a matching local map. Leave daily challenges independent.
- [x] Check the sample `F1-9427-0-0-10-0-1-0-1234` on Crossroads. Normal Blitz, Draft, Showdown and one of each bot. Confirm the same offers after different choices.

#### Last One Standing

- [x] Increase HP and speed in five-wave steps starting at wave 25. Add rotating escorts, keep flying waves airborne and show upcoming increases. Existing saved runs keep the prior survival rules.
- [x] Compare Normal bot runs on seed 9 with and without escalation. Waves cleared changed from 56 to 47 on The Crucible and 52 to 47 on The Coil for Expert. Mazer stayed at 24 on Hourglass and 27 on Crossroads. Overall balance needs a larger sample.
- [ ] Playtest Draft on a physical Deck, including switching pins and entering a challenge. Compare Race decision time and late survival across additional seeds and difficulties.

#### Competitive scoring

- [x] Separate clearing the map from winning the match. A solo clear earns Victory. Against rivals show Awaiting Results, then Victory for outright first, a placement for other finishers or Defeated on elimination. Equal scores share a place, so two firsts are followed by third.
- [x] Rank Showdown by waves cleared among surviving boards, lives remaining, fewest emergency powers and shortest combat time. Count fixed simulation ticks. Exclude building and fast-forward speed.
- [x] Keep Race on build time plus simulated combat plus five seconds per life lost. Keep Last One Standing on survival. Rank eliminated boards by waves cleared, time survived on the last wave, then effective damage. A finite match with no finisher awards no victory.
- [x] Show the deciding numbers on the results screen. Use the same placements for the HUD, standings, match wins and competitive achievements. Wait for settlement before playing a victory cue or offering Endless.
- [x] Preserve personal clears, medals, personal bests and existing achievements. Track match wins, podium finishes and results against each opponent by contest, map, difficulty, length and mutators. A second-place finish in a field of five beats three opponents. A tie beats neither tied board.
- [x] Keep old whole-field records separate. They lack the placements needed to reconstruct head-to-head results. Exclude optional Endless continuations from new match counts.
- [x] Show match awards for the longest final path (Master Architect), effective damage (Demolition Expert), specials forged (Master Jeweler), fewest gold spent by a finisher (Efficiency Expert), a clean clear (Flawless Defense) and a clear without powers (Unassisted). Awards never change standings. Skip efficiency when older saves lack spending history.

#### Blitz

- [x] Offer Blitz · 10 alongside Classic · 20 and the longer runs. Keep Classic as the default and Last One Standing endless.
- [x] Give every board 40 extra starting gold, one gem quality level and half-price quality upgrades rounded up. Make early recipes more accessible while leaving Classic unchanged.
- [x] Use ten waves with a faster HP and armor curve, flyers on 4 and 8, Juggernaut on 5 and Hydra on 10. Continue into the endless rotation after a clear.
- [x] Support solo, Showdown and Race. Keep Blitz medals and records separate. Require at least 20 waves for Less Is More, since a tenth-wave finish naturally has at most ten kept towers.

#### Verification and release

- [x] Exercise placement, ties, duplicate bot skills, saves, combat timing and Endless continuation in automated tests. Run `cargo test --workspace --release --locked`.
- [x] Inspect 1280×800 desktop previews with controller navigation, including second place at 115% and 145%, a tied first, Race results, solo Blitz, New Run and medals.
- [x] Run `cargo run --release -p facet-core --example racetime -- 10` on all eight built-in maps. One Normal seed produced 30 clears in 32 bot runs. Estimated mean durations with 2× combat, 1× building and no score penalties were 8m53s Amateur, 7m03s Proficient, 5m19s Expert and 4m54s Mazer. These estimates exclude device performance and player decision time.
- [ ] Playtest on a physical Deck. Target roughly 5–10 minutes for Blitz. Check early recipe availability, boss difficulty, readability and score clarity with four rivals. Compare additional seeds before final tuning.
- [x] Review the balance samples and bundle the scoring, Blitz, Draft, puzzle, replay and Expedition milestones in v0.2.0.

### v0.1.19 · 26a84b0

- [x] Keep craftable specials visible while choosing gems.
- [x] Add 16× and 32× fast-forward, with keyboard and controller controls.
- [x] Keep Race clocks consistent across speeds and delayed bot placement. Show building, combat, life penalties and total time for each racer.

### v0.1.18 · cb83c19

- [x] Reduce wave-end stalls during autosaves and rival planning. Cache repeated tower work.
- [x] Retain rival standings on the main handheld display. Default to 115% UI on Deck and respect manual scaling.
- [x] Improve forecasts, leak feedback, power behavior and effective damage reporting. Add options for shake and effects and refine audio feedback.

## Next proposals

### Further experiments

- [ ] Economy Challenge rewards the least gold spent on a successful clear.
- [ ] Boss Rush starts with a built defense and generous budget. Use short intermissions and bosses that disable towers, split, summon support, switch between air and ground or change resistances.
- [ ] Sabotage lets players spend gold to send threats or modifiers to rivals. Prototype bot counterplay and fairness before expanding it.
- [ ] Evaluate online leaderboards once shared seeds and versioned replays can verify results.

Design references from the planning discussion include [Emberward](https://store.steampowered.com/app/2459550/Emberward/), [Legion TD 2 weekly challenges](https://beta.legiontd2.com/updates/v602-weekly-challenges/) and [Bloons TD 6](https://store.steampowered.com/news/app/960090/view/3182364860287356522).
