#!/usr/bin/env bash
# Arm P of the copied-kernel screen from this checkout's production kernel:
#   mkp.sh SCREEN_DIR   (an elim-screen of research/elimination-chain d06cfb99, main.rs.patch applied)
# extract.py copies narrow_sound, eliminate_narrow, NarrowArena and put_cold verbatim into a
# shim; `run` is the shipped dispatch (no check pass), `run_nocheck` the same call, and
# `sound_only` times the debug check alone.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(git -C "$here" rev-parse --show-toplevel)
src="$1/src"
python3 "$here/extract.py" "$root/src/open/endpoint/out_scratch_flat.rs" "$src/p_body.rs"
python3 - "$src/p_body.rs" <<'PY'
import sys
p = sys.argv[1]
s = open(p).read()
hook = "    pub fn run(&mut self, remaining: &mut u32, steps: &mut usize) {"
assert s.count(hook) == 1
s = s.replace(hook, """    pub fn run_nocheck(&mut self, remaining: &mut u32, steps: &mut usize) {
        unsafe { self.eliminate_narrow(remaining, steps) }
    }
    #[inline(never)]
    pub fn sound_only(&self) -> bool {
        self.narrow_sound()
    }
""" + hook)
open(p, "w").write(s)
PY
cp "$here/pn_body.rs" "$src/pn_body.rs"
