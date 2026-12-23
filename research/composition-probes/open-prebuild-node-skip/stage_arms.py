#!/usr/bin/env python3
"""Stage the unified 5-arm source tree (Q, H, R1, R1H, R2H) from Qbase pin c85b6d2c.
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
        sys.exit(f"stage_arms: {what}: expected 1 match, found {n}")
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

    # 2. Expose budget + qwb_attempt_with_fallback (exact fallback to decode_parallel_shaped)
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

pub fn qwb_attempt_with_fallback(data: &[u8], workers: usize) -> Result<(Vec<u8>, usize), Error> {
    if let Some(out) = attempt_budget(data, workers, MAX_OUTPUT) {
        return Ok(out);
    }
    crate::decode_parallel_shaped(data, workers, crate::whole::Shape::for_input(data.len()))
        .map(|out| (out, 0))
}""",
            "qwb_attempt_with_fallback",
        )
    )

    # 3. Add PruneScratch field to Endpoint in src/open/endpoint.rs
    ep = dest / "src/open/endpoint.rs"
    ept = ep.read_text()
    ept = sub(
        ept,
        """pub(super) struct Endpoint {
    stack: Vec<u32>,""",
        """pub(super) struct Endpoint {
    stack: Vec<u32>,
    #[cfg(any(arm_R1, arm_R1H, arm_R2H, arm_R1G))]
    pub(super) prune: out_scratch_flat::PruneScratch,""",
        "Endpoint prune scratch field",
    )
    ep.write_text(ept)

    # 4. Append arms_impl.rs and stage_diag hooks to src/open/endpoint/out_scratch_flat.rs
    osf = dest / "src/open/endpoint/out_scratch_flat.rs"
    osft = osf.read_text()
    osft = sub(
        osft,
        """        let res = if self.wide(ns) {
            self.induced_out_scratch_flat_with::<Wide>(ns, n, thin, stats, most, scratch_out)
        } else {
            self.induced_out_scratch_flat_with::<Narrow>(ns, n, thin, stats, most, scratch_out)
        };""",
        """        let res = if self.wide(ns) {
            self.induced_out_scratch_flat_with::<Wide>(ns, n, thin, stats, most, scratch_out)
        } else {
            #[cfg(any(arm_H, arm_R1, arm_R1H, arm_R2H, arm_R1G))]
            {
                self.induced_arm_narrow(ns, n, thin, stats, most, scratch_out)
                    .or_else(|| {
                        #[cfg(stage_diag)]
                        crate::open::stage_diag::FALLBACKS
                            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        self.rle_meta.reset();
                        self.bands.clear();
                        self.spelling.clear();
                        self.induced_out_scratch_flat_with::<Narrow>(ns, n, thin, stats, most, scratch_out)
                    })
            }
            #[cfg(not(any(arm_H, arm_R1, arm_R1H, arm_R2H, arm_R1G)))]
            self.induced_out_scratch_flat_with::<Narrow>(ns, n, thin, stats, most, scratch_out)
        };""",
        "dispatch induced_arm_narrow",
    )
    # Add stage_diag marks inside stock induced_out_scratch_flat_with for control Q attribution
    cut = osft.index("    fn induced_out_scratch_flat_with<L: Links>(")
    head, tail = osft[:cut], osft[cut:]
    tail = sub(
        tail,
        """        let tape = FlatSlice::create(scratch_out)?;""",
        """        #[cfg(stage_diag)]
        let t_build = std::time::Instant::now();
        let tape = FlatSlice::create(scratch_out)?;""",
        "diag stock t_build",
    )
    tail = sub(
        tail,
        """        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;""",
        """        #[cfg(stage_diag)]
        {
            crate::open::stage_diag::DISCOVER_BUILD_NS
                .fetch_add(t_build.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
            crate::open::stage_diag::NODES_TOTAL
                .fetch_add(stats.open_nodes as u64, std::sync::atomic::Ordering::Relaxed);
        }
        #[cfg(stage_diag)]
        let t_elim = std::time::Instant::now();
        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;""",
        "diag stock t_elim",
    )
    tail = sub(
        tail,
        """        stats.steps = steps;
        if e.tape.failed {
            return None;
        }
        e.assign_bottom(stats.retained as u32);""",
        """        stats.steps = steps;
        #[cfg(stage_diag)]
        {
            crate::open::stage_diag::ELIM_NS
                .fetch_add(t_elim.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
            crate::open::stage_diag::STEPS_TOTAL
                .fetch_add(steps as u64, std::sync::atomic::Ordering::Relaxed);
        }
        if e.tape.failed {
            return None;
        }
        #[cfg(stage_diag)]
        let t_rel = std::time::Instant::now();
        e.assign_bottom(stats.retained as u32);
        #[cfg(stage_diag)]
        crate::open::stage_diag::RELEASE_NS
            .fetch_add(t_rel.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
        #[cfg(stage_diag)]
        let t_seal = std::time::Instant::now();""",
        "diag stock t_rel/t_seal",
    )
    tail = sub(
        tail,
        """        if collect_meta {
            rle_meta.valid = true;
        }

        Some(cursors)""",
        """        if collect_meta {
            rle_meta.valid = true;
        }
        #[cfg(stage_diag)]
        {
            crate::open::stage_diag::SEAL_NS
                .fetch_add(t_seal.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
            crate::open::stage_diag::BLOCKS
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }

        Some(cursors)""",
        "diag stock seal end",
    )
    osf.write_text(head + tail + "\n" + (HERE / "arms_impl.rs").read_text())

    # 5. Add stage_diag module + pass1/wire/rle_len/chase marks in src/open.rs and program.rs
    o = dest / "src/open.rs"
    ot = o.read_text()
    ot = sub(
        ot,
        """        let (f, ns, heads, over) = if QUEUE && injective && limit == LIMIT {
            self.construct_first_slot8(records, p, cap, &mut out[..], avx2)""",
        """        #[cfg(stage_diag)]
        let t_p1 = std::time::Instant::now();
        let (f, ns, heads, over) = if QUEUE && injective && limit == LIMIT {
            self.construct_first_slot8(records, p, cap, &mut out[..], avx2)""",
        "diag pass1 start",
    )
    ot = sub(
        ot,
        """        if over || f.m > cap.m || ns > cap.strips {
            return None;
        }""",
        """        #[cfg(stage_diag)]
        crate::open::stage_diag::OPEN_PASS1_NS
            .fetch_add(t_p1.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
        if over || f.m > cap.m || ns > cap.strips {
            return None;
        }""",
        "diag pass1 end",
    )
    ot = sub(
        ot,
        """        } else if QUEUE {
            wire_fwd_edges::<CHUNK, STRIDE>(
                out,
                &self.spill,
                heads,
                &self.bands,
                &cursors,
                bits,
                wide,
                &mut self.edges,
                &mut self.extra,
                &mut self.rle_meta,
            );""",
        """        } else if QUEUE {
            #[cfg(stage_diag)]
            let t_wire = std::time::Instant::now();
            wire_fwd_edges::<CHUNK, STRIDE>(
                out,
                &self.spill,
                heads,
                &self.bands,
                &cursors,
                bits,
                wide,
                &mut self.edges,
                &mut self.extra,
                &mut self.rle_meta,
            );
            #[cfg(stage_diag)]
            crate::open::stage_diag::WIRE_NS
                .fetch_add(t_wire.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);""",
        "diag wire",
    )
    ot = ot + "\n" + (HERE / "stage_diag_mod.rs").read_text()
    o.write_text(ot)

    prog = dest / "src/open/out_tail_tour/program.rs"
    pt = prog.read_text()
    pt = sub(
        pt,
        """        let Some(end) = interval_rle::edited_length(o, n, m, root, bits) else {""",
        """        #[cfg(stage_diag)]
        let t_rle = std::time::Instant::now();
        let Some(end) = interval_rle::edited_length(o, n, m, root, bits) else {""",
        "diag rle start",
    )
    pt = sub(
        pt,
        """        if end == 0 || end > 2 * n || o.lens.len() > stop as usize {
            return None;
        }
        self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;""",
        """        #[cfg(stage_diag)]
        crate::open::stage_diag::RLE_LEN_NS
            .fetch_add(t_rle.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
        if end == 0 || end > 2 * n || o.lens.len() > stop as usize {
            return None;
        }
        #[cfg(stage_diag)]
        let t_chase = std::time::Instant::now();
        self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;
        #[cfg(stage_diag)]
        crate::open::stage_diag::CHASE_NS
            .fetch_add(t_chase.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);""",
        "diag rle/chase",
    )
    prog.write_text(pt)

    # 6. Copy bench_x4 driver
    (dest / "examples/bench_x4.rs").write_text((HERE / "bench_x4.rs").read_text())
    print(f"staged 5-arm source tree at {dest}")


if __name__ == "__main__":
    main()
