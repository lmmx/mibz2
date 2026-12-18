"""Exhaust ordinary endpoint prefixes, comparing the deployed code in the overlay."""

import subprocess
import sys
from pathlib import Path

here = Path(__file__).resolve().parent
target = here.parents[2] / "target/borrowed-mask-tour"
for arm in sys.argv[1:]:
    directory = target / arm
    open_src = directory / "src/open"
    ep = (open_src / "endpoint.rs").read_text()
    flat = (open_src / "endpoint/out_scratch_flat.rs").read_text()
    # Make both loops return immediately at a supplied cut. No transition changes.
    section = flat[flat.index("struct FlatSliceElim") :]
    section = section.replace(
        "fn eliminate<const SPIRALS: bool>(&mut self,",
        "fn eliminate<const SPIRALS: bool>(&mut self, cap: usize,",
    )
    section = section.replace(
        "mut left: u32) -> usize", "mut left: u32, cap: usize) -> usize"
    )
    clause = "while left != 0 && !self.tape.failed"
    assert section.count(clause) == 2
    section = section.replace(clause, clause + " && taken < cap", 1)
    section = section[: section.rindex(clause)] + section[
        section.rindex(clause) :
    ].replace(clause, clause + " && count < cap")
    program = (
        "#![forbid(unsafe_code)]\n#![allow(dead_code)]\nconst INLINE: usize = 16;\n"
        + ep[ep.index("trait Links") : ep.index("impl Links for Wide")]
        + flat[
            flat.index("const FLAT_SPACE") : flat.index(
                "#[inline]\nfn begin_inline_reset"
            )
        ]
        + section
        + (here / "check_links.rs").read_text()
    )
    path = directory / "check_links.rs"
    path.write_text(program)
    subprocess.run(
        [
            "rustc",
            "--edition=2021",
            "-O",
            "-C",
            "overflow-checks=yes",
            path,
            "-o",
            directory / "check_links",
        ],
        check=True,
    )
    result = subprocess.check_output([directory / "check_links"], text=True)
    print(arm, result, end="", flush=True)
