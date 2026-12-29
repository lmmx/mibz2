#!/usr/bin/env bash
# From the repository root. W is a fresh workspace with wiki.bz2.
set -euo pipefail
D=$(dirname "$0")
: "${W:?set W}"
python3 "$D/prepare.py" "$W"
for arm in stock dump; do python3 "$D/stage.py" "$W" "$arm" probe; done
taskset -c 2 "$W/stock-probe" "$W/train.bz2" "$W/train.ref" 10 > "$W/base.csv"
python3 "$D/prices.py" "$W/base.csv"
test ! -e "$W/train.bin"
DUMP="$W/train.bin" "$W/dump-probe" "$W/train.bz2" "$W/train.ref" 1 > "$W/dump.csv"
echo "53c9117fc182c123e296d44ecf2d85ad36f48463f708dae71f6165e482ce89cf  $W/train.bin" | sha256sum -c -
rustc --edition=2021 -O -Ctarget-cpu=x86-64-v3 "$D/hole.rs" -o "$W/hole"
taskset -c 2 "$W/hole" "$W/train.bin" > "$W/hole.csv"
python3 "$D/hole_price.py" "$D/raw/hole.csv.gz" "$W/hole.csv"
python3 "$D/stage.py" "$W" jump1 probe -Ctarget-cpu=x86-64-v3
echo m,root,bits,round,arm,wire,ns,all,cut > "$W/jump1.csv"
taskset -c 2 "$W/jump1-probe" "$W/train.bz2" "$W/train.ref" 1 > "$W/jumpcheck.csv" 2>> "$W/jump1.csv"
python3 "$D/jump_price.py" "$W/jump1.csv"
python3 "$D/stage.py" "$W" jump34 probe -Ctarget-cpu=x86-64-v3
echo m,root,bits,round,arm,wire,ns,all,cut > "$W/jump34.csv"
taskset -c 2 "$W/jump34-probe" "$W/train.bz2" "$W/train.ref" 1 > "$W/jumpcheck.csv" 2>> "$W/jump34.csv"
python3 "$D/jump_price.py" "$W/jump34.csv"
python3 "$D/stage.py" "$W" jump5 probe -Ctarget-cpu=skylake
echo m,root,bits,round,arm,wire,ns,all,cut > "$W/jump5.csv"
taskset -c 2 "$W/jump5-probe" "$W/train.bz2" "$W/train.ref" 1 > "$W/jumpcheck.csv" 2>> "$W/jump5.csv"
python3 "$D/jump_price.py" "$W/jump5.csv"
for arm in stock c1; do
    bash "$D/export.sh" "$arm"
    python3 "$D/stage.py" "$W" "$arm" direct
    bash "$D/traffic.sh" "$arm" "$W/cg-$arm"
done
python3 "$D/traffic_price.py" "$W"/cg-{stock,c1}.cg.gz
python3 "$D/stage.py" "$W" c1 probe
python3 "$D/paired.py" "$W" c1 "$W/c1"
for arm in c2 c3; do
    bash "$D/export.sh" "$arm" 2>"$W/$arm.ext"
    grep '^extent' "$W/$arm.ext" > "$W/$arm-extents.csv"
    python3 "$D/stage.py" "$W" "$arm" direct
    bash "$D/traffic.sh" "$arm" "$W/cg-$arm"
    python3 "$D/stage.py" "$W" "$arm" probe
    python3 "$D/paired.py" "$W" "$arm" "$W/$arm"
done
python3 "$D/extents.py" "$W"/c{2,3}-extents.csv
python3 "$D/traffic_price.py" "$W"/cg-{stock,c1,c2,c3}.cg.gz
python3 "$D/grid.py" "$W" train 8 12 stock c1 c2 c3 >"$W/c-dev.jsonl"
python3 "$D/grid_price.py" "$W/c-dev.jsonl"
for size in 262144 16777216; do
    for arm in stock c3 c1 c2; do bash "$D/traffic.sh" "$arm" "$W/cg-$arm-$size" "$size"; done
    python3 "$D/traffic_price.py" "$W"/cg-{stock,c1,c2,c3}-$size.cg.gz
