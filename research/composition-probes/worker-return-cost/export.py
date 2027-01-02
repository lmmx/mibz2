"""Export only decoder/build inputs. All injections are into a disposable tree."""

import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
TAG = "139e39d32f452fc86df4fcc0b93f2b9b2301da32"


def export(dst):
    dst.mkdir(parents=True)
    files = "Cargo.toml Cargo.lock rust-toolchain.toml README.md examples benches tests src"
    subprocess.run(
        ["tar", "xf", "-", "-C", dst],
        check=True,
        input=subprocess.check_output(["git", "archive", TAG, *files.split()], cwd=HERE.parents[2]),
    )


def inject(path, start, anchor, code, after=False):
    s = path.read_text()
    i = s.index(anchor, s.index(start)) + after * len(anchor)
    path.write_text(s[:i] + "\n" + code + "\n" + s[i:])


def timeline(dst):
    src = dst / "src"
    (src / "timeline.rs").write_bytes((HERE / "timeline.rs").read_bytes())
    with (src / "lib.rs").open("a") as f:
        f.write("\npub mod timeline;\n")
    inject(
        dst / "examples/ab.rs",
        "fn child(",
        "let held = held + &marks().json();",
        "mibz2::timeline::dump();",
    )
    for start, anchor, name, arg in [
        ("fn advance(", "mark!(ReadWait);", "wait", "st.taken"),
        ("fn advance(", "mark!(Taken, taken);", "take", "taken"),
        ("fn scanner(", "mark!(SlotWait);", "slot", "0"),
        ("fn scanner(", "mark!(SlotGot);", "scan", "0"),
        ("fn scanner(", "debug_assert_eq!(place, index);", "issue", "place"),
        ("fn worker<", "mark!(JobGot, place);", "job", "place"),
        ("fn worker<", "mark!(DecodeStart, place);", "start", "place"),
        ("fn worker<", "let res = match res {", "end", "place"),
        ("fn worker<", "let ready_bytes = st.ready.bytes;", "ready", "place"),
    ]:
        inject(
            src / "parallel.rs",
            start,
            anchor,
            f'crate::timeline::stamp("{name}", {arg});',
            after=name == "ready",
        )
    for file, start, anchor, name, arg in [
        ("lib.rs", "fn invert_queued", "let done = s", "rank", "q.ranks.m"),
        ("open.rs", "fn construct_ranks", "wire_fwd_edges::<", "bands", "stats.bands"),
        ("open.rs", "fn run_ranks", "let mut out = take(n);", "wired", "n"),
        ("open.rs", "fn run_ranks", "if settle {", "alloc", "stats.retained"),
        (
            "open/out_tail_tour.rs",
            "fn try_walk_direct_settle",
            "let back_top =",
            "tour",
            "num_pages",
        ),
    ]:
        inject(src / file, start, anchor, f'crate::timeline::stamp("{name}", {arg} as u64);')


if __name__ == "__main__":
    root = Path(sys.argv[1])
    export(root)
    if sys.argv[2:] == ["timeline"]:
        timeline(root)
    elif sys.argv[2:] == ["sweep"]:
        src = root / "src"
        (src / "open/sweep.rs").write_bytes((HERE / "sweep.rs").read_bytes())
        with (src / "open.rs").open("a") as f:
            f.write("\npub(crate) mod sweep;\n")
        inject(
            src / "parallel.rs",
            "fn worker<",
            "mark!(DecodeStart, place);",
            "crate::open::sweep::PLACE.set(Some(place));",
        )
        inject(
            src / "open.rs",
            "fn run_ranks",
            "let mut out = take(n);",
            """
        if settle {
            if let Some(mut raw) = sweep::oracle(self, stats.retained, mark as usize, bits, n) {
                if let Some(crc) = out_tail_tour::settle_oracle(&mut raw, n, rle_runs, k) {
                    out.clear();
                    out.extend_from_slice(&raw);
                    return Some((out, Some(crc)));
                }
            }
        }""",
            after=True,
        )
        with (src / "open/out_tail_tour.rs").open("a") as f:
            f.write("""
pub(super) fn settle_oracle(out: &mut Vec<u8>, n: usize, runs: &mut Vec<Run>, k: Kernels) -> Option<u32> {
    PageSettlement::<true>::new(k, runs).complete(out, n, n)
}
""")
