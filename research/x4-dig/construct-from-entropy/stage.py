#!/usr/bin/env python3
"""Stage an arm: git archive PIN into DIR, add the public dig_direct entry and the driver,
then apply the arm's patch (patches/ARM.py exposing apply(dir)) if any."""
import os, subprocess, sys, pathlib, importlib.util
pin, arm, out = sys.argv[1], sys.argv[2], pathlib.Path(sys.argv[3])
here = pathlib.Path(__file__).resolve().parent
repo = subprocess.check_output(["git", "-C", str(here), "rev-parse", "--show-toplevel"], text=True).strip()
if out.exists():
    subprocess.check_call(["rm", "-rf", str(out / "src")])
out.mkdir(parents=True, exist_ok=True)
subprocess.check_call(f"git -C {repo} archive {pin} | tar -x -C {out}", shell=True)
lib = out / "src/lib.rs"
lib.write_text(lib.read_text() + '''
/// x4-dig staging only: the direct contiguous attempt with production fallback charged.
#[doc(hidden)]
pub fn dig_direct(data: &[u8], threads: usize) -> Result<(Vec<u8>, usize), Error> {
    if let Some(r) = placed::contiguous::budget::attempt_budget(data, threads, placed::contiguous::MAX_OUTPUT) {
        return Ok(r);
    }
    decode_parallel_shaped(data, threads, whole::Shape::for_input(data.len())).map(|o| (o, 0))
}
''')
(out / "examples").mkdir(exist_ok=True)
(out / "examples/dig.rs").write_text((here / "driver.rs").read_text())
p = here / "patches" / f"{arm}.py"
if p.exists():
    spec = importlib.util.spec_from_file_location("arm", p)
    m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m)
    m.apply(out)
print("staged", arm, "at", out)