done
python3 "$D/guards.py" "$W"
bash "$D/measure_d.sh" d1 "$W"
bash "$D/measure_d.sh" d2 "$W"
for name in seams partial; do
    rustc --edition=2021 -O "$D/$name.rs" -o "$W/$name"
    "$W/$name" "$W/train.bin" > "$W/$name.csv"
done
python3 "$D/seam_price.py" "$W/seams.csv"
bash "$D/measure_d.sh" d3 "$W"
bash "$D/packet.sh" e1 "$W"
bash "$D/packet.sh" e2 "$W"
rustc --edition=2021 -O "$D/independent.rs" -o "$W/independent"
"$W/independent" "$W" train c3
bash "$D/export.sh" e2s 2> "$W/e2s-extents.csv"
bash "$D/packet_test.sh" "$W"
python3 "$D/blind_faults.py" "$W" train c3
python3 "$D/frame_control.py"
for arm in fr f1; do
    bash "$D/export.sh" "$arm"
    "$W/independent" "$W" train "$arm"
    python3 "$D/stage.py" "$W" "$arm" probe
    python3 "$D/stage.py" "$W" "$arm" direct
    bash "$D/traffic.sh" "$arm" "$W/cg-$arm"
done
python3 "$D/traffic_price.py" "$W"/cg-{fr,f1}.cg.gz
python3 "$D/plastic.py" "$W/train.fr.export.csv"
python3 "$D/paired.py" "$W" f1 "$W/f1" train fr
for arm in fz f2; do
    bash "$D/export.sh" "$arm"
    "$W/independent" "$W" train "$arm"
    python3 "$D/stage.py" "$W" "$arm" direct
    bash "$D/traffic.sh" "$arm" "$W/cg-$arm"
done
python3 "$D/traffic_price.py" "$W"/cg-{fr,fz,f1,f2}.cg.gz
python3 "$D/grid.py" "$W" train 8 12 fr fz f1 f2 >"$W/f-dev.jsonl"
python3 "$D/grid_price.py" "$W/f-dev.jsonl"
for size in 262144 16777216; do
    for arm in fr fz f1; do bash "$D/traffic.sh" "$arm" "$W/cg-$arm-$size" "$size"; done
    python3 "$D/traffic_price.py" "$W"/cg-{fr,fz,f1}-$size.cg.gz
done
bash "$D/incoming.sh" "$W"
python3 "$D/incoming_price.py" "$W/incoming"
bash "$D/incoming.sh" "$W" displace
bash "$D/retry.sh" "$W"
python3 "$D/incoming_price.py" "$W/displace"
bash "$D/shape.sh" "$W" 1
bash "$D/shape.sh" "$W" 2
python3 "$D/hwidth.py" "$W/train.fr.edited" >"$W/h-width.csv"
bash "$D/shape.sh" "$W" 3
# H3. Overflow trial lives at 07f1bbd36. Here use the corrected version.
bash "$D/export.sh" fh3 2>"$W/fh3.export.log"
grep -E '^(address|admitted),' "$W/fh3.export.log" >"$W/fh3-extents.csv"
"$W/independent" "$W" train fh3
for arm in fhm fh3; do
    python3 "$D/stage.py" "$W" "$arm" probe
    python3 "$D/stage.py" "$W" "$arm" direct
    bash "$D/traffic.sh" "$arm" "$W/cg-$arm"
