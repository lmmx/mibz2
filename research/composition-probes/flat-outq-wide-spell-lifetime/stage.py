#!/usr/bin/env python3
"""Stage isolated build trees for `flat-outq-wide-spell-lifetime` arms on `origin/master`.

Zero edits to root `src/`, `Cargo.toml`, `Cargo.lock`, or `bench/workstation-queue.txt`.
Each arm is compiled as a clean separate binary with zero runtime arm dispatch.
"""
from __future__ import annotations

import importlib.util
import shutil
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]

ARMS = {
    "stock": set(),
    "b_lifetime": {"B"},
    "c1_flat": {"C1"},
    "c2_regw": {"C2"},
    "e_wide": {"E_WIDE"},
    "e_pq4_avx2": {"E_PQ4_AVX2"},
    "e_pq4_safe": {"E_PQ4_SAFE"},
    "r_settle": {"R"},
    "c12": {"C1", "C2"},
    "er_wide": {"E_WIDE", "R"},
    "bc12_wide": {"B", "C1", "C2", "E_WIDE"},
    "ber_wide": {"B", "E_WIDE", "R"},
    "full_wide": {"B", "C1", "C2", "E_WIDE", "R"},
    "bc12_pq4": {"B", "C1", "C2", "E_PQ4_AVX2"},
}


def replace_once(text: str, old: str, new: str, label: str) -> str:
    cnt = text.count(old)
    if cnt != 1:
        raise RuntimeError(f"Expected 1 occurrence of {label}, found {cnt}")
    return text.replace(old, new, 1)


