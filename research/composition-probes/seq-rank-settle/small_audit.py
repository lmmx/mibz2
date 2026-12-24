"""Trace actual queue exhaustion and extra initialized bytes on the reader route."""

from pathlib import Path
import subprocess
import sys

from upstream import HERE, files, populate


def patch(path, needle, replacement):
    """Reject substitutions across an unexpected source change."""
    src = path.read_text()
    assert src.count(needle) == 1
    path.write_text(src.replace(needle, replacement))


def build(work, arm):
    """Keep counted variants separate from timing and correctness binaries."""
    if arm == "P":
        subprocess.run([sys.executable, HERE / "overlay.py", work, "lazy"], check=True)
    else:
        populate(work)
    read, writer = work / "src/read.rs", work / "src/runs/ranks.rs"
    for path, needle, what in [
        (read, "scratch.inverse.route_block_compact(&symbols);", "block"),
        (read, "scratch.inverse.rank_consumed();", "settled"),
        (writer, "let m_syms = syms.len();", "bitmap"),
        (writer, "if chunks == in_out {", "exhausted"),
    ]:
        patch(path, needle, needle + f'\neprintln!("{what}");')
    resize = "if dst.len() < b.max_len + 16"
    patch(writer, resize, "let before = (dst.len(), dst.capacity());\n" + resize)
    hit = "let sr = &mut f.ranks;"
    patch(
        writer,
        hit,
        'eprintln!("queue {} {}", dst.len()-before.0, usize::from(dst.capacity()!=before.1));\n'
        + hit,
    )
    subprocess.run(
        ["cargo", "build", "--locked", "--example", "seqprobe", "-j2"], cwd=work, check=True
    )


def audit(work, corpus):
    """Count resizes in bytes, including initial allocation, separately from the consumer."""
    p = subprocess.run(
        [work / "target/debug/examples/seqprobe", corpus, "read", "0", "3"],
        text=True,
        capture_output=True,
        check=True,
    )
    events = p.stderr.splitlines()
    queued = [row.split() for row in events if row.startswith("queue ")]
    count = events.count
    assert count("settled") + count("exhausted") <= len(queued) <= count("bitmap") <= count("block")
    return (
        count("block"),
        count("bitmap"),
        len(queued),
        count("exhausted"),
        count("settled"),
        sum(int(row[1]) for row in queued),
        sum(int(row[2]) for row in queued),
        int(p.stdout.split()[-1]),
    )


if __name__ == "__main__":
    root = Path(sys.argv[1]).resolve()
    files(root / "input")
    print("variant corpus blocks bitmap queued exhausted settled resized_bytes grows output_bytes")
    for side in "PU":
        work = root / ("audit-" + side)
        build(work, side)
        for name in ("b2", "wikidata", "text"):
            print(side, name, *audit(work, root / "input" / (name + ".bz2")), flush=True)
