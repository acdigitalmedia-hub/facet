#!/bin/bash
set -e
cd "/home/austin/Downloads/Projects/Gem TD"
cargo clean --release -p facet-core && cargo build --release && cargo build --release -p facet-core --bin bench
O=docs/bench/gen1-phase1.2; mkdir -p $O; git rev-parse HEAD > $O/commit.txt
run(){ f=$1; shift; s=$(date +%s); { echo "args: $*"; target/release/bench "$@" | tr '\r' '\n' | grep -v '^[0-9]*/[0-9]*$'; echo "wall_s: $(( $(date +%s)-s ))"; } > $O/$f.txt; echo "PROGRESS: runs $((++n))/5"; }
n=0
for L in 20 40 50; do run all6-len$L --skill amateur,proficient,expert,mazer --len $L --diff 0 --maps all --seeds 6; done
for L in 20 40; do run conf12-len$L --skill amateur,proficient,expert,mazer --seed-from 7 --seeds 12 --len $L --diff 0 --maps all; done
