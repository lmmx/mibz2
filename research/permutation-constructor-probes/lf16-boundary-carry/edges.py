"""Check the candidate against explicit LF including seams and non-primary cycles."""

from pathlib import Path
import shutil
import subprocess as sp
import sys

from build import BASE, HERE, git

scratch, kind = Path(sys.argv[1]).resolve(), sys.argv[2]
target = scratch / ("edges-" + kind)
target.mkdir(exist_ok=True)
shutil.copy(HERE / "edges.rs", target)
cycle = git("show", BASE + ":src/bwt.rs").decode()
cycle = cycle[cycle.index("fn repeat_cycle<T: Copy>") :]
(target / "cycle.rs").write_text(cycle[: cycle.index("\n}\n") + 3])
code = (scratch / ("copy-" + kind + "-check") / "src/bwt/pages.rs").read_text()
if kind == "dynamic":
    code += """
pub const SMALL: bool = false;
pub fn tested(p: &mut Pages, n: usize, c: &[u32;256], r: &[u16]) -> bool {
    p.construct(n,c,Input::Runs(r))
}
pub use tested as checked;
"""
elif kind in ("carry", "cuts"):
    code += """
pub const SMALL: bool = true;
pub fn tested(p: &mut Pages, n: usize, c: &[u32;256], r: &[u16]) -> bool {
    p.CANDIDATE::<false>(n,c,r)
}
pub fn checked(p: &mut Pages, n: usize, c: &[u32;256], r: &[u16]) -> bool {
    n>=131072 && p.CANDIDATE::<true>(n,c,r)
}
""".replace("CANDIDATE", kind)
else:
    raise ValueError(kind)
(target / "pages.rs").write_text(code)
sp.run(
    [
        "rustc",
        "--edition",
        "2021",
        "--test",
        "-O",
        "-Coverflow-checks=yes",
        "-Cdebug-assertions=yes",
        "edges.rs",
        "-o",
        "check",
    ],
    cwd=target,
    check=True,
)
sp.run(["./check", "--nocapture", "--test-threads=1"], cwd=target, check=True)
