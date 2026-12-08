bots.c1 (partner): bot improvements, core/src/bot.rs only.
- Amateur: buys luck at 1.5x price (was 2x, 70% chance), spare gold sometimes upgrades special/refines, placement noise 12->6, notices recipes 0.7 (was 0.5), combine 0.8 (was 0.65).
- Amateur/Proficient: forge from old gems keeps choosing (race rival stalled in Choose otherwise; test race_rivals_go_at_their_own_pace failed with 0.7).
- Proficient: proficient_spot = path gain + 0.15 * tower coverage (was pure longest_spot).
- Expert/Mazer unchanged (maze knobs FW, TOP, tower weights, candidate window tried: no change beyond noise at 112 games).
- Test bots_never_block_and_replay_the_same added.
Bench (Normal, 8 maps x 6 seeds), wins: len20 A 11->24, P 37->45, E 47, M 48; len40 A 0->5, P 8->7 (median 22->27), E 39, M 35; len50 E 16.
Bench scripts/results kept in .run/bots (untracked).
