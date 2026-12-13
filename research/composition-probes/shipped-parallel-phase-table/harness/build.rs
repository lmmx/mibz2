//! Generates SHA-256-verified, minimally instrumented mirrors of:
//!   1. `src/open.rs` + `src/open/{endpoint,lanes,outq,mux}.rs` (100% safe Rust; zero `unsafe`)
//!      injecting only 4 `std::time::Instant` phase marks inside `OpenCellsOf` / `Kernel` so the
//!      shipped OpenCells kernel's exact Pass 1 (`slot_prep`), `induced` (`induction`), `wire`,
//!      `walk` (`emission`), `failed_attempt`, and `fallback_invert` sub-phases are timed without
//!      modifying any file under `src/`.
//!   2. `research/synthesis/cells-phase-cut-attribution/harness/src/proto.rs` (#2953), converting
//!      its budget `assert!`s into clean `usize::MAX` sentinels so `ProtoKernel` falls back cleanly
//!      to `Segmented` under shipped `Cells` / `LazyCells` gates, and exposing safe timed wrappers.
//!
//! Any upstream drift in any mirrored source file fails the build immediately.

use std::{env, fs, path::Path};

const OPEN_RS: (&str, &str) = (
    "../../../../src/open.rs",
    "9b4477decd44ee57631216849aa131b451822ad31c0019a8d1beeed931108efd",
);
const OPEN_SUBS: &[(&str, &str, &str)] = &[
    (
        "endpoint.rs",
        "../../../../src/open/endpoint.rs",
        "af11a800214aedc95892e0c90e84cdcd156dbfd1b3f3312bd31015125206bdfc",
    ),
    (
        "lanes.rs",
        "../../../../src/open/lanes.rs",
        "c535e28192bc48777616670cef81d91d150c3f0186b576998b069dc84ef3ac1e",
    ),
    (
        "outq.rs",
        "../../../../src/open/outq.rs",
        "c7ad938ed9d73a9604e42c817b487ab379d86c6d06dd58a522f36b3e811afc68",
    ),
    (
        "mux.rs",
        "../../../../src/open/mux.rs",
        "9598881f98f35609ab404f75de8915b0ec62d87eb3401ea76085526b5d7d4116",
    ),
];
const PROTO_2953: (&str, &str) = (
    "../../../synthesis/cells-phase-cut-attribution/harness/src/proto.rs",
    "ed57dc26e4e5ac564cbdcb33baa6d103be038ba75354bc65df471d71c9f5415c",
);

fn replace_once(src: &mut String, needle: &str, replacement: &str, label: &str) {
    let count = src.matches(needle).count();
    assert_eq!(
        count, 1,
        "build.rs anchor `{label}` expected 1 match, found {count}"
    );
    *src = src.replacen(needle, replacement, 1);
}

fn replace_exact(src: &mut String, needle: &str, replacement: &str, expected: usize, label: &str) {
    let count = src.matches(needle).count();
    assert_eq!(
        count, expected,
        "build.rs anchor `{label}` expected {expected} matches, found {count}"
    );
    *src = src.replace(needle, replacement);
}

