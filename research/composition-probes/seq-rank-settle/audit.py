"""Count rank-path events in separate instrumentation builds. Never time them."""

from pathlib import Path
import subprocess
import sys

here = Path(__file__).resolve().parent
work = Path(sys.argv[1]).resolve()
corpus = Path(sys.argv[2]).resolve()
variant, arm = "screen", "3"
if "--lazy" in sys.argv:
    variant = "lazy"
    sys.argv.remove("--lazy")
if "--matched" in sys.argv:
    variant = "matched"
    arm = sys.argv.pop(sys.argv.index("--matched") + 1)
    assert arm in ("0", "3")
    sys.argv.remove("--matched")
if "--reuse" in sys.argv:
    sys.argv.remove("--reuse")
    assert (work / "audit-variant").read_text() == variant
else:
    subprocess.run([sys.executable, here / "overlay.py", work, variant], check=True)

    def patch(file, needle, statement):
        """Add a diagnostic event at one verified call site."""
        path = work / "src" / file
        src = path.read_text()
        assert src.count(needle) == 1, (file, needle)
        path.write_text(src.replace(needle, needle + "\n" + statement))

    patch("runs/ranks.rs", "let m_syms = syms.len();", 'eprintln!("bitmap");')
    patch("runs/ranks.rs", "let sr = &mut f.ranks;", 'eprintln!("queue");')
    if variant == "screen":
        patch("lib.rs", "let mode = seq_mode();", 'eprintln!("block");')
        patch(
            "lib.rs",
            "if let Some(n) = runs::ranks::try_front(b, &mut s.runs, &mut s.ll, k) {",
            'eprintln!("built-front");',
        )
        patch("lib.rs", "Some(Some(computed)) => {", 'eprintln!("settled {}", s.ll.len());')
        patch("lib.rs", "s.inverse.route_block_compact(b);", 'eprintln!("replay");')
    else:
        patch("read.rs", "scratch.inverse.route_block_compact(&symbols);", 'eprintln!("block");')
        patch("read.rs", ".and_then(|n| {", 'eprintln!("built-front");')
        patch("read.rs", "scratch.inverse.rank_consumed();", 'eprintln!("rank-hit");')
        path = work / "src/read.rs"
        needle = "if let Err(kind) = result {"
        src = path.read_text()
        assert src.count(needle) == 1
        path.write_text(
            src.replace(needle, 'eprintln!("delivered {}", self.out.len());\n' + needle)
        )
    subprocess.run(
        ["cargo", "build", "--locked", "--example", "seqprobe", "-j2"], cwd=work, check=True
    )
    (work / "audit-variant").write_text(variant)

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
        [work / "target/debug/examples/seqprobe", corpus / (name + ".bz2"), "read", "0", arm],
        text=True,
        capture_output=True,
        check=True,
    )
    events = p.stderr.splitlines()
    if variant != "screen":
        # Record a successful rank hit only after the public block has been finished.
        outcomes = []
        for j, line in enumerate(events):
            if line.startswith("delivered "):
                result = "settled " + line.split()[1] if events[j - 1] == "rank-hit" else "replay"
                outcomes.append(result)
        assert events.count("rank-hit") == len(outcomes) - outcomes.count("replay")
        events.extend(outcomes)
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
