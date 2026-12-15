import sys
from pathlib import Path


def install(folder, trial=False, column=False):
    p = Path(folder) / "src/bwt.rs"
    raw = p.read_text()
    old = "    room_segments::<FLAGGED_LANES, PREFETCH, true>(tt, orig_ptr, s, FLAGGED_SEGMENTS);\n    s.assemble_reversed_with(out, k);"
    assert raw.count(old) == 1
    raw = raw.replace(old, "    stop::ramp_walk(tt, orig_ptr, out, s, k);")
    if column:
        old = old.replace(".assemble_reversed_with(out, k)", ".assemble_reversed(out)")
        assert raw.count(old) == 1
        raw = raw.replace(
            old, "    stop::ramp_walk(tt, orig_ptr, out, s, crate::Kernels::detect());"
        )
    opt = Path("stop.rs").read_text() if not trial else Path("ribbon.rs").read_text()
    if trial:
        i = opt.index("const Q:")
        j = opt.index("const STRIDE")
        opt = (
            opt[:i]
            + """const Q:usize=32;
const REVERSE:bool=true;
const BANK:bool=true;
const BATCH:bool=true;
"""
            + opt[j:]
        )
        opt = opt.replace('cfg!(form = "burst")', "false")
    p.write_text(raw + "\nmod stop {\nuse super::*;\n" + opt + "\n}\n")


if __name__ == "__main__":
    install(sys.argv[1], "final" not in sys.argv, "column" in sys.argv)