fn strip_inner_docs(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("//!") {
            out.push_str("//");
            out.push_str(rest);
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

fn read_verified(path: &str, expected_sha: &str) -> String {
    println!("cargo:rerun-if-changed={path}");
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    let got = sha256_hex(text.as_bytes());
    assert_eq!(
        got, expected_sha,
        "pinned source {path} SHA-256 mismatch (got {got}, want {expected_sha})"
    );
    text
}

fn build_open_mirror(out_dir: &Path) {
    let open_dir = out_dir.join("open");
    fs::create_dir_all(&open_dir).unwrap();

    for &(name, path, sha) in OPEN_SUBS {
        let mut text = read_verified(path, sha);
        if name == "endpoint.rs" {
            text = text.replace("pub(in crate::open)", "pub(super)");
        }
        fs::write(open_dir.join(name), text).unwrap();
    }

    let raw = read_verified(OPEN_RS.0, OPEN_RS.1);
    // Trim the `#[cfg(test)]` tail before `mod endpoint;` cleanly: keep up to `mod endpoint;`
    // and emit only the non-test submodules.
    let mut text = strip_inner_docs(&raw);

    // Replace crate imports with mibz2 crate imports.
    replace_once(
        &mut text,
        "use crate::bwt::{InverseBwt, Segmented};\nuse crate::{runs::Runs, Kernels};",
        "use mibz2::bwt::{InverseBwt, Segmented};\nuse mibz2::{runs::Runs, Kernels};\nuse crate::metrics::{BlockRec, RouteKind, record_block};",
        "open_imports",
    );
    replace_exact(
        &mut text,
        "crate::cells::lazy_counts_admit(",
        "crate::kernels::lazy_counts_admit(",
        2,
        "lazy_counts_admit",
    );
    replace_exact(
        &mut text,
        "#[cfg(feature = \"trace\")]\n        crate::trace::mark(crate::trace::Kind::OpenPass1End, crate::trace::NONE);",
        "#[cfg(feature = \"profile\")]\n        mibz2::trace::mark(mibz2::trace::Kind::OpenPass1End, mibz2::trace::NONE);",
        2,
        "trace_open_pass1_end",
    );

    // Strip test-only submodule declarations at the end of src/open.rs so missing test files are not loaded.
    replace_once(
        &mut text,
        "#[cfg(test)]\nmod checks;\n\n#[cfg(test)]\nmod b5;\n\n#[cfg(test)]\nmod dense;\n\n#[cfg(test)]\nmod spirals;",
        "// test-only submodules omitted in T97 harness",
        "omit_test_mods",
    );

    // Add timing fields onto `Kernel` (used only when `profile` feature is enabled).
    replace_once(
        &mut text,
        "    lanes: lanes::Arena,\n}",
        "    lanes: lanes::Arena,\n    t97_t0: Option<std::time::Instant>,\n    t97_slot_prep_ns: u64,\n    t97_induction_ns: u64,\n    t97_wire_ns: u64,\n    t97_emission_ns: u64,\n}",
        "kernel_timer_fields",
    );

    // Instrument `finish`: split `slot_prep` (from t97_t0 to start of `induced`),
    // `induction` (`induced`), and `wire` (after `induced` to end of `finish`).
    replace_once(
        &mut text,
        "        let mut cursors = if INDUCE {\n            #[cfg(feature = \"a6b-endpoint-redesign\")]",
        "        let t97_induce_start = std::time::Instant::now();\n        if let Some(t0) = self.t97_t0 {\n            self.t97_slot_prep_ns = t97_induce_start.duration_since(t0).as_nanos().min(u64::MAX as u128) as u64;\n        }\n        let mut cursors = if INDUCE {\n            #[cfg(feature = \"a6b-endpoint-redesign\")]",
        "open_before_induced",
    );
    replace_once(
        &mut text,
        "        stats.bands = self.bands.len();",
        "        let t97_wire_start = std::time::Instant::now();\n        self.t97_induction_ns = t97_wire_start.duration_since(t97_induce_start).as_nanos().min(u64::MAX as u128) as u64;\n        stats.bands = self.bands.len();",
        "open_after_induced",
    );
    replace_once(
        &mut text,
        "        (stats, mark, bits)\n    }",
        "        self.t97_wire_ns = t97_wire_start.elapsed().as_nanos().min(u64::MAX as u128) as u64;\n        (stats, mark, bits)\n    }",
        "open_after_wire",
    );

    // Instrument `try_run_with`: time `self.walk(...)` as `emission`.
    replace_once(
        &mut text,
        "        self.walk(n, stats.retained, mark, bits, out);\n        Some(stats)",
        "        let t97_walk_start = std::time::Instant::now();\n        self.walk(n, stats.retained, mark, bits, out);\n        self.t97_emission_ns = t97_walk_start.elapsed().as_nanos().min(u64::MAX as u128) as u64;\n        Some(stats)",
        "open_walk_timer",
    );

    // Instrument `OpenCellsOf::invert_runs`, `invert`, `invert_in_place` to record exact route,
    // sub-phase timings, failed-attempt cost before fallback, and fallback cost.
    replace_once(
        &mut text,
        "    fn invert_runs(&mut self, r: &Runs, n: usize, p: u32, out: &mut Vec<u8>, k: Kernels) -> bool {\n        let recs = r.records();\n        if let Some(cap) = Self::cap(recs.len(), n, p) {\n            // Skip the scalar `within_cap` pre-scan on `lazy_counts_admit` blocks\n            // (`0.10 <= r/n < 0.15`): on Wikidata all 30/30 blocks pass the cap, so the\n            // separate scan was pure wasted CPU (+2.63% 8T / +1.52% 10T on 0.5.17 i9,\n            // `5182d546`). `try_run` enforces the exact same `cap` inside Pass 1 and falls\n            // back cleanly to `Segmented` on overflow, preserving identical routes on every\n            // block. Keep `within_cap` in `[0.15, 0.21)` where most off-Wikidata blocks refuse.\n            if cap.m != u32::MAX\n                && !crate::kernels::lazy_counts_admit(recs.len(), n)\n                && !within_cap(recs, p, LIMIT, cap)\n            {\n                #[cfg(test)]\n                {\n                    self.capped += 1;\n                }\n                return self.fallback.invert_runs(r, n, p, out, k);\n            }\n            let ran = self.open.try_run_with::<true, true>(\n                recs,\n                records_injective(recs),\n                n,\n                p,\n                LIMIT,\n                cap,\n                out,\n            );\n            #[cfg(feature = \"census\")]\n            if let Some(c) = &ran {\n                crate::census::record(r.records(), n, p, LIMIT, c);\n            }\n            if ran.is_some() {\n                #[cfg(test)]\n                {\n                    self.opened += 1;\n                }\n                return true;\n            }\n            #[cfg(test)]\n            {\n                self.capped += 1;\n            }\n        }\n        self.fallback.invert_runs(r, n, p, out, k)\n    }\n    fn invert(&mut self, l: &[u8], c: &[u32; 256], p: u32, out: &mut Vec<u8>) {\n        self.fallback.invert(l, c, p, out);\n    }\n    fn invert_in_place(&mut self, l: &mut Vec<u8>, c: &[u32; 256], p: u32) -> bool {
        self.fallback.invert_in_place(l, c, p)
    }
    fn wants_checkpoints(&self) -> bool {
        self.fallback.wants_checkpoints()
    }
    fn invert_checkpointed(
        &mut self,
        l: &[u8],
        c: &[u32; 256],
        checkpoints: &[[u32; 256]],
        p: u32,
        out: &mut Vec<u8>,
    ) {
        self.fallback.invert_checkpointed(l, c, checkpoints, p, out);
    }",
        r#"    fn invert_runs(&mut self, r: &Runs, n: usize, p: u32, out: &mut Vec<u8>, k: Kernels) -> bool {
        let recs = r.records();
        let t0 = std::time::Instant::now();
        if let Some(cap) = Self::cap(recs.len(), n, p) {
            let is_outright = cap.m == u32::MAX;
            let is_lazy_band = !is_outright && crate::kernels::lazy_counts_admit(recs.len(), n);
            if !is_outright && !is_lazy_band && !within_cap(recs, p, LIMIT, cap) {
                let failed_ns = t0.elapsed().as_nanos().min(u64::MAX as u128) as u64;
                let t_fb = std::time::Instant::now();
                let ok = self.fallback.invert_runs(r, n, p, out, k);
                let fb_ns = t_fb.elapsed().as_nanos().min(u64::MAX as u128) as u64;
                record_block(BlockRec {
                    route: RouteKind::FallbackSegCapPrescan,
                    n_rows: n,
                    n_records: recs.len(),
                    slot_prep_ns: 0,
                    induction_ns: 0,
                    wire_ns: 0,
                    emission_ns: 0,
                    failed_attempt_ns: failed_ns,
                    fallback_invert_ns: fb_ns,
                });
                return ok;
            }
            self.open.t97_t0 = Some(t0);
            self.open.t97_slot_prep_ns = 0;
            self.open.t97_induction_ns = 0;
            self.open.t97_wire_ns = 0;
            self.open.t97_emission_ns = 0;
            let ran = self.open.try_run_with::<true, true>(
                recs,
                records_injective(recs),
                n,
                p,
                LIMIT,
                cap,
                out,
            );
            self.open.t97_t0 = None;
            if ran.is_some() {
                let route = if is_outright {
                    RouteKind::OpenOutright
                } else if is_lazy_band {
                    RouteKind::OpenDenseNoPrescan
                } else {
                    RouteKind::OpenDensePrescan
                };
                record_block(BlockRec {
                    route,
                    n_rows: n,
                    n_records: recs.len(),
                    slot_prep_ns: self.open.t97_slot_prep_ns,
                    induction_ns: self.open.t97_induction_ns,
                    wire_ns: self.open.t97_wire_ns,
                    emission_ns: self.open.t97_emission_ns,
                    failed_attempt_ns: 0,
                    fallback_invert_ns: 0,
                });
                return true;
            }
            let failed_ns = t0.elapsed().as_nanos().min(u64::MAX as u128) as u64;
            let t_fb = std::time::Instant::now();
            let ok = self.fallback.invert_runs(r, n, p, out, k);
            let fb_ns = t_fb.elapsed().as_nanos().min(u64::MAX as u128) as u64;
            record_block(BlockRec {
                route: RouteKind::FallbackSegPass1Abort,
                n_rows: n,
                n_records: recs.len(),
                slot_prep_ns: 0,
                induction_ns: 0,
                wire_ns: 0,
                emission_ns: 0,
                failed_attempt_ns: failed_ns,
                fallback_invert_ns: fb_ns,
            });
            return ok;
        }
        let t_fb = std::time::Instant::now();
        let ok = self.fallback.invert_runs(r, n, p, out, k);
        let fb_ns = t_fb.elapsed().as_nanos().min(u64::MAX as u128) as u64;
        record_block(BlockRec {
            route: RouteKind::FallbackSegRunsDirect,
            n_rows: n,
            n_records: recs.len(),
            slot_prep_ns: 0,
            induction_ns: 0,
            wire_ns: 0,
            emission_ns: 0,
            failed_attempt_ns: 0,
            fallback_invert_ns: fb_ns,
        });
        ok
    }
    fn invert(&mut self, l: &[u8], c: &[u32; 256], p: u32, out: &mut Vec<u8>) {
        let t_fb = std::time::Instant::now();
        self.fallback.invert(l, c, p, out);
        let fb_ns = t_fb.elapsed().as_nanos().min(u64::MAX as u128) as u64;
        record_block(BlockRec {
            route: RouteKind::FallbackSegColumn,
            n_rows: l.len(),
            n_records: 0,
            slot_prep_ns: 0,
            induction_ns: 0,
            wire_ns: 0,
            emission_ns: 0,
            failed_attempt_ns: 0,
            fallback_invert_ns: fb_ns,
        });
    }
    fn invert_in_place(&mut self, l: &mut Vec<u8>, c: &[u32; 256], p: u32) -> bool {
        let n = l.len();
        let t_fb = std::time::Instant::now();
        let ok = self.fallback.invert_in_place(l, c, p);
        if ok {
            let fb_ns = t_fb.elapsed().as_nanos().min(u64::MAX as u128) as u64;
            record_block(BlockRec {
                route: RouteKind::FallbackSegColumn,
                n_rows: n,
                n_records: 0,
                slot_prep_ns: 0,
                induction_ns: 0,
                wire_ns: 0,
                emission_ns: 0,
                failed_attempt_ns: 0,
                fallback_invert_ns: fb_ns,
            });
        }
        ok
    }
    fn wants_checkpoints(&self) -> bool {
        self.fallback.wants_checkpoints()
    }
    fn invert_checkpointed(
        &mut self,
        l: &[u8],
        c: &[u32; 256],
        checkpoints: &[[u32; 256]],
        p: u32,
        out: &mut Vec<u8>,
    ) {
        let t_fb = std::time::Instant::now();
        self.fallback.invert_checkpointed(l, c, checkpoints, p, out);
        let fb_ns = t_fb.elapsed().as_nanos().min(u64::MAX as u128) as u64;
        record_block(BlockRec {
            route: RouteKind::FallbackSegColumn,
            n_rows: l.len(),
            n_records: 0,
            slot_prep_ns: 0,
            induction_ns: 0,
            wire_ns: 0,
            emission_ns: 0,
            failed_attempt_ns: 0,
            fallback_invert_ns: fb_ns,
        });
    }"#,
        "open_invert_runs_impl",
    );

    fs::write(open_dir.join("mod.rs"), text).unwrap();
}