done
python3 "$D/paired.py" "$W" fh3 "$W/fh3" train fhm
python3 "$D/chart_price.py" "$W"
bash "$D/export.sh" fh3s 2>"$W/fh3s.export.log"
grep -E '^(address|admitted),' "$W/fh3s.export.log" >"$W/fh3s-extents.csv"
cmp "$W"/fh3{,s}-extents.csv
"$W/independent" "$W" train fh3s
for mode in probe direct; do python3 "$D/stage.py" "$W" fh3s "$mode"; done
bash "$D/traffic.sh" fh3s "$W/cg-fh3s"
python3 "$D/paired.py" "$W" fh3s "$W/fh3s" train fr
python3 "$D/traffic_price.py" "$W"/cg-{fr,fh3s}.cg.gz
for arm in fi1 fi2; do
    bash "$D/export.sh" "$arm" 2>"$W/$arm.export.log"
    grep '^paired,' "$W/$arm.export.log" >"$W/$arm-shadow.csv"
    "$W/independent" "$W" train "$arm"
    for mode in probe direct; do python3 "$D/stage.py" "$W" "$arm" "$mode"; done
    python3 "$D/index_exhaust.py" "$W" "$arm"
    bash "$D/traffic.sh" "$arm" "$W/cg-$arm"
    python3 "$D/paired.py" "$W" "$arm" "$W/$arm" train fr
    python3 "$D/traffic_price.py" "$W"/cg-{fr,"$arm"}.cg.gz
    bash "$D/disassemble.sh" "$arm" "$W/$arm"
    # The address partition of the original is binary-specific.
    python3 "$D/instr.py" "$D/raw/$arm"
done
for arm in fj0 fj1; do
    bash "$D/export.sh" "$arm" 2>"$W/$arm.export.log"
    grep '^column,' "$W/$arm.export.log" >"$W/$arm-column.csv"
    "$W/independent" "$W" train "$arm"
    for mode in probe direct; do python3 "$D/stage.py" "$W" "$arm" "$mode"; done
    bash "$D/traffic.sh" "$arm" "$W/cg-$arm"
    for size in 262144 16777216; do
        bash "$D/traffic.sh" "$arm" "$W/cg-$arm-$size" "$size"
    done
done
for tag in '' -262144 -16777216; do python3 "$D/column_price.py" "$W" "$tag"; done
bash "$D/j_times.sh" "$W"
bash "$D/shared.sh" "$W"
python3 "$D/shared_price.py" "$W"
rustc --edition 2021 -O "$D/lines.rs" -o "$W/lines"
python3 "$D/stage.py" "$W" stock cache
python3 -c "import bz2;open('$W/abc.bz2','wb').write(bz2.compress(b'abc'))"
valgrind --tool=lackey --log-fd=1 --trace-mem=yes --basic-counts=no --fair-sched=yes --scheduling-quantum=25000 "$W/stock-cache" "$W/abc.bz2" - 1 10 1 >"$W/abc.lackey"
python3 "$D/line_check.py" "$W"
bash "$D/line_run.sh" "$W" stock fr f1 fj1
rustc --edition 2021 -O "$D/replay_lines.rs" -o "$W/replay-lines"
python3 "$D/cache_check.py" "$W"
python3 "$D/line_price.py" "$W" "$W" stock fr f1 fj1
for arm in fr fj1; do
    python3 "$D/stage.py" "$W" "$arm" tree
    # The original J1 minimal failure is intentional evidence.
    if (cd "$W/src-$arm-tree" && CARGO_TARGET_DIR="$W/check-min-$arm" cargo check --offline --locked --no-default-features -j1); then
        test "$arm" = fr
    else
        test "$arm" = fj1
    fi
    python3 "$D/compat.py" "$W" "$arm"
done
bash "$D/features.sh"
bash "$D/isolated_test.sh" fj1 "$W"
python3 "$D/stage.py" "$W" fj1 loan
"$W/fj1-loan" "$W"
bash "$D/c_shared.sh" "$W"
python3 "$D/blind_faults.py" "$W" train fj1
rustc --edition 2021 -O "$D/reach.rs" -o "$W/reach"
"$W/reach" "$W/train.fr.edited" >"$W/reach.csv"
python3 "$D/reach.py" "$W/reach.csv"
python3 "$D/damage.py" "$W" >"$W/damage.csv"
bash "$D/damage.sh" "$W" stock fr c3 fj1
