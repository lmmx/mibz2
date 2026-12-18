"""Apply the distillate recorder's dump hook to a throwaway worktree (never to the repository's src/).

    python3 patch.py WORKTREE

Adds a `distill` cargo feature, `src/distill_dump.rs`, one hook around Open's settled walk
(`Kernel::try_run_with_settle`, the call production's workers make through `decode_block`), and
the driver `examples/distill_dump.rs`. The hook only reads; with the feature off the worktree
builds exactly as before. Fails loudly if any anchor text is missing.
"""

import shutil
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
wt = Path(sys.argv[1])


def edit(path: Path, old: str, new: str) -> None:
    s = path.read_text()
    if s.count(old) != 1:
        sys.exit(f"{path}: anchor found {s.count(old)} times: {old[:60]!r}")
    path.write_text(s.replace(old, new, 1))


cargo = wt / "Cargo.toml"
edit(cargo, "[features]\n", "[features]\ndistill = []\n")

lib = wt / "src/lib.rs"
s = lib.read_text()
lib.write_text(s + '\n#[cfg(feature = "distill")]\n#[doc(hidden)]\npub mod distill_dump;\n')
shutil.copy(HERE / "distill_dump.rs", wt / "src/distill_dump.rs")
# production's workers decode through `decode_owned`; it names the block (its stored CRC)
edit(
    lib,
    "    let (crc, orig_ptr) = (b.crc, b.orig_ptr);\n",
    "    let (crc, orig_ptr) = (b.crc, b.orig_ptr);\n"
    '    #[cfg(feature = "distill")]\n'
    "    crate::distill_dump::current(crc);\n",
)

openrs = wt / "src/open.rs"
edit(
    openrs,
    "        match self.tour.try_walk_settle(\n",
    "        #[cfg(feature = \"distill\")]\n"
    "        let _dd = crate::distill_dump::before(n, stats.retained, mark, bits, self.predecessor, "
    "&self.edges[..stats.retained], &self.extra, &self.spelling, &self.inline16, &self.lens, out);\n"
    "        let _o = self.tour.try_walk_settle(\n",
)
edit(
    openrs,
    "            rle_runs,\n            k,\n        ) {\n            out_tail_tour::SettleOutcome::Finished(crc) =>",
    "            rle_runs,\n            k,\n        );\n"
    '        #[cfg(feature = "distill")]\n'
    "        {\n"
    "            let (kind, c) = match &_o {\n"
    "                out_tail_tour::SettleOutcome::NotApplied => (0, 0),\n"
    "                out_tail_tour::SettleOutcome::Finished(c) => (1, *c),\n"
    "                out_tail_tour::SettleOutcome::RetryFromRuns => (2, 0),\n"
    "            };\n"
    "            crate::distill_dump::after(_dd, kind, c, out, self.tour.distill_next_page());\n"
    "        }\n"
    "        match _o {\n            out_tail_tour::SettleOutcome::Finished(crc) =>",
)

tour = wt / "src/open/out_tail_tour.rs"
edit(
    tour,
    "impl Arena {\n",
    "impl Arena {\n"
    '    #[cfg(feature = "distill")]\n'
    "    pub(super) fn distill_next_page(&self) -> (u64, u64) {\n"
    "        (self.next_page.as_ptr() as u64, self.next_page.capacity() as u64)\n"
    "    }\n\n",
)

shutil.copy(HERE / "distill_dump_driver.rs", wt / "examples/distill_dump.rs")
print("patched", wt)
