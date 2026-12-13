#!/usr/bin/env bash
# Full untimed census and exact price reconstruction from trusted inputs.
set -euo pipefail
P=research/composition-probes/prefix-cursor-debt
D=target/prefix-cursor-debt
mkdir -p "$D"
echo '82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  corpora/wikidata.bz2' | sha256sum -c -
python3 -B "$P/instrument.py"
python3 -c 'import bz2,pathlib; pathlib.Path("target/prefix-cursor-debt/raw").write_bytes(bz2.decompress(pathlib.Path("corpora/wikidata.bz2").read_bytes()))'
METER_FILE=$(mktemp "$D/attempt.XXXXXXXX")
export METER_FILE
"$D/driver" S d10 corpora/wikidata.bz2 "$D/raw" > "$D/driver.tsv"
test "$(cut -f6-11 "$D/driver.tsv")" = $'838800784\t1724\t2207528678264994632\t8\ttrue\t32'
mv "$METER_FILE" "$D/events"
for exe in windows split; do
  g++ -std=c++17 -Wall -Wextra -Werror -O3 -fsanitize=undefined -fno-sanitize-recover=all \
    "$P/$exe.cpp" -o "$D/check-$exe"
done
"$D/check-windows" corpora/wikidata.bz2 "$D/events" "$D/grid.tsv" > "$D/native.tsv"
"$D/check-split" corpora/wikidata.bz2 "$D/events" > "$D/split.tsv"
git show 944e912a2c9e17a8607faccdd9959d0f0e1b30a0:oracle-crossing-timeline/run-20261207T090829Z.tar.gz > "$D/timeline.tar.gz"
python3 -B "$P/price.py" "$D/timeline.tar.gz" "$D" > "$D/prices.tsv"
python3 -B "$P/split_price.py" "$D/timeline.tar.gz" "$D" > "$D/split-price.tsv"
for report in grid native split prices split-price; do
  cmp "$D/$report.tsv" "$P/$report.tsv"
done
