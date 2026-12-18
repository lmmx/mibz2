#!/usr/bin/env python3
"""Private staged 0.5.31 builds for `monoid-direct` (#3503 follow-up).

Zero edits to root `src/`, `Cargo.toml`, `Cargo.lock`, or `bench/workstation-queue.txt`.
Builds isolated zero-dispatch release binaries under `target/monoid-direct/`.
"""
from __future__ import annotations

import argparse
import hashlib
import importlib.util
import os
import shutil
import subprocess as sp
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
PARENT = HERE.parent
ROOT = HERE.parents[3]
DEST = ROOT / "target" / "monoid-direct"

ARMS = ("stock", "spell", "project", "monoid", "monoid_sd", "monoid_sd_v2")
WIKI = ROOT / "corpora" / "wikidata.bz2"
X4 = WIKI.with_name("wikidata_x4.bz2")
OUTPUT = {
    WIKI: "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf",
    X4: "02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf",
}
WS_B3MOVUPS_SHA = "8d4b9feb2b62e34ce643db0aef153a123dfca806b9360b4f9b3b43e16ab28fdc"


def sha(path: Path) -> str:
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def replace_once(text: str, old: str, new: str, label: str) -> str:
    cnt = text.count(old)
    if cnt != 1:
        raise RuntimeError(f"{label}: expected 1 occurrence, found {cnt}")
    return text.replace(old, new, 1)


def edit(path: Path, *pairs: tuple[str, str]) -> None:
    txt = path.read_text()
    for old, new in pairs:
        txt = replace_once(txt, old, new, f"{path.name}: {old[:65]}")
    path.write_text(txt)


