#!/bin/bash
# the unit tests that match, of the tree
cd /home/user/mibz2/target/cfe-text/tree
CARGO_TARGET_DIR=/home/user/mibz2/target/cfe-text/b/t nice cargo test --offline --lib --release -- "$@" 2>&1 | grep -v "^    \[\|\.\.\. ok$"
