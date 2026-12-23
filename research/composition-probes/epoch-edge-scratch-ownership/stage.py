#!/usr/bin/env python3
"""`stage.py DEST PIN`: the pin's source with run-time release arms and edge stamps. Every patch matches once."""

import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
INPUTS = ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "README.md", "src", "examples", "tests", "benches"]


def once(path, old, new):
    text = path.read_text()
    if text.count(old) != 1:
        sys.exit(f"stage: {path}: {text.count(old)} matches: {old[:70]!r}")
    path.write_text(text.replace(old, new))


dest, pin = Path(sys.argv[1]), sys.argv[2]
if dest.exists():
    sys.exit(f"stage: {dest} exists")
dest.mkdir(parents=True)
root = subprocess.check_output(["git", "-C", str(HERE), "rev-parse", "--show-toplevel"], text=True).strip()
tar = subprocess.check_output(["git", "archive", pin, *INPUTS], cwd=root)
subprocess.run(["tar", "-x", "-C", str(dest)], input=tar, check=True)
src = dest / "src"
once(src / "lib.rs", "pub mod bits;\n", "#[doc(hidden)]\npub mod edge;\npub mod bits;\n")
once(
    src / "lib.rs",
    "    let workers = parallel::whole_output_workers_here(threads, Kernels::detect())?;\n"
    "    placed::contiguous::budget::attempt_budget(data, workers, placed::contiguous::MAX_OUTPUT)\n",
    "    placed::contiguous::budget::attempt_budget(data, threads, placed::contiguous::MAX_OUTPUT)\n",
)
c = src / "placed" / "contiguous.rs"
once(
    c,
    "                    self.state.lock().unwrap().free.push(buf);\n                }\n            }\n        }\n        Some(())\n",
    "                    let mut st = self.state.lock().unwrap();\n"
    "                    if crate::edge::own() && st.next == st.pending.len() {\n"
    "                        drop(st);\n"
    "                        drop(buf);\n"
    "                    } else {\n"
    "                        st.free.push(buf);\n"
    "                    }\n"
    "                }\n            }\n        }\n"
    "        crate::edge::idle();\n"
    "        if crate::edge::own() {\n"
    "            let spare = {\n"
    "                let mut st = self.state.lock().unwrap();\n"
    "                if st.need == 0 { mem::take(&mut st.free) } else { Vec::new() }\n"
    "            };\n"
    "            drop(spare);\n"
    "            if self.state.lock().unwrap().need == 0 {\n"
    "                *decoder = Decoder::default();\n"
    "            }\n"
    "        }\n"
    "        crate::edge::released();\n"
    "        Some(())\n",
)
b = src / "placed" / "contiguous" / "budget.rs"
once(b, "    let mut decode = Decode::new(data, &bits, 1)?;\n    let shape = budget(data, &bits, &decode.levels, workers)?;\n",
     "    crate::edge::at(0);\n    let mut decode = Decode::new(data, &bits, 1)?;\n    let shape = budget(data, &bits, &decode.levels, workers)?;\n")
once(b, "    let state = decode.epoch(State::fresh(bits.len()).rebind(&mut dst))?;\n    if state.need != 0 {\n",
     "    crate::edge::at(1);\n    let mut state = decode.epoch(State::fresh(bits.len()).rebind(&mut dst))?;\n    crate::edge::at(2);\n"
     "    if crate::edge::leak() {\n        mem::forget(mem::take(&mut state.free));\n        mem::forget(mem::take(&mut decode.decoders));\n    }\n"
     "    crate::edge::BUFFERS.store(state.free.len(), std::sync::atomic::Ordering::Relaxed);\n    if state.need != 0 {\n")
once(b, "    dst.shrink_to_fit();\n    Some((dst, shape.workers))\n",
     "    crate::edge::at(3);\n    dst.shrink_to_fit();\n    crate::edge::at(4);\n    drop(decode);\n    crate::edge::at(5);\n    Some((dst, shape.workers))\n")
shutil.copy(HERE / "edge.rs", src / "edge.rs")
shutil.copy(HERE / "edges.rs", dest / "examples" / "edges.rs")
