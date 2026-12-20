"""Check R1 charges with the scalar reference on both actual vector loops. No timings."""

from pathlib import Path
import argparse
import bz2
import csv
import hashlib
import io
import os
import random
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path[:0] = [str(HERE.parent / "trials"), str(HERE.parent)]
from build import edit, prepare, FLAGS, FEATURES, DIGEST  # noqa: E402
from verify import check  # noqa: E402


def instrument(src, table):
    """Intercept the existing diagnostic after each visit, and on each vector call."""
    (src / "interior").mkdir(exist_ok=True)
    shutil.copyfile(HERE / "count.rs", src / "interior/count.rs")
    interior = src / "interior.rs"
    text = interior.read_text()
    i = text.index("        DATA.with_borrow_mut(|s| {", text.index("pub(crate) fn visit("))
    j = text.index("        });", i)
    text = (
        text[:i]
        + text[i:j].replace("if s.check {", "let issued=TALLY.get()[0];if s.check {", 1)
        + """
        audit_visit(s.at,start,end,s.word[code],issued);
"""
        + text[j:]
    )
    interior.write_text(text + "\n" + (HERE / "audit.rs").read_text())
    edit(interior, "if marks.get(b)", "let mut v=TALLY.get();v[2]+=1;TALLY.set(v);if marks.get(b)")
    # Route only the checked input slice into the diagnostic. Keep the
    # existing call expression and the entire vector routine unchanged.
    edit(
        src / "crc.rs",
        "crate::interior::with_groups(|groups|",
        "crate::interior::with_groups(data,|groups|",
    )
    edit(interior, "pub(crate) fn with_groups<R>(f:", "pub(crate) fn with_groups<R>(data:&[u8],f:")
    edit(
        interior,
        "DATA.with_borrow(|s| f(&s.groups))",
        "DATA.with_borrow(|s| audit_call(&s.groups,data,|| f(&s.groups)))",
    )
    panel = src / "panel.rs"
    text = panel.read_text()
    text = (
        text[: text.index('    println!("round')]
        + """}
"""
    )
    panel.write_text(text + "\n" + (HERE / "refusal.rs").read_text())
    edit(
        panel,
        "    let mut blocks = Vec::new();",
        'if std::env::var_os("R1_RECOVERY").is_some(){return refusal(compressed,reference);} let mut blocks = Vec::new();',
    )
    (src / "small.tsv").write_text(table)
    edit(
        panel,
        'include_str!("counts.tsv").lines()',
        '(if std::env::var_os("R1_SAMPLE").is_some() {include_str!("small.tsv")} else {include_str!("counts.tsv")}).lines()',
    )
    edit(
        panel,
        "(431, 233, reference.len())",
        'if std::env::var_os("R1_SAMPLE").is_some() {(17,15,1132610)} else {(431,233,209700196)}',
    )
    edit(panel, "for input in &mut blocks {", "for (idx,input) in blocks.iter_mut().enumerate() {")
    edit(
        panel,
        "assert!(GRAPH.take().is_none());",
        "assert!(GRAPH.take().is_none());crate::interior::bill(idx);",
        stop="fn refusal(",
    )
    edit(panel, "431/431 both arms match", "all blocks in both arms match")
    edit(panel, "233/233 exact structures", "all selected structures exact")


def edges():
    """Stride the base, both seams, prologue, tail and crossing quartet positions."""
    r = random.Random(1222)
    for base in (0, 1, 128, 7631):
        for i in (0, 1, 3, 4, 58, 59, 60, 61, 62, 63, 64, 65):
            for n in (17, 64, 69, 70, 71, 127, 128, 129, 134, 180, 257, 1300):
                for flag in (0, 1):
                    yield [20, base, base + i, base + i + n, flag]
    for n in [129, 130, 191, 192, 193, 194, 255, 256, 257, 511]:
        for m in [0, 2, 4, 9]:
            for at in [
                -1,
                0,
                1,
                60,
                61,
                62,
                63,
                64,
                65,
                125,
                126,
                127,
                128,
                129,
                189,
                190,
                191,
                n - 4,
            ]:
                marks = r.choices([0, 1], k=m)
                data = [i % 256 for i in range(n)]
                if 0 <= at and at + 4 <= n:
                    data[at : at + 4] = [32] * 4
                yield [21, m, *marks, *data]


def words():
    """Long repeated words exercise aligned grants. Also force a real RLE1 exit."""
    r = random.Random(1223)
    for size in (83, 139, 270):
        word = bytes(r.choices(range(40, 127), k=size))
        for repeat in (0, 11):
            yield b"".join(
                str(r.randrange(10**8)).encode()
                + b" " * (repeat if repeat and i % 80 == 34 else 1)
                + word
                + b"\n"
                for i in range(900)
            )[:82573]


