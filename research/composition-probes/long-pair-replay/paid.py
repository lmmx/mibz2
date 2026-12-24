"""Run from repository root: python3 .../paid.py build, then .../paid.py time."""

import bz2
import hashlib
import pathlib
import subprocess
import sys

from run import BASE, DATA, HERE, SHA, insert

work = pathlib.Path("target/paid-pair").resolve()
exe = work / "target/release/mibz2"
api = """
pub(crate) static REPLAY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn direct(data: &[u8], replay: bool) -> Option<Vec<u8>> {
    REPLAY.store(replay, std::sync::atomic::Ordering::Relaxed);
    placed::contiguous::budget::attempt_budget(data, 4, placed::contiguous::MAX_OUTPUT).map(|x|x.0)
}
pub fn diagnostic(data: &[u8], replay: bool) -> String {
    let out = direct(data, replay).map(Ok)
        .unwrap_or_else(|| decode_parallel_shaped(data, 4, whole::Shape::for_input(data.len())));
    format!("{:?}", out.expect_err("fixture must fail"))
}
"""


def build():
    work.mkdir(parents=True, exist_ok=True)
    archive = subprocess.check_output(
        ["git", "archive", BASE, "Cargo.toml", "Cargo.lock", "src", "examples", "benches", "tests", "README.md"]
    )
    subprocess.run(["tar", "xf", "-"], input=archive, cwd=work, check=True)
    src = work / "src"
    (src / "main.rs").write_text((HERE / "paid.rs").read_text())
    with (src / "lib.rs").open("a") as f:
        f.write(api)
    prog = src / "open/out_tail_tour/program.rs"
    code = insert(prog.read_text(), "pub(crate) struct Program {", "\n clean_limit: usize,")
    code = insert(code, "self.len = end;", "\n self.clean_limit = codes;")
    anchor = "self.emit(scratch, dst, kernels)"
    assert code.count(anchor) == 1
    code = code.replace(
        anchor,
        "if crate::REPLAY.load(std::sync::atomic::Ordering::Relaxed) { self.replay(scratch, dst, kernels) } else { " + anchor + " }",
    )
    prog.write_text(code + "\n" + (HERE / "replay.rs").read_text())
    subprocess.run(["cargo", "build", "--release", "--locked", "--bin", "mibz2"], cwd=work, check=True)
    (work / "expected").write_bytes(bz2.decompress(DATA.read_bytes()))


assert hashlib.sha256(DATA.read_bytes()).hexdigest() == SHA
mode = sys.argv[1]
assert mode in ("build", "time")
if mode == "build":
    build()
subprocess.run(["taskset", "-c", "0-3", exe, DATA, work / "expected", "check" if mode == "build" else mode], check=True)
