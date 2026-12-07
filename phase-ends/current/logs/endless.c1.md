endless.c1: Last One Standing endless by default (partner, developer-approved).
- Game::set_contest (core/src/game.rs): LS sets endless=true; src/main.rs start() uses it. No Victory in LS.
- Old saves: rivals.rs Victory->continue_endless path kept.
- race.rs Status.won = Victory || (endless && wave>=length); News::Finished on new.won&&!old.won&&wave==length.
- run_length() = default 20 when LS+rivals picked; ui length row replaced by static "Endless" row (slot kept).
- Record key: normal key + " · Last One Standing" (ui::contest_key), used by run_key and New Run page.
- Trophy: unchanged; race_won already fires when all rivals out and player first.
- Test last_standing_has_no_victory. build 0 warnings; cargo test --workspace all pass.