def capture(work, observer, cpu, verify):
    """Use the same Small/Lean then Wikidata order as the original count collector."""
    version = subprocess.check_output(["rustc", "-V"], text=True)
    assert version.strip() == "rustc 1.99.1 (58cf8f9c3 2026-10-13)"
    prepare(work, "R1", False)
    small = work / "members.bz2", work / "members.raw"
    small[0].write_bytes(
        (observer / "small.bz2").read_bytes() + b"".join(bz2.compress(p, 1) for p in words())
    )
    small[1].write_bytes((observer / "small.raw").read_bytes() + b"".join(words()))
    table = subprocess.check_output(
        [observer / "target/release/facts", *small, work / "small-check.txt"], text=True
    )
    assert small[1].read_bytes() == bz2.decompress(small[0].read_bytes())
    instrument(work / "src", table)
    exes = []
    for build, flags in FLAGS.items():
        dst = work / build
        env = dict(os.environ, RUSTFLAGS=" ".join(flags), CARGO_TARGET_DIR=str(dst))
        subprocess.run(
            [
                "cargo",
                "build",
                "--offline",
                "--locked",
                "--release",
                "--features",
                FEATURES,
                "--bin",
                "panel",
            ],
            cwd=work,
            check=True,
            env=env,
        )
        exes.append(["taskset", "-c", str(cpu), dst / "release/panel"])
    # Exercise short-page fallback and subsequent reuse. Never ask the census to
    # pretend that a room refusal has a completed direct-page trace.
    recovery = work / "recover.bz2", work / "recover.raw"
    members = [v for x in words() for v in (x[:48000], x)]
    recovery[0].write_bytes(b"".join(bz2.compress(x, 1) for x in members))
    recovery[1].write_bytes(b"".join(members))
    assert recovery[1].read_bytes() == bz2.decompress(recovery[0].read_bytes())
    env = os.environ.copy()
    for var in ("R1_SAMPLE", "R1_RECOVERY"):
        env.pop(var, None)
    for exe in exes:
        subprocess.run([*exe, *recovery], env=dict(env, R1_RECOVERY="1"), check=True)
    traces = [subprocess.check_output([*exe, *small], env=dict(env, R1_SAMPLE="1")) for exe in exes]
    assert traces[0] == traces[1]
    lines = traces[0].splitlines()
    assert {int(line.split(b" ", 1)[0]) for line in lines} == {20, 21}
    print(len(lines), "small member events")
    path = work / "trace.txt"
    path.write_bytes(traces[0])
    check(work / "small", path, edges, HERE)
    # The extra compressed members should exercise real grants, both consumed
    # and stranded. Their events precede the generated edge cases.
    values = subprocess.check_output([work / "small/small"], input=traces[0]).splitlines()
    issued = sum(int(x) for x in values if b"\t" not in x)
    used = sum(int(x.split()[2]) for x in values if b"\t" in x)
    print("members", issued, "grants", used, "skips")
    assert 0 < used < issued
    corpus = ROOT / "corpora/wikidata.bz2"
    raw = corpus.read_bytes()
    assert hashlib.sha256(raw).hexdigest() == DIGEST
    gold = observer / "reference.raw"
    if not gold.exists():
        gold.write_bytes(bz2.decompress(raw))
    assert gold.read_bytes() == bz2.decompress(raw)
    rows = [subprocess.check_output([*exe, corpus, gold], text=True, env=env) for exe in exes]
    assert rows[0] == rows[1]
    text = "block\tvisits\tissued\tcalls\tgroups\treached\tskips\n" + rows[0]
    allrows = list(csv.DictReader(io.StringIO(text), delimiter="\t"))
    with (HERE.parent / "results/counts.tsv").open() as f:
        expected = list(csv.DictReader(f, delimiter="\t"))
    for sample, prior in zip(allrows, expected, strict=True):
        assert sample["block"] == prior["block"]
        assert sample["visits"] == prior["tickets"]
        assert int(sample["issued"]) <= int(prior["interior64"])
        assert int(sample["calls"]) <= int(prior["tiles"])
        assert int(sample["skips"]) <= int(sample["reached"]) <= int(sample["groups"])
    bill = {k: sum(int(x[k]) for x in allrows) for k in list(allrows[0])[1:]}
    for b in FLAGS:
        line = (HERE.parent / f"results/R1-kernel-{b}.txt").read_text().splitlines()[0]
        assert line == f"clean groups aligned {bill['issued']}, skipped at CRC {bill['skips']}"
    print(len(allrows), bill)
    out = HERE / "coverage.tsv"
    if verify:
        assert text == out.read_text()
    else:
        out.write_text(text)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("work", type=Path)
    p.add_argument("observer", type=Path)
    p.add_argument("--cpu", type=int, required=True)
    p.add_argument("--check", action="store_true")
    args = p.parse_args()
    capture(args.work.resolve(), args.observer.resolve(), args.cpu, args.check)
