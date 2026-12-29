"""Explain the queued b2 attempts left over after subtracting exhaustion and hits."""

from collections import Counter
from pathlib import Path
import subprocess
import sys

from small_audit import patch


def stages(work, data):
    """Label first refusal only, before any fallback work. Use the audit trees once."""
    kernel = work / "src/open.rs"
    writer = work / "src/runs/ranks.rs"
    tape = work / "src/open/endpoint/out_scratch_flat.rs"
    reader = work / "src/read.rs"
    for path, needle, what in [
        (writer, "let records = unsafe { front(b, &b.syms.bytes, r, out) }?;", "front"),
        (reader, ".and_then(|n| {", "admit"),
        (kernel, "let tape = heads.free_offset(STRIDE);", "induce"),
        (
            kernel,
            "let (stats, root, bits) = kernel.construct_ranks(&runs.ranks, out, k.avx2)?;",
            "walk",
        ),
        (tape, "if limit < 4096 {", "short"),
    ]:
        patch(path, needle, needle + f'\neprintln!("{what}");')
    key = "if e.tape.failed {"
    src = tape.read_text()
    assert key in src
    tape.write_text(src.replace(key, key + '\neprintln!("full");'))
    check = "if computed.is_some() {"
    patch(reader, check, 'eprintln!("end-attempt {}", computed.is_some());\n' + check)
    subprocess.run(
        ["cargo", "build", "--locked", "--example", "seqprobe", "-j2"], cwd=work, check=True
    )
    p = subprocess.run(
        [work / "target/debug/examples/seqprobe", data, "read", "0", "3"],
        capture_output=True,
        text=True,
        check=True,
    )
    out = Counter()
    for block in p.stderr.split("block\n")[1:]:
        events, tail = block.split("end-attempt ")
        keys = {line.split()[0] for line in events.splitlines()}
        if "queue" not in keys:
            continue
        if tail.startswith("true"):
            out["settled"] += 1
            continue
        reason = next((k for k in ("exhausted", "short", "full") if k in keys), None)
        if not reason:
            reason = next(
                (k for k in ("front", "admit", "induce", "walk") if k not in keys), "finish"
            )
        out[reason] += 1
    return out


if __name__ == "__main__":
    root = Path(sys.argv[1]).resolve()
    names = "exhausted front admit induce short full walk finish settled".split()
    print("variant queued", *names, flush=True)
    for a in "PU":
        c = stages(root / ("audit-" + a), root / "input/b2.bz2")
        assert set(c) <= set(names)
        print(a, sum(c.values()), *[c[k] for k in names], flush=True)
