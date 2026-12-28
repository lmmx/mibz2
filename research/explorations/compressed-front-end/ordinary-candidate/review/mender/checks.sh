cd /home/user/mibz2/target/cfe-text/tree; export CARGO_TARGET_DIR=/home/user/mibz2/target/cfe-text/b/chk
sum() { grep -E "^(warning|error)" -A6 | head -${1:-14}; }
echo "== clippy"; nice cargo clippy --offline --lib --tests -j 3 2>&1 | sum
echo "== none"; nice cargo check --offline --lib --tests --no-default-features -j 3 2>&1 | sum
for f in out-scratch-flat,par-fused front-ranks,out-scratch-flat scan-oracle ideal-mtf mtf-fold settled-ranks split-flatq pooled-division trace phase-counters; do echo "== $f"; nice cargo check --offline --lib --features $f -j 3 2>&1 | sum; done
echo "== mtf-fold tests"; nice cargo check --offline --lib --tests --features mtf-fold,settled-ranks,split-flatq -j 3 2>&1 | sum
echo ended
