#!/usr/bin/env bash
set -euo pipefail
for flags in '--no-default-features' '--no-default-features --features out-scratch-flat' '--no-default-features --features front-ranks' ''; do
    for arm in fr fj1; do
        echo "$arm $flags"
        # Intentional word splitting, the flag sets are fixed here.
        (cd "$W/src-$arm-compatible" && CARGO_TARGET_DIR="$W/check-min-$arm" cargo check -j1 --offline --locked $flags)
    done
done
