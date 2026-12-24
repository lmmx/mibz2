"""Build only in an empty directory. The PR is a source dependency, never the base."""

import os, pathlib, subprocess, sys

here = pathlib.Path(__file__).resolve().parent
root = here.parents[2]
base = "db20935fbd58a85f7134feb48366f389027abe8d"
# Exact merge-base of base and proposal, also usable with a shallow PR checkout.
fork = "db4638be15ee5cee4122905204b29fad7bcfbc4f"
proposal = "c92ce3b1f27f572753a54b6eeae244112be843b9"
out = pathlib.Path(sys.argv[1]).resolve()
variant = sys.argv[2] if len(sys.argv) > 2 else "screen"
matched = variant == "matched"
if matched:
    variant = "lazy"
assert variant in ("base", "screen", "candidate", "rank", "owned", "lazy")
out.mkdir(parents=True, exist_ok=False)


def git(*args):
    """Read exact sources from the repository."""
    return subprocess.check_output(["git", *args], cwd=root)


subprocess.run(
    ["tar", "xf", "-"],
    input=git(
        "archive",
        base,
        "src",
        "Cargo.toml",
        "Cargo.lock",
        "examples",
        "tests",
        "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2",
        "benches",
        "README.md",
        "rust-toolchain.toml",
    ),
    cwd=out,
    check=True,
)


def change(path, old, new):
    """Replace one unique source fragment, rejecting drift."""
    path = out / path
    s = path.read_text()
    assert s.count(old) == 1, (path, old)
    path.write_text(s.replace(old, new))