def _load_module(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    assert spec and spec.loader
    spec.loader.exec_module(mod)
    return mod


def _copy_base_tree(out: Path, fat_lto: bool = True) -> Path:
    if out.exists():
        shutil.rmtree(out)
    out.mkdir(parents=True)
    shutil.copytree(ROOT / "src", out / "src")
    shutil.copy2(ROOT / "Cargo.lock", out / "Cargo.lock")
    shutil.copy2(ROOT / "README.md", out / "README.md")
    cargo = (ROOT / "Cargo.toml").read_text()
    # Remove [[bench]] / [[example]] sections that refer to uncopied files.
    lines = cargo.splitlines(keepends=True)
    kept = []
    skip = False
    for line in lines:
        stripped = line.strip()
        if stripped.startswith("[[example]]") or stripped.startswith("[[bench]]") or stripped.startswith("[[test]]"):
            skip = True
            continue
        if skip and stripped.startswith("["):
            skip = False
        if not skip:
            kept.append(line)
    cargo = "".join(kept)
    if fat_lto and 'lto = "fat"' not in cargo:
        cargo = replace_once(
            cargo,
            "[profile.release]",
            '[profile.release]\nlto = "fat"',
            "Cargo.toml profile.release",
        )
    (out / "Cargo.toml").write_text(cargo)
    return out / "src"


def _patch_monoid_open(src: Path, with_sd: bool, census: bool, v2: bool = False) -> None:
    shutil.copy2(
        HERE / ("monoid_tour_v2.rs" if v2 else "monoid_tour.rs"),
        src / "open" / "monoid_tour.rs",
    )

    if with_sd:
        surv = _load_module(
            "cross_stage",
            ROOT / "research/composition-probes/cross-stage-whole-output-survival/stage.py",
        )
        assert sha(surv.WS_B3MOVUPS) == WS_B3MOVUPS_SHA
        surv.patch_c_and_e(src, with_c=False, with_e=True)
        # Make SelfDesc16 lazy-default and safe when swapped with an empty recycled Vec.
        edit(
            src / "open" / "ws_b3movups.rs",
            (
                """impl Default for SelfDesc16 {
    fn default() -> Self {
        let mut slot16 = vec![[0u8; INLINE]; 256];
        for (b, s) in slot16.iter_mut().enumerate() {
            s[0] = b as u8;
            s[15] = 1;
        }
        Self {
            active: false,
            slot16,
            long_spans: Vec::new(),
            cut_long: 256,
            total_codes: 256,
        }
    }
}

impl SelfDesc16 {
    #[inline(always)]
    pub(in crate::open) fn reset_for_block(&mut self) {
        self.active = false;
        self.slot16.truncate(256);
        self.long_spans.clear();
        self.cut_long = 256;
        self.total_codes = 256;
    }""",
                """impl Default for SelfDesc16 {
    fn default() -> Self {
        Self {
            active: false,
            slot16: Vec::new(),
            long_spans: Vec::new(),
            cut_long: 256,
            total_codes: 256,
        }
    }
}

impl SelfDesc16 {
    #[inline(always)]
    pub(in crate::open) fn reset_for_block(&mut self) {
        self.active = false;
        if self.slot16.len() < 256 {
            self.slot16.resize(256, [0u8; INLINE]);
            for (b, s) in self.slot16[..256].iter_mut().enumerate() {
                s[0] = b as u8;
                s[15] = 1;
            }
        } else {
            self.slot16.truncate(256);
        }
        self.long_spans.clear();
        self.cut_long = 256;
        self.total_codes = 256;
    }""",
            ),
        )

    meta_ty = "Vec<u32>" if v2 else "Vec<u16>"
    open_rs = src / "open.rs"
    edit(
        open_rs,
        (
            '#[cfg(feature = "out-scratch-flat")]\nmod out_tail_tour;',
            '#[cfg(feature = "out-scratch-flat")]\nmod out_tail_tour;\npub(crate) mod monoid_tour;',
        ),
        (
            '    #[cfg(feature = "out-scratch-flat")]\n    tour: out_tail_tour::Arena,',
            f'    #[cfg(feature = "out-scratch-flat")]\n    tour: out_tail_tour::Arena,\n    word_meta: {meta_ty},',
        ),
        (
            """        // the walk's buffer, `n` bytes and its copies' 16: the queues' until the walk
        out.resize(n as usize + INLINE, 0);
        #[cfg(feature = "ideal-construction")]
        if let Some((lo, hi)) = crate::ideal::construction::keep_interval(records, n, p) {
            return self.construct_in::<INDUCE, QUEUE>(records, n, p, limit, lo, hi, &mut out[..]);
        }
        let (f, ns, heads, over) = if QUEUE && injective && limit == LIMIT {
            self.construct_first_slot8(records, p, cap, &mut out[..])
        } else {
            let mut pass = self.begin(&mut out[..], cap.m, cap.strips);
            maximal(records, |c, pos, width| {
                pass.take::<QUEUE>(c, pos, width, p, limit)
            });
            let ns = pass.ns;
            let (f, heads, over) = (pass.f, pass.queues.heads(), pass.queues.over());
            #[cfg(test)]
            {
                self.spill.taken = pass.queues.chunks();
            }
            (f, ns, heads, over)
        };
        if over || f.m > cap.m || ns > cap.strips {
            return None;
        }
        #[cfg(feature = "trace")]
        crate::trace::mark(crate::trace::Kind::OpenPass1End, crate::trace::NONE);
        #[cfg(feature = "out-scratch-flat")]
        let queues = &mut out[..];
        #[cfg(not(feature = "out-scratch-flat"))]
        let queues = &out[..];
        Some(self.finish::<INDUCE, QUEUE>(&f, ns, records, n, p, limit, queues, &heads))""",
            """        // Keep worker-local scratch_out high-water mark so small blocks never force
        // subsequent large blocks to zero-fill 900 KiB repeatedly.
        let need = n as usize + INLINE;
        if out.len() < need {
            out.resize(need, 0);
        }
        let out_slice = &mut out[..need];
        #[cfg(feature = "ideal-construction")]
        if let Some((lo, hi)) = crate::ideal::construction::keep_interval(records, n, p) {
            return self.construct_in::<INDUCE, QUEUE>(records, n, p, limit, lo, hi, out_slice);
        }
        let (f, ns, heads, over) = if QUEUE && injective && limit == LIMIT {
            self.construct_first_slot8(records, p, cap, out_slice)
        } else {
            let mut pass = self.begin(out_slice, cap.m, cap.strips);
            maximal(records, |c, pos, width| {
                pass.take::<QUEUE>(c, pos, width, p, limit)
            });
            let ns = pass.ns;
            let (f, heads, over) = (pass.f, pass.queues.heads(), pass.queues.over());
            #[cfg(test)]
            {
                self.spill.taken = pass.queues.chunks();
            }
            (f, ns, heads, over)
        };
        if over || f.m > cap.m || ns > cap.strips {
            return None;
        }
        #[cfg(feature = "trace")]
        crate::trace::mark(crate::trace::Kind::OpenPass1End, crate::trace::NONE);
        #[cfg(feature = "out-scratch-flat")]
        let queues = out_slice;
        #[cfg(not(feature = "out-scratch-flat"))]
        let queues = &*out_slice;
        Some(self.finish::<INDUCE, QUEUE>(&f, ns, records, n, p, limit, queues, &heads))""",
        ),
    )

    if with_sd:
        swap_in = """        std::mem::swap(&mut self.open.inline16, &mut tour.inline16);
        std::mem::swap(&mut self.open.lens, &mut tour.lens);
        std::mem::swap(&mut self.open.spelling, &mut tour.spelling);
        std::mem::swap(&mut self.open.strat.slot16, &mut tour.sd_slot16);
        std::mem::swap(&mut self.open.strat.long_spans, &mut tour.sd_long_spans);"""
        swap_out = """        std::mem::swap(&mut self.open.inline16, &mut tour.inline16);
        std::mem::swap(&mut self.open.lens, &mut tour.lens);
        std::mem::swap(&mut self.open.spelling, &mut tour.spelling);
        std::mem::swap(&mut self.open.strat.slot16, &mut tour.sd_slot16);
        std::mem::swap(&mut self.open.strat.long_spans, &mut tour.sd_long_spans);
        tour.sd_active = self.open.strat.active;
        tour.sd_cut_long = self.open.strat.cut_long;
        tour.sd_total_codes = self.open.strat.total_codes;"""
        swap_back = """        std::mem::swap(&mut self.open.inline16, &mut tour.inline16);
        std::mem::swap(&mut self.open.lens, &mut tour.lens);
        std::mem::swap(&mut self.open.spelling, &mut tour.spelling);
        std::mem::swap(&mut self.open.strat.slot16, &mut tour.sd_slot16);
        std::mem::swap(&mut self.open.strat.long_spans, &mut tour.sd_long_spans);"""
        num_codes_expr = "if self.open.strat.active { self.open.strat.total_codes } else { self.open.lens.len() }"
    else:
        swap_in = """        std::mem::swap(&mut self.open.inline16, &mut tour.inline16);
        std::mem::swap(&mut self.open.lens, &mut tour.lens);
        std::mem::swap(&mut self.open.spelling, &mut tour.spelling);"""
        swap_out = """        std::mem::swap(&mut self.open.inline16, &mut tour.inline16);
        std::mem::swap(&mut self.open.lens, &mut tour.lens);
        std::mem::swap(&mut self.open.spelling, &mut tour.spelling);
        tour.sd_active = false;"""
        swap_back = swap_in
        num_codes_expr = "self.open.lens.len()"

    census_log = (
        """                    crate::probe::log(1, 1);
                    crate::probe::log(2, n);
                    crate::probe::log(3, expanded);
                    crate::probe::log(4, tour.num_pages);
                    crate::probe::log(5, tour.edits.len());
                    crate::probe::log(10, mstats.fast4_codes);
                    crate::probe::log(11, mstats.inert1_codes);
                    crate::probe::log(12, mstats.lit1_codes);
                    crate::probe::log(13, mstats.slow_codes);"""
        if census
        else "                    let _ = mstats;"
    )

    bridge = f"""
pub(crate) enum DeferredOutcome {{
    Deferred(usize),
    Raw,
    Failed,
}}

impl<const FORCED: bool> OpenCellsOf<FORCED> {{
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn plan_deferred(
        &mut self,
        r: &Runs,
        n: usize,
        p: u32,
        scratch_out: &mut Vec<u8>,
        pre_out: &mut Vec<u8>,
        tour: &mut monoid_tour::DeferredTour,
        k: Kernels,
    ) -> DeferredOutcome {{
        let recs = r.records();
        let Some(cap) = Self::cap(recs.len(), n, p) else {{
            pre_out.reserve(n.saturating_sub(pre_out.len()));
            return if self.fallback.invert_runs(r, n, p, pre_out, k) && pre_out.len() == n {{
                DeferredOutcome::Raw
            }} else {{
                DeferredOutcome::Failed
            }};
        }};
        if cap.m != u32::MAX
            && !crate::cells::lazy_counts_admit(recs.len(), n)
            && !within_cap(recs, p, LIMIT, cap)
        {{
            pre_out.reserve(n.saturating_sub(pre_out.len()));
            return if self.fallback.invert_runs(r, n, p, pre_out, k) && pre_out.len() == n {{
                DeferredOutcome::Raw
            }} else {{
                DeferredOutcome::Failed
            }};
        }}
{swap_in}
        let built = self.open.construct_and_record::<true, true>(
            recs,
            records_injective(recs),
            n as u32,
            p,
            LIMIT,
            cap,
            scratch_out,
        );
        let Some((stats, mark, bits)) = built else {{
{swap_back}
            pre_out.reserve(n.saturating_sub(pre_out.len()));
            return if self.fallback.invert_runs(r, n, p, pre_out, k) && pre_out.len() == n {{
                DeferredOutcome::Raw
            }} else {{
                DeferredOutcome::Failed
            }};
        }};
        let eligible = self.open.predecessor.is_none() && self.open.extra.is_empty();
        let num_codes = {num_codes_expr};
        if eligible
            && monoid_tour::run_u16_pages(
                &mut self.open.edges[..stats.retained],
                mark,
                bits,
                num_codes,
                tour,
            )
        {{
{swap_out}
            if let Some((expanded, mstats)) =
                monoid_tour::monoid_project(tour, n, &mut self.open.word_meta)
            {{
{census_log}
                return DeferredOutcome::Deferred(expanded);
            }}
{swap_back}
        }}
        pre_out.reserve(n.saturating_sub(pre_out.len()));
        self.open.walk(n, stats.retained, mark, bits, pre_out);
        if pre_out.len() == n {{
            DeferredOutcome::Raw
        }} else {{
            DeferredOutcome::Failed
        }}
    }}
}}
"""
    with open_rs.open("a") as f:
        f.write(bridge)


def _patch_monoid_contiguous(src: Path, census: bool) -> None:
    c = src / "placed" / "contiguous.rs"
    census_plan = "        crate::probe::log(0, 1);\n" if census else ""
    census_raw_fb = (
        """        crate::probe::log(6, 1);
        crate::probe::log(7, buf.pre.len());
        crate::probe::log(15, buf.pre.len());
"""
        if census
        else ""
    )
    census_fast_handoff = "                        crate::probe::log(8, 1);\n" if census else ""
    census_queued_handoff = "                        crate::probe::log(9, 1);\n" if census else ""
    census_placed = "        crate::probe::log(14, dst.len());\n" if census else ""

    edit(
        c,
        (
            """#[derive(Default)]
struct Buffer {
    pre: Vec<u8>,
    runs: Vec<Run>,
}""",
            """#[derive(Default)]
struct Buffer {
    pre: Vec<u8>,
    other: Vec<u8>,
    small: bool,
    runs: Vec<Run>,
    tour: crate::open::monoid_tour::DeferredTour,
    is_deferred: bool,
}""",
        ),
        (
            """#[derive(Default)]
struct Decoder {
    scratch: Scratch<OpenCells>,
    scan: ScanScratch,
    syms: SymBuf,
}""",
            """#[derive(Default)]
struct Decoder {
    scratch: Scratch<OpenCells>,
    scan: ScanScratch,
    syms: SymBuf,
    scratch_out: Vec<u8>,
}""",
        ),
        (
            """        let s = &mut self.scratch;
        let ptr = b.orig_ptr;
        if s.inverse.reads_runs() && runs::takes_runs_compact(&b) {
            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;
            if ptr as usize >= n {
                return None;
            }
            buf.pre.reserve(n.saturating_sub(buf.pre.len()));
            if !s.inverse.invert_runs(&s.runs, n, ptr, &mut buf.pre, k) || buf.pre.len() != n {
                return None;
            }
        } else {
            let n = mtf::mtf_compact(&b, &mut s.ll, &mut s.counts, k).ok()?;
            if ptr as usize >= n {
                return None;
            }
            if s.inverse.invert_in_place(&mut s.ll, &s.counts, ptr) {
                mem::swap(&mut buf.pre, &mut s.ll);
            } else {
                s.inverse.invert(&s.ll, &s.counts, ptr, &mut buf.pre);
            }
            if buf.pre.len() != n {
                return None;
            }
        }
        self.syms = b.syms;
        let len = rle::plan(&buf.pre, &mut buf.runs, k).ok()?;
        Some(Plan {
            end: br.bit_pos(),
            level,
            len,
            crc: b.crc,
        })""",
            f"""        let s = &mut self.scratch;
        let ptr = b.orig_ptr;
        let len = if s.inverse.reads_runs() && runs::takes_runs_compact(&b) {{
            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;
            if ptr as usize >= n {{
                return None;
            }}
            buf.select(n);
            match s.inverse.plan_deferred(
                &s.runs,
                n,
                ptr,
                &mut self.scratch_out,
                &mut buf.pre,
                &mut buf.tour,
                k,
            ) {{
                crate::open::DeferredOutcome::Deferred(expanded) => {{
                    buf.is_deferred = true;
                    expanded
                }}
                crate::open::DeferredOutcome::Raw => {{
                    buf.is_deferred = false;
{census_raw_fb}                    rle::plan(&buf.pre, &mut buf.runs, k).ok()?
                }}
                crate::open::DeferredOutcome::Failed => return None,
            }}
        }} else {{
            let n = mtf::mtf_compact(&b, &mut s.ll, &mut s.counts, k).ok()?;
            if ptr as usize >= n {{
                return None;
            }}
            buf.is_deferred = false;
            buf.select(n);
            if s.inverse.invert_in_place(&mut s.ll, &s.counts, ptr) {{
                if buf.small && s.ll.capacity() > 4096 {{
                    buf.pre.clear();
                    buf.pre.extend_from_slice(&s.ll);
                }} else {{
                    mem::swap(&mut buf.pre, &mut s.ll);
                }}
            }} else {{
                s.inverse.invert(&s.ll, &s.counts, ptr, &mut buf.pre);
            }}
            if buf.pre.len() != n {{
                return None;
            }}
{census_raw_fb}            rle::plan(&buf.pre, &mut buf.runs, k).ok()?
        }};
        self.syms = b.syms;
{census_plan}        Some(Plan {{
            end: br.bit_pos(),
            level,
            len,
            crc: b.crc,
        }})""",
        ),
        (
            """impl Buffer {
    fn finish(&self, dst: &mut [u8], k: Kernels) -> Option<u32> {
        // A literal block is already contiguous. Read the CRC from hot""",
            f"""impl Buffer {{
    fn select(&mut self, n: usize) {{
        if (n <= 4096) != self.small {{
            mem::swap(&mut self.pre, &mut self.other);
            self.small = !self.small;
        }}
    }}

    fn finish(&self, dst: &mut [u8], k: Kernels) -> Option<u32> {{
{census_placed}        if self.is_deferred {{
            return crate::open::monoid_tour::spell_direct_dst(&self.tour, dst, k);
        }}
        // A literal block is already contiguous. Read the CRC from hot""",
        ),
        (
            """                Work::Plan(i, mut buf) => {
                    let plan = decoder.plan(data, bits[i], levels[i], &mut buf, k)?;
                    let mut st = self.state.lock().unwrap();
                    st.plans[i] = Some(plan);
                    st.pending[i] = Some(buf);
                    if i == st.front {
                        self.moved.notify_all();
                    }
                }""",
            f"""                Work::Plan(i, mut buf) => {{
                    let plan = decoder.plan(data, bits[i], levels[i], &mut buf, k)?;
                    let immediate = {{
                        let mut st = self.state.lock().unwrap();
                        st.plans[i] = Some(plan);
                        if i == st.front && !st.failed && st.need == 0 && plan.len <= st.tail.len()
                        {{
                            let (dst, tail) = mem::take(&mut st.tail).split_at_mut(plan.len);
                            st.tail = tail;
                            st.front += 1;
                            self.moved.notify_all();
{census_fast_handoff}                            Some((buf, dst, plan.crc))
                        }} else {{
                            st.pending[i] = Some(buf);
                            if i == st.front {{
                                self.moved.notify_all();
                            }}
{census_queued_handoff}                            None
                        }}
                    }};
                    if let Some((buf, dst, stored)) = immediate {{
                        if buf.finish(dst, k)? != stored {{
                            return None;
                        }}
                        self.state.lock().unwrap().free.push(buf);
                    }}
                }}""",
        ),
    )


def stage_arm(arm: str, census: bool = False, with_driver: bool = True) -> Path:
    if arm not in ARMS:
        raise ValueError(f"Unknown arm: {arm}")
    tag = arm + ("-census" if census else "") + ("" if with_driver else "-lib")
    out = DEST / tag

    if arm == "project":
        sys.path.insert(0, str(PARENT))
        try:
            old_stage = _load_module("old_stage", PARENT / "stage.py")
            old_stage.stage_arm("full_wide", out, fat_lto=True)
            shutil.copy2(ROOT / "README.md", out / "README.md")
            conn = _load_module("old_connect", PARENT / "connect.py")
            conn.bridge(out / "src", True, False)
            src = out / "src"
        finally:
            if str(PARENT) in sys.path:
                sys.path.remove(str(PARENT))
    else:
        src = _copy_base_tree(out, fat_lto=True)
        if arm == "spell":
            surv = _load_module(
                "cross_stage",
                ROOT / "research/composition-probes/cross-stage-whole-output-survival/stage.py",
            )
            assert sha(surv.WS_B3MOVUPS) == WS_B3MOVUPS_SHA
            surv.patch_c_and_e(src, with_c=False, with_e=True)
        elif arm == "monoid":
            _patch_monoid_open(src, with_sd=False, census=census)
            _patch_monoid_contiguous(src, census=census)
        elif arm == "monoid_sd":
            _patch_monoid_open(src, with_sd=True, census=census, v2=False)
            _patch_monoid_contiguous(src, census=census)
        elif arm == "monoid_sd_v2":
            _patch_monoid_open(src, with_sd=True, census=census, v2=True)
            _patch_monoid_contiguous(src, census=census)

    if with_driver:
        edit(
            src / "placed" / "contiguous" / "budget.rs",
            (
                "    Some((dst, shape.workers))",
                "    crate::probe::WIDTH.store(shape.workers, std::sync::atomic::Ordering::Relaxed);\n    Some((dst, shape.workers))",
            ),
        )
        shutil.copy2(HERE / "driver.rs", src / "probe.rs")
        with (src / "lib.rs").open("a") as f:
            f.write("\nmod probe;\nfn main() { probe::main() }\n")
    return out


def build_arm(arm: str, census: bool = False) -> Path:
    out = stage_arm(arm, census=census, with_driver=True)
    exe = out / "probe"
    extra = ["--cfg", "census_monoid"] if census else []
    sp.run(
        [
            "rustc",
            "--edition=2021",
            "--cfg",
            'feature="out-scratch-flat"',
            *extra,
            "-Copt-level=3",
            "-Clto=fat",
            "-Ccodegen-units=1",
            "--crate-name",
            "mibz2",
            "src/lib.rs",
            "-o",
            str(exe),
        ],
        cwd=out,
        check=True,
        env={**os.environ, "CARGO_PKG_VERSION": "0.5.31"},
    )
    print(f"{out.name}\tbinary\t{sha(exe)}", flush=True)
    return exe


def dump(exe: Path, path: Path, route: str) -> tuple[str, dict[str, int]]:
    with sp.Popen([str(exe), str(path), route, "dump"], stdout=sp.PIPE, stderr=sp.PIPE) as child:
        assert child.stdout is not None and child.stderr is not None
        digest = hashlib.file_digest(child.stdout, "sha256").hexdigest()
        msg = child.stderr.read().decode().strip()
        assert child.wait() == 0, msg
    return digest, {k: int(v) for k, v in (s.split("\t") for s in msg.splitlines() if "\t" in s)}


def witness(arm: str) -> None:
    exe = build_arm(arm, census=True)
    digest, stats = dump(exe, X4, "service")
    print(f"{arm}\toutput\t{digest}")
    for k, v in stats.items():
        print(f"{arm}\t{k}\t{v}")
    assert digest == OUTPUT[X4], f"digest mismatch: {digest}"
    assert stats["width"] == 10, stats
    assert stats["placed_bytes"] == 838_800_784, stats
    assert stats["plans"] == 1724, stats
    assert stats["deferred_blocks"] == 932, stats
    assert stats["deferred_edits"] == 48104, stats
    assert stats["buf_pre_bytes_written"] == 35_580, stats


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("action", choices=["stage-lib", "build", "witness"])
    ap.add_argument("arms", nargs="+", choices=ARMS)
    args = ap.parse_args()
    for a in args.arms:
        if args.action == "stage-lib":
            p = stage_arm(a, census=False, with_driver=False)
            print(f"staged lib: {p}")
        elif args.action == "build":
            build_arm(a, census=False)
        else:
            witness(a)
