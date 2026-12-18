set -eu
cargo build --offline --locked --lib --release --jobs 1 --target-dir target/vanilla
python3 - <<'PY'
import sys
sys.path.insert(0,'research/composition-probes/simd-cert-adaptive-two-lane-entropy')
from pathlib import Path
import make_corpora as mc
mc.CORPUS_DIR=Path("target/fixtures")
mc.CORPUS_DIR.mkdir(exist_ok=True)
mc.ensure_wikidata(Path("target/vanilla/release/libmibz2.rlib").resolve())
PY
cargo run -q --offline --locked --release --example ab --jobs 1 --target-dir target/vanilla -- gen target/fixtures 4
sha256sum target/fixtures/*.bz2