fn build_proto_2953_mirror(out_dir: &Path) {
    let raw = read_verified(PROTO_2953.0, PROTO_2953.1);
    let mut text = raw.replace("#![deny(unsafe_op_in_unsafe_fn)]\n", "");
    replace_exact(
        &mut text,
        "assert!(cells < budget);",
        "if cells >= budget { return (0, 0, usize::MAX); }",
        9,
        "proto_cells_budget",
    );
    replace_exact(
        &mut text,
        "assert!(left > 0);",
        "if left == 0 { return (0, 0, usize::MAX); }",
        10,
        "proto_left_budget",
    );
    // Floor guard inside slots_eager and slots_lazy: match src/cells.rs (`letters - 1 > budget`).
    replace_exact(
        &mut text,
        "let letters = cnt.iter().map(|&v| v as usize).sum::<usize>();",
        "let letters = cnt.iter().map(|&v| v as usize).sum::<usize>();\n        if letters == 0 || letters - 1 > budget {\n            self.letters = 0;\n            return;\n        }",
        2,
        "proto_slots_floor",
    );

    // Append clean safe wrappers for E1_phase_outer and L3_phase_outer (untimed & timed).
    text.push_str(
        r#"
impl ProtoKernel {
    pub fn try_eager_e1(
        &mut self,
        recs: &[u16],
        n: usize,
        p: u32,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<usize, u8> {
        self.slots_eager(recs, n, p, budget, out);
        if self.letters == 0 {
            return Err(1); // Floor
        }
        let (word, len, cells) = self.induce_e1::<false>(budget, out);
        if cells == usize::MAX {
            return Err(2); // Budget
        }
        let period = (len & !MARK) as usize;
        if len & MARK == 0 || period == 0 || period > n {
            return Err(3); // Invalid
        }
        self.write_owned(word, len, n, out);
        Ok(cells)
    }

    pub fn try_eager_e1_timed(
        &mut self,
        recs: &[u16],
        n: usize,
        p: u32,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u64, u64, u64, usize), (u8, u64)> {
        let t0 = std::time::Instant::now();
        self.slots_eager(recs, n, p, budget, out);
        if self.letters == 0 {
            return Err((1, t0.elapsed().as_nanos().min(u64::MAX as u128) as u64));
        }
        let t1 = std::time::Instant::now();
        let slot_ns = t1.duration_since(t0).as_nanos().min(u64::MAX as u128) as u64;
        let (word, len, cells) = self.induce_e1::<false>(budget, out);
        if cells == usize::MAX {
            return Err((2, t0.elapsed().as_nanos().min(u64::MAX as u128) as u64));
        }
        let period = (len & !MARK) as usize;
        if len & MARK == 0 || period == 0 || period > n {
            return Err((3, t0.elapsed().as_nanos().min(u64::MAX as u128) as u64));
        }
        let t2 = std::time::Instant::now();
        let ind_ns = t2.duration_since(t1).as_nanos().min(u64::MAX as u128) as u64;
        self.write_owned(word, len, n, out);
        let emit_ns = t2.elapsed().as_nanos().min(u64::MAX as u128) as u64;
        Ok((slot_ns, ind_ns, emit_ns, cells))
    }

    pub fn try_lazy_l3(
        &mut self,
        recs: &[u16],
        n: usize,
        p: u32,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<usize, u8> {
        self.slots_lazy(recs, n, p, budget, out);
        if self.letters == 0 {
            return Err(1); // Floor
        }
        let (word, len, cells) = self.induce_l3_phase_outer(budget, out);
        if cells == usize::MAX {
            return Err(2); // Budget
        }
        let period = (len & !MARK) as usize;
        if len & MARK == 0 || period == 0 || period > n {
            return Err(3); // Invalid
        }
        self.write_owned(word, len, n, out);
        Ok(cells)
    }

    pub fn try_lazy_l3_timed(
        &mut self,
        recs: &[u16],
        n: usize,
        p: u32,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u64, u64, u64, usize), (u8, u64)> {
        let t0 = std::time::Instant::now();
        self.slots_lazy(recs, n, p, budget, out);
        if self.letters == 0 {
            return Err((1, t0.elapsed().as_nanos().min(u64::MAX as u128) as u64));
        }
        let t1 = std::time::Instant::now();
        let slot_ns = t1.duration_since(t0).as_nanos().min(u64::MAX as u128) as u64;
        let (word, len, cells) = self.induce_l3_phase_outer(budget, out);
        if cells == usize::MAX {
            return Err((2, t0.elapsed().as_nanos().min(u64::MAX as u128) as u64));
        }
        let period = (len & !MARK) as usize;
        if len & MARK == 0 || period == 0 || period > n {
            return Err((3, t0.elapsed().as_nanos().min(u64::MAX as u128) as u64));
        }
        let t2 = std::time::Instant::now();
        let ind_ns = t2.duration_since(t1).as_nanos().min(u64::MAX as u128) as u64;
        self.write_owned(word, len, n, out);
        let emit_ns = t2.elapsed().as_nanos().min(u64::MAX as u128) as u64;
        Ok((slot_ns, ind_ns, emit_ns, cells))
    }
}
"#,
    );

    fs::write(out_dir.join("proto_2953.rs"), text).unwrap();
}

fn main() {
    let out_dir = Path::new(&env::var("OUT_DIR").unwrap()).to_path_buf();
    build_open_mirror(&out_dir);
    build_proto_2953_mirror(&out_dir);
}

/// SHA-256 (FIPS 180-4) with zero external build dependencies.
fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    let bits = (data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits.to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(chunk[4 * i..4 * i + 4].try_into().unwrap());
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7]
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [
                t1.wrapping_add(t2),
                v[0],
                v[1],
                v[2],
                v[3].wrapping_add(t1),
                v[4],
                v[5],
                v[6],
            ];
        }
        for i in 0..8 {
            h[i] = h[i].wrapping_add(v[i]);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}