def _load_module(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    assert spec and spec.loader
    spec.loader.exec_module(mod)
    return mod


def apply_c2_regw(src: Path) -> None:
    """Apply #3487 `ord_regw_pre` (#![forbid(unsafe_code)]) to src/open/endpoint/out_scratch_flat.rs."""
    sc_path = ROOT / "research/composition-probes/inline-monoid-flat-elim/standalone_confirm.py"
    sc = _load_module("ord_regw_mod", sc_path)
    osf = src / "open" / "endpoint" / "out_scratch_flat.rs"
    txt = osf.read_text()

    old_form = """        e.node(0, 0);
        let mut widest = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            e.node(s.width, flat_atom(s.byte));
            widest = widest.max(s.width);
        }
        let (mut terminals, mut order) = ([(0, 0); 2], [(0, 0); 2]);
        let mut x = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            if x < s.from {
                widest = widest.max(s.from - x);
                let id = e.node(s.from - x, 0);
                e.append_to(&mut order[0], id, 0);
                e.append_to(&mut terminals[1], id, 1);
            }
            e.append_to(&mut order[0], i as u32 + 1, 0);
            x = s.from + s.width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = e.node(n - x, 0);
            e.append_to(&mut order[0], id, 0);
            e.append_to(&mut terminals[1], id, 1);
        }
        x = 0;
        for &i in image_order.iter() {
            let idx = i as usize;
            let s = Strip::unpack(&strips_raw[3 * idx..3 * idx + 3]);
            if x < s.to {
                widest = widest.max(s.to - x);
                let id = e.node(s.to - x, 0);
                e.append_to(&mut order[1], id, 1);
                e.append_to(&mut terminals[0], id, 0);
            }
            e.append_to(&mut order[1], i + 1, 1);
            x = s.to + s.width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = e.node(n - x, 0);
            e.append_to(&mut order[1], id, 1);
            e.append_to(&mut terminals[0], id, 0);
        }
        stats.open_nodes = e.nodes as usize - 1;
        for side in 0..2 {
            e.close(side, terminals[side], order[side]);
        }
        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if spirals {
            e.eliminate::<true>(&mut remaining, &mut steps);
        } else {
            e.eliminate::<false>(&mut remaining, &mut steps);
        }"""

    new_form = """        let ordered = L::STRIDE == Narrow::STRIDE && ns > 0 && n > 0 && e.a.len() >= 4 * most + ns;
        let widest = if ordered {
            let (nodes, w) = ordered_lists_narrow(strips_raw, image_order, n, e.a, most);
            e.nodes = nodes;
            stats.open_nodes = nodes as usize - 1;
            w
        } else {
            e.node(0, 0);
            let mut widest = 0;
            for i in 0..ns {
                let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
                e.node(s.width, flat_atom(s.byte));
                widest = widest.max(s.width);
            }
            let (mut terminals, mut order) = ([(0, 0); 2], [(0, 0); 2]);
            let mut x = 0;
            for i in 0..ns {
                let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
                if x < s.from {
                    widest = widest.max(s.from - x);
                    let id = e.node(s.from - x, 0);
                    e.append_to(&mut order[0], id, 0);
                    e.append_to(&mut terminals[1], id, 1);
                }
                e.append_to(&mut order[0], i as u32 + 1, 0);
                x = s.from + s.width;
            }
            if x < n {
                widest = widest.max(n - x);
                let id = e.node(n - x, 0);
                e.append_to(&mut order[0], id, 0);
                e.append_to(&mut terminals[1], id, 1);
            }
            x = 0;
            for &i in image_order.iter() {
                let idx = i as usize;
                let s = Strip::unpack(&strips_raw[3 * idx..3 * idx + 3]);
                if x < s.to {
                    widest = widest.max(s.to - x);
                    let id = e.node(s.to - x, 0);
                    e.append_to(&mut order[1], id, 1);
                    e.append_to(&mut terminals[0], id, 0);
                }
                e.append_to(&mut order[1], i + 1, 1);
                x = s.to + s.width;
            }
            if x < n {
                widest = widest.max(n - x);
                let id = e.node(n - x, 0);
                e.append_to(&mut order[1], id, 1);
                e.append_to(&mut terminals[0], id, 0);
            }
            stats.open_nodes = e.nodes as usize - 1;
            for side in 0..2 {
                e.close(side, terminals[side], order[side]);
            }
            widest
        };
        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if spirals {
            e.eliminate::<true>(&mut remaining, &mut steps);
        } else if ordered {
            e.ordered_reduce_regword(&mut remaining, &mut steps);
        } else {
            e.eliminate::<false>(&mut remaining, &mut steps);
        }"""

    txt = replace_once(txt, old_form, new_form, "ord_regw_pre form")

    old_seal = """                } else {
                    let start = spelling.len();
                    spelling.extend_from_slice(tape.bytes(p, wlen));
                    spelling.push(a as u8);
                    if !long_table.is_empty() {
                        let bytes = &spelling[start..];
                        let idx = long_hash(bytes) as usize & (LONG_TABLE - 1);
                        let old = long_table[idx] as usize;
                        if old != 0
                            && lens[old] == LONG
                            && super::super::long_word(&inline16[old], spelling) == bytes
                        {
                            spelling.truncate(start);
                            old as u32
                        } else {
                            let code = lens.len() as u32;
                            inline16
                                .push(super::super::long_slot(start as u32, spelling.len() as u32));
                            lens.push(LONG);
                            long_table[idx] = code;
                            code
                        }
                    } else {
                        let code = lens.len() as u32;
                        inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
                        lens.push(LONG);
                        code
                    }
                };"""

    new_seal = """                } else {
                    let prefix = tape.bytes(p, wlen);
                    if !long_table.is_empty() {
                        let idx = long_hash_plus(prefix, a as u8) as usize & (LONG_TABLE - 1);
                        let old = long_table[idx] as usize;
                        if old != 0 && lens[old] == LONG {
                            let ob = super::super::long_word(&inline16[old], spelling);
                            if ob.len() == wlen + 1 && ob[wlen] == a as u8 && &ob[..wlen] == prefix {
                                old as u32
                            } else {
                                let start = spelling.len();
                                spelling.extend_from_slice(prefix);
                                spelling.push(a as u8);
                                let code = lens.len() as u32;
                                inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
                                lens.push(LONG);
                                long_table[idx] = code;
                                code
                            }
                        } else {
                            let start = spelling.len();
                            spelling.extend_from_slice(prefix);
                            spelling.push(a as u8);
                            let code = lens.len() as u32;
                            inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
                            lens.push(LONG);
                            long_table[idx] = code;
                            code
                        }
                    } else {
                        let start = spelling.len();
                        spelling.extend_from_slice(prefix);
                        spelling.push(a as u8);
                        let code = lens.len() as u32;
                        inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
                        lens.push(LONG);
                        code
                    }
                };"""

    txt = replace_once(txt, old_seal, new_seal, "ord_regw_pre seal")
    txt += "\n" + sc.CAND_PATCH_HELPERS + "\n"
    osf.write_text(txt)


def apply_tour_and_settlement(src: Path, flags: set[str]) -> None:
    """Install wide-bitmask tour / PackedQuantumV4 and/or earned 8 KiB OSF page settlement."""
    use_r = "R" in flags
    use_wide = "E_WIDE" in flags
    use_pq4_avx2 = "E_PQ4_AVX2" in flags
    use_pq4_safe = "E_PQ4_SAFE" in flags

    if use_pq4_avx2 or use_pq4_safe:
        assert not use_wide and not use_r, "PQ4 standalone comparison does not mix with wide/R here"
        pq = (HERE / "tour_pq4.rs").read_text()
        if use_pq4_safe:
            pq = replace_once(pq, "const PQ4_USE_AVX2: bool = true;", "const PQ4_USE_AVX2: bool = false;", "PQ4_USE_AVX2")
            pq = replace_once(pq, "const PQ4_FAST_P2: bool = true;", "const PQ4_FAST_P2: bool = false;", "PQ4_FAST_P2")
        (src / "open" / "out_tail_tour.rs").write_text(pq)
        return

    if not use_wide and not use_r:
        return

    # Both `E_WIDE` and `R` share `commit.rs` and `tour_wide_settle.rs` (when `R` is absent,
    # `status` stays `Status::Raw` so `st.active()` is always false and settlement never fires).
    shutil.copy2(HERE / "commit.rs", src / "open" / "commit.rs")
    tour = (HERE / "tour_wide_settle.rs").read_text()
    if not use_wide:
        tour = replace_once(
            tour,
            "const USE_WIDE_SPELL: bool = true;",
            "const USE_WIDE_SPELL: bool = false;",
            "USE_WIDE_SPELL",
        )
    (src / "open" / "out_tail_tour.rs").write_text(tour)

    # Expose `mod commit;` in src/open.rs and `pub(crate) fn find_runs` in src/rle.rs.
    rle = src / "rle.rs"
    rle.write_text(replace_once(rle.read_text(), "fn find_runs(rle:", "pub(crate) fn find_runs(rle:", "rle::find_runs"))

    open_rs = src / "open.rs"
    ot = open_rs.read_text()
    ot += "\n#[cfg(feature = \"out-scratch-flat\")]\nmod commit;\n"
    if use_r:
        # Wire `InverseBwt::invert_runs_settled` across ALL public routes (`pooled`, `parallel`, `whole`).
        bwt_rs = src / "bwt.rs"
        bt = bwt_rs.read_text()
        bt = replace_once(
            bt,
            """    fn invert_runs(
        &mut self,
        r: &crate::runs::Runs,
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        k: crate::Kernels,
    ) -> bool {
        let _ = (r, n, orig_ptr, out, k);
        unreachable!("invert_runs on a kernel that doesn't read runs");
    }
}""",
            """    fn invert_runs(
        &mut self,
        r: &crate::runs::Runs,
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        k: crate::Kernels,
    ) -> bool {
        let _ = (r, n, orig_ptr, out, k);
        unreachable!("invert_runs on a kernel that doesn't read runs");
    }

    /// Invert `r` into an owned buffer, optionally completing RLE1 and returning the block CRC-32.
    fn invert_runs_settled(
        &mut self,
        r: &crate::runs::Runs,
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        k: crate::Kernels,
        _rle_runs: &mut Vec<crate::rle::Run>,
    ) -> (bool, Option<u32>) {
        (self.invert_runs(r, n, orig_ptr, out, k), None)
    }
}""",
            "InverseBwt::invert_runs_settled",
        )
        bwt_rs.write_text(bt)

        lib_rs = src / "lib.rs"
        lt = lib_rs.read_text()
        lt = replace_once(
            lt,
            "        let done = s.inverse.invert_runs(&s.runs, n, orig_ptr, &mut out, k);",
            "        let (done, settled_crc) = s.inverse.invert_runs_settled(&s.runs, n, orig_ptr, &mut out, k, &mut s.rle_runs);",
            "decode_owned invert_runs_settled",
        )
        lt = replace_once(
            lt,
            "        let computed = rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k);",
            """        let computed = match settled_crc {
            Some(c) => Ok(c),
            None => rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k),
        };""",
            "decode_owned settled_crc",
        )
        lib_rs.write_text(lt)

        # Override `invert_runs_settled` on `OpenCells` (covers `pooled`, `parallel`, `whole`).
        ot = replace_once(
            ot,
            """    fn invert(&mut self, l: &[u8], c: &[u32; 256], p: u32, out: &mut Vec<u8>) {
        self.fallback.invert(l, c, p, out);
    }""",
            """    #[cfg(all(feature = "out-scratch-flat", not(any(feature = "ideal-rle1", feature = "ideal-construction"))))]
    fn invert_runs_settled(
        &mut self,
        r: &Runs,
        n: usize,
        p: u32,
        out: &mut Vec<u8>,
        k: Kernels,
        runs: &mut Vec<crate::rle::Run>,
    ) -> (bool, Option<u32>) {
        use commit::Status;
        self.open.tour.status = Status::Armed(k);
        std::mem::swap(&mut self.open.tour.runs, runs);
        let ok = self.invert_runs(r, n, p, out, k);
        std::mem::swap(&mut self.open.tour.runs, runs);
        match std::mem::take(&mut self.open.tour.status) {
            Status::Done(sum) => (ok, Some(sum)),
            Status::Rebuild => {
                out.clear();
                (self.invert_runs(r, n, p, out, k), None)
            }
            _ => (ok, None),
        }
    }

    fn invert(&mut self, l: &[u8], c: &[u32; 256], p: u32, out: &mut Vec<u8>) {
        self.fallback.invert(l, c, p, out);
    }""",
            "OpenCells::invert_runs_settled",
        )
    open_rs.write_text(ot)


def stage_arm(arm: str, dest: Path, fat_lto: bool = False) -> Path:
    if arm not in ARMS:
        raise SystemExit(f"Unknown arm {arm!r}. Choices: {', '.join(sorted(ARMS))}")
    flags = ARMS[arm]
    dest.mkdir(parents=True, exist_ok=True)
    for sub in ("src", "examples"):
        p = dest / sub
        if p.exists():
            shutil.rmtree(p)
    shutil.copytree(ROOT / "src", dest / "src")
    shutil.copy2(ROOT / "Cargo.toml", dest / "Cargo.toml")
    shutil.copy2(ROOT / "Cargo.lock", dest / "Cargo.lock")
    (dest / "examples").mkdir()
    shutil.copy2(HERE / "driver.rs", dest / "examples" / "comp_driver.rs")

    # Strip unrelated examples/benches/tests from Cargo.toml, add comp_driver.
    cargo_lines = (dest / "Cargo.toml").read_text().splitlines()
    out_lines = []
    skip = False
    for ln in cargo_lines:
        if ln.startswith(("[[example]]", "[[bench]]", "[[test]]")):
            skip = True
        elif ln.startswith("["):
            skip = False
        if not skip:
            out_lines.append(ln)
    out_lines.append('\n[[example]]\nname = "comp_driver"\npath = "examples/comp_driver.rs"\n')
    cargo_txt = "\n".join(out_lines) + "\n"
    cargo_txt = cargo_txt.replace('crate-type = ["cdylib", "rlib"]', 'crate-type = ["rlib"]')
    if fat_lto:
        if 'lto = ' in cargo_txt:
            import re
            cargo_txt = re.sub(r'lto = "[^"]+"', 'lto = "fat"', cargo_txt)
        else:
            cargo_txt = cargo_txt.replace("[profile.release]\n", '[profile.release]\nlto = "fat"\ncodegen-units = 1\n', 1)
    (dest / "Cargo.toml").write_text(cargo_txt)

    src = dest / "src"
    if "B" in flags or "C1" in flags:
        p3488 = _load_module(
            "patches_3488",
            ROOT / "research/composition-probes/open-first-pass-construction/patches.py",
        )
        if "B" in flags:
            p3488.patch_a4_zerofill_only(src)
        if "C1" in flags:
            p3488.patch_a5_flat_fused(src)
    if "C2" in flags:
        apply_c2_regw(src)
    apply_tour_and_settlement(src, flags)
    return dest


def stage_ab_arm(arm: str, dest: Path) -> Path:
    """Stage committed-only tree under target/ with examples/ab hooked to driver_i9.rs."""
    import subprocess
    if arm not in ARMS:
        raise SystemExit(f"Unknown arm {arm!r}. Choices: {', '.join(sorted(ARMS))}")
    dest = dest.resolve()
    if ROOT / "target" not in dest.parents:
        raise ValueError("stage --ab must target a directory inside target/")
    if dest.exists():
        shutil.rmtree(dest)
    dest.mkdir(parents=True)
    probe_rel = HERE.relative_to(ROOT)
    inputs = (
        "Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "README.md",
        "src", "examples", "tests", "benches",
        "research/composition-probes/cycle-tape-emitter-i9/src",
        "research/composition-probes/open-first-pass-construction/patches.py",
        "research/composition-probes/inline-monoid-flat-elim/standalone_confirm.py",
        str(probe_rel),
    )
    archive = subprocess.check_output(["git", "archive", "HEAD", *inputs], cwd=ROOT)
    subprocess.run(["tar", "-x", "-C", str(dest)], check=True, input=archive)

    flags = ARMS[arm]
    src = dest / "src"
    if "B" in flags or "C1" in flags:
        p3488 = _load_module(
            "patches_3488_ab",
            dest / "research/composition-probes/open-first-pass-construction/patches.py",
        )
        if "B" in flags:
            p3488.patch_a4_zerofill_only(src)
        if "C1" in flags:
            p3488.patch_a5_flat_fused(src)
    if "C2" in flags:
        apply_c2_regw(src)
    apply_tour_and_settlement(src, flags)

    driver = (dest / probe_rel / "driver_i9.rs").read_text()
    ab = dest / "examples" / "ab.rs"
    needle = """    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    marks().read = Some(Instant::now());
    match arm {
        InMemory::Inmem => drain(mibz2::BzReader::parallel_in_memory(data, threads), h, last),
        InMemory::InmemLent => {
            drain_lent(mibz2::BzReader::parallel_in_memory(data, threads), h, last)
        }"""
    replacement = """    if matches!(arm, InMemory::InmemLent) {
        return composed_i9_run(threads, path, h, last);
    }
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    marks().read = Some(Instant::now());
    match arm {
        InMemory::Inmem => drain(mibz2::BzReader::parallel_in_memory(data, threads), h, last),
        InMemory::InmemLent => unreachable!(),"""
    source = ab.read_text()
    if source.count(needle) != 1 or "fn composed_i9_run" in source:
        raise ValueError("unexpected examples/ab.rs dispatch structure")
    ab.write_text(source.replace(needle, replacement, 1) + "\n" + driver)
    return dest


def main() -> None:
    if len(sys.argv) < 3:
        raise SystemExit(f"usage: {sys.argv[0]} <arm> <dest> [--fat-lto | --ab]")
    arm = sys.argv[1]
    dest = Path(sys.argv[2])
    if "--ab" in sys.argv[3:]:
        stage_ab_arm(arm, dest)
        print(f"staged ab {arm} -> {dest}")
    else:
        fat_lto = "--fat-lto" in sys.argv[3:]
        stage_arm(arm, dest, fat_lto=fat_lto)
        print(f"staged {arm} -> {dest} (fat_lto={fat_lto})")


if __name__ == "__main__":
    main()
