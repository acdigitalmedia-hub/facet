#!/bin/bash
# T2 baseline: clean release build, then benches sequentially; raw outputs to docs/bench/gen1-baseline/
set -e
cd "/home/austin/Downloads/Projects/Gem TD"
OUT=docs/bench/gen1-baseline
mkdir -p "$OUT"
git rev-parse HEAD > "$OUT/commit.txt"
cargo clean --release -p facet-core 2>&1 | tail -2
cargo build --release 2>&1 | tail -3
cargo build --release -p facet-core --bin bench 2>&1 | tail -2
BIN=target/release/bench
runs=(
 "all6-len20|--skill amateur,proficient,expert,mazer --len 20 --diff 0 --maps all --seeds 6"
 "all6-len40|--skill amateur,proficient,expert,mazer --len 40 --diff 0 --maps all --seeds 6"
 "all6-len50|--skill amateur,proficient,expert,mazer --len 50 --diff 0 --maps all --seeds 6"
 "conf12-len20|--skill expert,mazer --seed-from 7 --seeds 12 --len 20 --diff 0 --maps all"
 "conf12-len40|--skill expert,mazer --seed-from 7 --seeds 12 --len 40 --diff 0 --maps all"
 "conf12-len50|--skill expert,mazer --seed-from 7 --seeds 12 --len 50 --diff 0 --maps all"
 "expert6-len20|--skill expert --len 20 --diff 0 --maps all --seeds 6"
 "expert6-len20-repeat|--skill expert --len 20 --diff 0 --maps all --seeds 6"
)
n=0
for r in "${runs[@]}"; do
  n=$((n+1)); name="${r%%|*}"; args="${r#*|}"
  echo "PROGRESS: runs $n/${#runs[@]}"
  echo "\$ bench $args" > "$OUT/$name.txt"
  s=$(date +%s)
  $BIN $args >> "$OUT/$name.txt" 2> >(tee "$OUT/$name.stderr" | grep --line-buffered PROGRESS >&2)
  echo "wall_s: $(( $(date +%s) - s ))" >> "$OUT/$name.txt"
  tail -1 "$OUT/$name.txt"
done
echo "PROGRESS: runs done"
