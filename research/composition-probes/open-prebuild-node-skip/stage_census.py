#!/usr/bin/env python3
"""Stage the Stage 0 exact structural census copy of Qbase (c85b6d2c).
Production source in this repository is never touched.
"""
import pathlib
import shutil
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent


def sub(text: str, old: str, new: str, what: str) -> str:
    n = text.count(old)
    if n != 1:
        sys.exit(f"stage_census: {what}: expected 1 match, found {n}")
    return text.replace(old, new)


def main() -> None:
    pin, dest = sys.argv[1], pathlib.Path(sys.argv[2])
    if dest.exists():
        shutil.rmtree(dest)
    dest.mkdir(parents=True)
    root = subprocess.check_output(
        ["git", "-C", str(HERE), "rev-parse", "--show-toplevel"], text=True
    ).strip()
    archive = subprocess.run(
        ["git", "-C", root, "archive", pin], check=True, capture_output=True
    ).stdout
    subprocess.run(["tar", "-x", "-C", str(dest)], input=archive, check=True)

    # 1. Expose pub mod open in src/lib.rs
    lib = dest / "src/lib.rs"
    lib.write_text(sub(lib.read_text(), "mod open;", "pub mod open;", "pub mod open"))

    # 2. Expose budget + qwb_attempt
    c = dest / "src/placed/contiguous.rs"
    c.write_text(sub(c.read_text(), "pub(crate) mod budget;", "pub mod budget;", "pub mod budget"))
    b = dest / "src/placed/contiguous/budget.rs"
    b.write_text(
        sub(
            b.read_text(),
            """    dst.truncate(len);
    dst.shrink_to_fit();
    Some((dst, shape.workers))
}""",
            """    dst.truncate(len);
    dst.shrink_to_fit();
    Some((dst, shape.workers))
}

pub fn qwb_attempt(data: &[u8], workers: usize) -> Option<(Vec<u8>, usize)> {
    attempt_budget(data, workers, MAX_OUTPUT)
}""",
            "qwb_attempt",
        )
    )

    # 3. Append prebuild_census module to src/open.rs and hook finish_with
    o = dest / "src/open.rs"
    ot = o.read_text()
    ot = sub(
        ot,
        """        let mut cursors = if INDUCE {""",
        """        let census_hdr: Option<(Vec<u32>, Vec<u32>)> = if INDUCE && !use_redesign && ns > 0 {
            Some((self.edges[..3 * ns].to_vec(), self.edges[3 * ns..4 * ns].to_vec()))
        } else {
            None
        };
        let mut cursors = if INDUCE {""",
        "capture strips_raw and image_order",
    )
    ot = sub(
        ot,
        """        (stats, mark, bits)
    }""",
        """        if let Some((sr, io)) = census_hdr {
            if !wide && self.predecessor.is_none() {
                prebuild_census::analyze_block(
                    n,
                    m,
                    ns,
                    &sr,
                    &io,
                    stats.open_nodes,
                    stats.steps,
                    &self.bands,
                    &self.inline16,
                    &self.lens,
                    &self.spelling,
                    &self.edges[..m as usize],
                    bits,
                );
            }
        }
        (stats, mark, bits)
    }""",
        "analyze_block hook",
    )
    ot = ot + "\n" + (HERE / "prebuild_census_mod.rs").read_text()
    o.write_text(ot)

    # 4. Copy census driver
    (dest / "examples/census_prebuild.rs").write_text((HERE / "census.rs").read_text())
    print(f"staged census at {dest}")


if __name__ == "__main__":
    main()
