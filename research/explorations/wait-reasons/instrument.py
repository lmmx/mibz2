#!/usr/bin/env python3
"""instrument.py TREE: record what the in-memory pool's threads do and wait for (waits.rs), in a tree of 0.5.42 or of
#4243's candidate. Every edit must match exactly once (or as often as said), so a changed source stops it. With no
WAITS_ variable set, what is scheduled, and when, is the tree's own."""
import shutil
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
WORK_WAIT = "            st = self.work_cv.wait(st).unwrap_or_else(|e| e.into_inner());\n"
WHY = """            let why = if st.next.saturating_sub(st.base) >= self.window { "wait: window" } else { "wait: unread bytes" };
            let span = crate::waits::open(why);
"""
FRONT_WAIT = "            st = self.front_cv.wait(st).unwrap_or_else(|e| e.into_inner());\n"
LOCK = "        self.state.lock().unwrap_or_else(|e| e.into_inner())\n"
LOCKED = """        if let Ok(st) = self.state.try_lock() {
            return st;
        }
        let _span = crate::waits::open("wait: lock");
""" + LOCK
BOTH = [
    (WORK_WAIT, WHY + WORK_WAIT + "            drop(span);\n", 1),
    (FRONT_WAIT, '            let span = crate::waits::open("wait: next block");\n' + FRONT_WAIT + "            drop(span);\n", 1),
    (LOCK, LOCKED, 1),
    ("WINDOW_PER_CORE * cores", "crate::waits::window() * cores", 1),
    ("    let res = catch_unwind(", "    let _span = crate::waits::open(\"decode\");\n    let res = catch_unwind(", 1),
]
CALLER = [("pool.try_claim_work()", "crate::waits::caller_decodes().then(|| pool.try_claim_work()).flatten()", 1)]
CANDIDATE = [("            st = self.scan_cv.wait(st).unwrap_or_else(|e| e.into_inner());\n",
              '            let span = crate::waits::open("wait: search");\n            st = self.scan_cv.wait(st).unwrap_or_else(|e| e.into_inner());\n            drop(span);\n', 1)]


def edited(text: str, edits: list[tuple[str, str, int]]) -> str:
    for old, new, times in edits:
        if text.count(old) != times:
            raise SystemExit(f"instrument.py: {text.count(old)} matches, not {times}: {old.strip()[:80]}")
        text = text.replace(old, new)
    return text


def main(tree: Path) -> None:
    pool = tree / "src/pooled/par_fused.rs"
    text = pool.read_text()
    head, lent = text.split("impl<D: AsRef<[u8]> + Clone + Send + Sync + 'static> Lent<D> {")
    text = edited(head, BOTH + (CANDIDATE if "scan_cv" in head else [])) + "impl<D: AsRef<[u8]> + Clone + Send + Sync + 'static> Lent<D> {" + edited(lent, CALLER)
    uses = text.count("READY_BYTE_CAP") - 1
    text = text.replace("READY_BYTE_CAP", "crate::waits::cap()").replace("const crate::waits::cap(): usize = 32 << 20;\n", "").replace("const WINDOW_PER_CORE: usize = 4;\n", "")
    if uses not in (1, 2):
        raise SystemExit(f"instrument.py: the ready-byte cap is used {uses} times")
    pool.write_text(text)
    lib = tree / "src/lib.rs"
    lib.write_text(edited(lib.read_text(), [("pub mod runs;\n", "pub mod runs;\n#[doc(hidden)]\n#[allow(missing_docs)]\npub mod waits;\n", 1)]))
    shutil.copy2(HERE / "waits.rs", tree / "src/waits.rs")
    shutil.copy2(HERE / "driver.rs", tree / "examples/waits_driver.rs")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
