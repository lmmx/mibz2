#!/usr/bin/env bash
set -euo pipefail
base=$(git rev-parse --show-toplevel)
d="$base/research/synthesis/diagonal"
w=${1:?absolute scratch directory}
mkdir -p "$w"
git -C "$base" archive e5275876c83a0e3d7157a6d29cd988e7906657b8 src | tar -xC "$w"
cd "$w"
flags=(--edition=2021 -C opt-level=3 -C codegen-units=1)
compile() {
  rustc "${flags[@]}" --cfg 'feature="pooled-division"' --crate-name mibz2 --crate-type rlib src/lib.rs -o libmibz2.rlib
  rustc "${flags[@]}" "$d/bench.rs" --extern mibz2=libmibz2.rlib -o "$1"
}
rustc -V
compile open
cat >>src/runs.rs <<'RS'
impl Runs {pub(crate) fn diag_counts(&self)->&[u32;256] { &self.counts }}
RS
cp "$d/native.rs" src/diagonal.rs
python3 - <<'PY'
from pathlib import Path
p=Path('src/lib.rs')
s=p.read_text()
k='        let done = s.inverse.invert_runs(&s.runs, n, orig_ptr, &mut out, k);'
assert s.count(k)==1
p.write_text(s.replace(k,'''        if diagonal::run(&s.runs,n,orig_ptr,&mut out).is_some(){
            let computed=crate::crc::crc32(&out,k);
            if computed!=crc {return Err(ErrorKind::BlockCrc{stored:crc,computed})}
            diagonal::note(n);
            return Ok(out);
        }
        out.clear();
'''+k)+'\nmod diagonal;\n')
PY
echo 'pub fn note(_:usize){}' >>src/diagonal.rs
compile trial
sed -i '/^pub fn note(/d' src/diagonal.rs
echo 'pub fn note(n:usize){eprintln!("admit {n}");}' >>src/diagonal.rs
compile audit
