#!/usr/bin/env python3
"""kernel_patch.py COPY: the kernel-level replay harness (map/harness.md, "Kernel level").

A PATCH.py in the style of harness/stage.py: exact single-match edits to the staged copy COPY
(the directory holding Cargo.toml and src/), plus three new files from kernel/:
- src/placed/contiguous.rs: `Decoder::plan` reports each `try_program` result to
  `open::hole_replay::note` (a relaxed atomic load when no capture is armed);
- src/open.rs: `pub mod hole_replay` (with `candidate`), src/lib.rs: re-exported, doc(hidden);
- examples/hole_replay.rs: the paired replay driver.
A copy with this patch is for kernel timing only: never time its whole call (the hook is in the
production path). A round's candidate is a further PATCH.py that rewrites
src/open/hole_replay/candidate.rs (and anything it needs), applied after this one.
"""
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent / "kernel"


def once(path: Path, old: str, new: str) -> None:
    text = path.read_text()
    if text.count(old) != 1:
        sys.exit(f"{path}: {text.count(old)} matches for {old[:80]!r}")
    path.write_text(text.replace(old, new))


def main() -> None:
    out = Path(sys.argv[1]).resolve()
    src = out / "src"
    once(src / "placed" / "contiguous.rs",
         """                let program = buf.program.get_or_insert_with(Box::default);
                if let Some(len) =
                    s.inverse
                        .try_program(&s.runs, n, ptr, &mut s.rle, &mut buf.pre, program, k)
                {
""",
         """                let program = buf.program.get_or_insert_with(Box::default);
                let got = s
                    .inverse
                    .try_program(&s.runs, n, ptr, &mut s.rle, &mut buf.pre, program, k);
                // kernel-level replay capture (research staging, map/harness.md)
                crate::open::hole_replay::note(s.runs.records(), n, ptr, b.crc, got);
                if let Some(len) = got {
""")
    once(src / "lib.rs", "\nmod open;\n",
         "\nmod open;\n#[cfg(feature = \"out-scratch-flat\")]\n#[doc(hidden)]\npub use open::hole_replay;\n")
    o = src / "open.rs"
    assert "pub mod hole_replay;" not in o.read_text(), "already patched"
    o.write_text(o.read_text() + """
/// Kernel-level replay of the direct route's program blocks (research staging only:
/// research/explorations/paid-inversion-climb/map/harness.md)
#[cfg(feature = "out-scratch-flat")]
#[doc(hidden)]
pub mod hole_replay;
""")
    (src / "open" / "hole_replay").mkdir(parents=True, exist_ok=False)
    (src / "open" / "hole_replay.rs").write_text((HERE / "hole_replay.rs").read_text())
    (src / "open" / "hole_replay" / "candidate.rs").write_text((HERE / "candidate.rs").read_text())
    (out / "examples" / "hole_replay.rs").write_text((HERE / "example.rs").read_text())


if __name__ == "__main__":
    main()
