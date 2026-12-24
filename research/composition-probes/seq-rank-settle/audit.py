"""Separate diagnostic build. Never use this binary for timing."""

from pathlib import Path
import subprocess, sys

here = Path(__file__).resolve().parent
work = Path(sys.argv[1]).resolve()
corpus = Path(sys.argv[2]).resolve()
if "--reuse" in sys.argv:
    sys.argv.remove("--reuse")
else:
    subprocess.run([sys.executable, here / "overlay.py", work, "screen"], check=True)

    def patch(file, needle, statement):
        """Add a diagnostic event at one verified call site."""
        path = work / "src" / file
        src = path.read_text()
        assert src.count(needle) == 1
        path.write_text(src.replace(needle, needle + "\n" + statement))

    patch("lib.rs", "let mode = seq_mode();", 'eprintln!("block");')
    patch("runs/ranks.rs", "let m_syms = syms.len();", 'eprintln!("bitmap");')
    patch("runs/ranks.rs", "let sr = &mut f.ranks;", 'eprintln!("queue");')
    patch(
        "lib.rs",
        "if let Some(n) = runs::ranks::try_front(b, &mut s.runs, &mut s.ll, k) {",
        'eprintln!("built-front");',
    )
    patch("lib.rs", "Some(Some(computed)) => {", 'eprintln!("settled {}", s.ll.len());')
    patch("lib.rs", "s.inverse.route_block_compact(b);", 'eprintln!("replay");')
    subprocess.run(
        ["cargo", "build", "--locked", "--example", "seqprobe", "-j2"], cwd=work, check=True
    )
print("corpus blocks bitmap queued admitted settled bytes fallback late_refusal")
for name in sys.argv[3:] or [
    "wikidata",
    "distinct",
    "text",
    "runs",
    "records",
    "random",
    "onebyte",
    "pattern",
]:
    p = subprocess.run(
        [work / "target/debug/examples/seqprobe", corpus / (name + ".bz2"), "read", "0", "3"],
        text=True,
        capture_output=True,
        check=True,
    )
    events = p.stderr.splitlines()
    sizes = [int(x.split()[1]) for x in events if x.startswith("settled ")]
    assert events.count("block") == len(sizes) + events.count("replay")
    print(
        name,
        *[events.count(x) for x in ("block", "bitmap", "queue", "built-front")],
        len(sizes),
        sum(sizes),
        events.count("replay"),
        events.count("queue") - len(sizes),
        flush=True,
    )
