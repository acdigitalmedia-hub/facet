# waves50.c1
50-wave run: balance.json `waves.late_sequence` (waves 41-50, lists of {kind,count}), `lengths` + 50.
data.rs: MixPart, late_kinds, mix_for_wave, kind_for_wave saturating (no underflow), load check includes late.
game.rs: wave_info sums parts; spawn deals kinds in turn; kind_info_n takes the part's count.
forecast.rs: air gap by wave_info(w).air. trophy/save/menus/bench/HOW_WE_WORK text.
Bench 20/30/40 (diff 0, 6 seeds, all skills) output identical before/after (bot timing line excluded).
50-wave expert 16/48, proficient 1/48, amateur 0/48; 40-wave expert 39/48, proficient 8/48.
Tests: 11 facet + 31 facet-core pass; release build 0 warnings.
