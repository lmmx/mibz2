#!/usr/bin/env python3
"""Add two sub-stages of induction to a worktree already patched by
research/explorations/stage-counters-i9/harness/patch.py (#3718's stage counters):

- `elim_construct`: Open's out-scratch flat construction of the elimination's arena, from the
  arena's creation to the closing of both lists (`FlatSliceElim::node`, `append_to`, `close`);
- `elimination`: the Narrow elimination itself (`eliminate::<false>` on master,
  `eliminate_plain` on #3724), and the spiral variant where a block takes it.

Both are nested in `induction`; the stage stack credits each interval to the innermost stage,
so `induction` keeps the rest. Never modifies the repository's own `src/`; every anchor must
match exactly once or this aborts, so a drifted commit cannot produce misattributed counts.
"""

from __future__ import annotations

from pathlib import Path
import sys


def replace_once(path: Path, old: str, new: str, label: str) -> None:
    text = path.read_text()
    count = text.count(old)
    if count != 1:
        raise SystemExit(f"stage_patch.py: anchor {label!r} in {path} matched {count} times (expected 1)")
    path.write_text(text.replace(old, new, 1))


G = '#[cfg(feature = "stage-counters")]'


def patch(wt: Path) -> None:
    sp = wt / "src/stage_perf.rs"
    replace_once(sp, "    Crc = 12,\n}\n", "    Crc = 12,\n    ElimConstruct = 13,\n    Elimination = 14,\n}\n", "Stage enum")
    replace_once(sp, "pub const NUM_STAGES: usize = 13;", "pub const NUM_STAGES: usize = 15;", "NUM_STAGES")
    replace_once(sp, '    "crc",\n];', '    "crc",\n    "elim_construct",\n    "elimination",\n];', "STAGE_NAMES")

    f = wt / "src/open/endpoint/out_scratch_flat.rs"
    replace_once(
        f,
        "        let mut e = FlatSliceElim::<L> {",
        f"        {G}\n        let __sc_construct = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::ElimConstruct);\n"
        "        let mut e = FlatSliceElim::<L> {",
        "construct start",
    )
    head = (
        "        stats.open_nodes = e.nodes as usize - 1;\n"
        "        for side in 0..2 {\n"
        "            e.close(side, terminals[side], order[side]);\n"
        "        }\n"
        "        let (mut remaining, mut steps) = (n, 0);\n"
        "        let spirals = widest > CERTIFIED_WIDTH;\n"
        "        stats.spirals = spirals;\n"
        "        if spirals {"
    )
    replace_once(
        f,
        head,
        head.replace(
            "        let (mut remaining, mut steps) = (n, 0);\n",
            f"        {G}\n        drop(__sc_construct);\n"
            f"        {G}\n        let __sc_elim = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::Elimination);\n"
            "        let (mut remaining, mut steps) = (n, 0);\n",
        ),
        "construct end, elimination start",
    )
    text = f.read_text()
    tails = [
        "            e.eliminate::<false>(&mut remaining, &mut steps);\n        }\n        stats.steps = steps;",
        "            e.eliminate_plain(&mut remaining, &mut steps);\n        }\n        stats.steps = steps;",
    ]
    hits = [t for t in tails if text.count(t) == 1]
    if len(hits) != 1:
        raise SystemExit(f"stage_patch.py: elimination end anchor matched {[text.count(t) for t in tails]}")
    t = hits[0]
    replace_once(f, t, t.replace("        stats.steps = steps;", f"        {G}\n        drop(__sc_elim);\n        stats.steps = steps;"), "elimination end")
    print(f"stage_patch.py: elim_construct and elimination bracketed in {wt}")


if __name__ == "__main__":
    patch(Path(sys.argv[1]))