if variant != "base":
    diff = git(
        "diff",
        fork,
        proposal,
        "--",
        "Cargo.toml",
        "src/open.rs",
        "src/open",
        "src/runs.rs",
        "src/runs",
    )
    # git apply from a subdirectory of a checkout silently filters out paths
    # outside that subdirectory. This archive has its own source root, even
    # when the caller places the archive inside target/ for a dry run.
    env = {k: v for k, v in os.environ.items() if k not in ("GIT_DIR", "GIT_WORK_TREE")}
    env["GIT_CEILING_DIRECTORIES"] = str(out.parent)
    subprocess.run(["git", "apply", "-"], input=diff, cwd=out, check=True, env=env)
    assert (out / "src/runs/ranks.rs").is_file()
    change(
        "src/open.rs",
        "impl SeqRouted {",
        """impl SeqRouted {
    // The caller can replay on untouched symbols on any refusal, including after the walk.
    pub(crate) fn rank_finish(&mut self, runs: &Runs, n: usize, out: &mut Vec<u8>,
        edits: &mut Vec<crate::rle::Run>, k: Kernels, settle: bool) -> Option<Option<u32>> {
        let kernel = &mut self.open.open;
        let (stats, root, bits) = kernel.construct_ranks(&runs.ranks, out, k.avx2)?;
        if !settle {
            kernel.walk(n, stats.retained, root, bits, out);
            return Some(None);
        }
        match kernel.tour.try_walk_settle(
            &mut kernel.edges[..stats.retained],
            kernel.predecessor.is_none() && kernel.extra.is_empty(),
            root, bits, &kernel.inline16, &kernel.lens, &kernel.spelling, n, out, edits, k,
        ) {
            out_tail_tour::SettleOutcome::Finished(crc) => Some(Some(crc)),
            _ => None,
        }
    }
""",
    )
    if variant in ("owned", "lazy"):
        # Keep the original cursor through EOF and retriable scanner errors.
        change(
            "src/read.rs",
            "            self.out.clear();\n            self.at = 0;\n            match self.scanner",
            "            match self.scanner",
        )
        change(
            "src/read.rs",
            """                    if let Err(kind) = decode_routed_block_compact(
                        &symbols,
                        self.kernels,
                        &mut self.scratch,
                        &mut self.out,
                    ) {""",
            (here / "owned.rs.in").read_text() + "                    if let Err(kind) = result {",
        )
        if variant == "lazy":
            change(
                "src/runs.rs", "pub(crate) ranks: ranks::Ranks,", "pub(crate) ranks: PendingRanks,"
            )
            change(
                "src/runs.rs", "ranks: ranks::Ranks::default(),", "ranks: PendingRanks::default(),"
            )
            with (out / "src/runs.rs").open("a") as f:
                f.write((here / "lazy.rs.in").read_text())
            change(
                "src/open.rs",
                "self.rle_meta.first = starts(r.rows.0);",
                "if self.rle_meta.enabled { self.rle_meta.first = starts(r.rows.0); }",
            )
            change(
                "src/open.rs",
                "impl SeqRouted {",
                """impl SeqRouted {
    pub(crate) fn rank_eligible(&self) -> bool { self.sym_open }
    pub(crate) fn rank_consumed(&mut self) { self.sym_open = false; }
""",
            )
            change(
                "src/read.rs",
                "let computed = if crate::open::sym_open_compact(&symbols)",
                """scratch.inverse.route_block_compact(&symbols);
let computed = if scratch.inverse.rank_eligible()""",
            )
            change(
                "src/read.rs",
                "decode_routed_block_compact(&symbols, k, scratch, &mut self.out)",
                "crate::decode_block_compact(&symbols, k, scratch, &mut self.out)",
            )
            change(
                "src/read.rs",
                "let result = match computed {",
                """if computed.is_some() { scratch.inverse.rank_consumed(); }
let result = match computed {""",
            )
            with (out / "src/read.rs").open("a") as f:
                f.write((here / "storage.rs.in").read_text())
        if matched:
            text = (out / "src/read.rs").read_text()
            start = text.index("let computed = if scratch.inverse.rank_eligible()")
            end = text.index("                    if let Err(kind) = result", start)
            change("src/read.rs", text[start:end], (here / "matched.rs.in").read_text())
            with (out / "src/lib.rs").open("a") as f:
                f.write("""
#[doc(hidden)]
pub static MODE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(3);
""")
            check = (
                (here / "owned_check.rs")
                .read_text()
                .replace(
                    "fn main() {",
                    """fn main() {
    let a: usize = std::env::var("CONSUMER_MODE").unwrap().parse().unwrap();
    assert!(matches!(a, 0 | 3));
    mibz2::MODE.store(a, std::sync::atomic::Ordering::Relaxed);""",
                )
            )
            (out / "examples/owned_check.rs").write_text(check)
        subprocess.run(["rustfmt", "--edition", "2021", "src/read.rs"], cwd=out, check=True)
    else:
        change(
            "src/lib.rs",
            "    s.inverse.route_block_compact(b);",
            """    let mode = seq_mode();
    if mode >= 2 && runs::takes_runs_compact(b) {
        if let Some(n) = runs::ranks::try_front(b, &mut s.runs, &mut s.ll, k) {
            match s.inverse.rank_finish(&s.runs, n, &mut s.ll, &mut s.rle_runs, k, mode == 3) {
                Some(Some(computed)) => {
                    if computed != b.crc {
                        return Err(ErrorKind::BlockCrc { stored: b.crc, computed });
                    }
                    if out.is_empty() {
                        std::mem::swap(out, &mut s.ll);
                    } else {
                        out.extend_from_slice(&s.ll);
                    }
                    return Ok(computed);
                }
                Some(None) => return finish(&s.ll, b.crc, k, out),
                None => {}
            }
        }
    }
    s.inverse.route_block_compact(b);""",
        )
        change(
            "src/read.rs",
            "            self.out.clear();\n            self.at = 0;\n            match self.scanner",
            """            // Consumed bytes are initialized. Keep their length for the queue and walk.
            if crate::seq_mode() == 3 && !self.out.is_empty() {
                std::mem::swap(&mut self.out, &mut self.scratch.ll);
            }
            self.out.clear();
            self.at = 0;
            match self.scanner""",
        )
        if variant == "screen":
            prior = here.parent.parent / "explorations/single-thread-fused-settle"
            subprocess.run([sys.executable, prior / "overlay.py", out, prior], check=True)
            change(
                "src/lib.rs",
                "if FUSED_1T.load(std::sync::atomic::Ordering::Relaxed) {",
                "if seq_mode() == 1 {",
            )
            mode = "MODE.load(std::sync::atomic::Ordering::Relaxed)"
        else:
            mode = "3" if variant == "candidate" else "2"
        with (out / "src/lib.rs").open("a") as f:
            f.write(f"""
#[doc(hidden)]
pub static MODE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(3);
fn seq_mode() -> usize {{ {mode} }}
""")
probe = (here / "probe.rs").read_text()
if variant in ("owned", "lazy") and not matched:
    probe = probe.replace("mibz2::MODE.store(a, Ordering::Relaxed);", "assert_eq!(a, 3);")
if variant == "base":
    probe = probe.replace("mibz2::MODE.store(a, Ordering::Relaxed);", "assert_eq!(a, 0);")
(out / "examples/seqprobe.rs").write_text(probe)
