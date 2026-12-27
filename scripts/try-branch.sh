#!/usr/bin/env bash
# Plays the version in this folder with a copy of your save, so trying a branch can't change the
# real one. The copy is made the first time and kept after that; --fresh makes a new one.
#   bash scripts/try-branch.sh [--fresh]
set -euo pipefail
cd "$(dirname "$0")/.."
real="${XDG_DATA_HOME:-$HOME/.local/share}/facet"
try="${XDG_DATA_HOME:-$HOME/.local/share}/facet-try"
export CARGO_TARGET_DIR="$PWD/target/try"
if [ "${1:-}" = --fresh ]; then rm -rf "$try/facet"; fi
if [ ! -d "$try/facet" ]; then
    mkdir -p "$try/facet"
    [ -d "$real" ] && cp -r "$real/." "$try/facet/"
fi
cargo build --release --locked
echo "Playing $(git branch --show-current) with the copy of your save in $try"
XDG_DATA_HOME="$try" exec "$CARGO_TARGET_DIR/release/facet"
