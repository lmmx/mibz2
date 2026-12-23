#!/usr/bin/env python3
"""Patch a throwaway worktree with `--features par-fused,stage-counters` hooks.

Reuses `research/explorations/stage-counters-i9/harness/patch.py` for all shared
decoder stages (`huffman_scan`, `mtf_rle2`, `pass1`, `induction`, `wiring`,
`chase_or_walk`, `spell_settle`, `rle1`, `crc`, `fallback_bwt`) and adds exact
brackets in `src/pooled/par_fused.rs` for `magic_scan`, `huffman_scan`, and
background worker thread guards.
"""

from __future__ import annotations

import importlib.util
from pathlib import Path
import shutil
import sys


def replace_once(path: Path, old: str, new: str, label: str) -> None:
    """Replace an exact anchor string once in path, failing loudly if count != 1."""
    text = path.read_text()
    count = text.count(old)
    if count != 1:
        raise SystemExit(
            f"patch_stage.py: anchor {label!r} in {path} matched {count} times (expected 1)"
        )
    path.write_text(text.replace(old, new, 1))


def patch_worktree(wt: Path) -> None:
    """Apply base #3718 stage counters and par_fused.rs stage/thread brackets to wt."""
    here = Path(__file__).resolve().parent
    repo_root = here.parents[3]
    base_patch_py = repo_root / "research/explorations/stage-counters-i9/harness/patch.py"
    spec = importlib.util.spec_from_file_location("sc_patch", base_patch_py)
    assert spec is not None and spec.loader is not None
    sc_patch = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(sc_patch)

    # 1. Apply the base #3718 stage-counters instrumentation.
    sc_patch.patch_worktree(wt)

    # 2. Copy our par-fused stage counter driver.
    shutil.copy2(here / "stage_counters_pf.rs", wt / "examples/stage_counters_pf.rs")

    # 3. Bracket `src/pooled/par_fused.rs`:
    #    - magic_scan inside candidates() (including spawned magic-scan threads)
    #    - huffman_scan inside decode_candidate()
    #    - ThreadGuard::enter(Role::Worker) in Pool::worker_loop()
    pf_rs = wt / "src/pooled/par_fused.rs"
    replace_once(
        pf_rs,
        "    let scan_stripe = |i: usize| -> Option<Vec<u64>> {\n",
        (
            "    let scan_stripe = |i: usize| -> Option<Vec<u64>> {\n"
            '        #[cfg(feature = "stage-counters")]\n'
            "        let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::MagicScan);\n"
        ),
        "par_fused candidates magic_scan",
    )
    replace_once(
        pf_rs,
        "                std::thread::Builder::new()\n"
        "                    .spawn_scoped(scope, move || scan_stripe(i))\n",
        (
            "                std::thread::Builder::new()\n"
            "                    .spawn_scoped(scope, move || {\n"
            '                        #[cfg(feature = "stage-counters")]\n'
            "                        let _tg = crate::stage_perf::ThreadGuard::enter(crate::stage_perf::Role::Worker);\n"
            "                        scan_stripe(i)\n"
            "                    })\n"
        ),
        "par_fused candidates thread_guard",
    )
    replace_once(
        pf_rs,
        "        let item = block::read_item_compact_with_scratch(\n"
        "            &mut br,\n"
        "            level,\n"
        "            mem::take(&mut dec.syms),\n"
        "            &mut dec.scan,\n"
        "        );\n",
        (
            "        let item = {\n"
            '            #[cfg(feature = "stage-counters")]\n'
            "            let _sp = crate::stage_perf::StageGuard::enter(crate::stage_perf::Stage::HuffmanScan);\n"
            "            block::read_item_compact_with_scratch(\n"
            "                &mut br,\n"
            "                level,\n"
            "                mem::take(&mut dec.syms),\n"
            "                &mut dec.scan,\n"
            "            )\n"
            "        };\n"
        ),
        "par_fused decode_candidate huffman_scan",
    )
    replace_once(
        pf_rs,
        "    fn worker_loop(&self, k: Kernels) {\n",
        (
            "    fn worker_loop(&self, k: Kernels) {\n"
            '        #[cfg(feature = "stage-counters")]\n'
            "        let _tg = crate::stage_perf::ThreadGuard::enter(crate::stage_perf::Role::Worker);\n"
        ),
        "par_fused worker_loop thread_guard",
    )


def main() -> None:
    """CLI entry point for patching a throwaway worktree."""
    if len(sys.argv) != 2:
        raise SystemExit("usage: patch_stage.py <worktree-path>")
    wt = Path(sys.argv[1]).resolve()
    patch_worktree(wt)
    print(f"patch_stage.py: instrumented {wt} with par-fused + stage-counters")


if __name__ == "__main__":
    main()
