"""F20 and F23. Check c02 and c01 against both default pins and every unchanged Offset pair."""

from __future__ import annotations

import argparse
import json
import subprocess as sp

import batch
import latest
from handoff import c02
from lab import BASE, FLAGS, HOME, digest, run
from page_trial import REF, ROOT, c01


def observe(fixture=c01):
    # Reuse the F20 reference executables. Verify their pins before
    # calling them. Only the input and the trace directory change.
    old = ROOT.parent / "f20"
    baseline = (old / "trace-c02.txt").read_text().splitlines()
    archived = {
        rec["layout"]: rec["binary"]
        for rec in map(json.loads, (old / "current-c02.jsonl").read_text().splitlines())
    }
    values = []
    name, raw, n, h, g = fixture()
    path = HOME / (name + ".bz2")
    answer = HOME / (raw + ".raw")
    assert n == 1 and (digest(path), digest(answer)) == (h, g)
    for l in FLAGS:
        trace = HOME / f"trace-{name}-{l}"
        current = HOME / f"current-{name}-{l}"
        binaries = {}
        summaries = []
        for rev, src, folder in [(BASE, "census", trace), (latest.NOW, "current-census", current)]:
            exe = HOME / src / f"target-{l}/release/examples/sq_census"
            binary = digest(exe)
            if rev == BASE:
                assert f"{l} {binary}" in "\n".join(baseline)
            else:
                assert archived[l] == binary
            folder.mkdir(exist_ok=True)
            binaries[rev] = binary
            summaries.append(run(exe, path, answer, folder, stdout=sp.PIPE).stdout.decode().strip())
        assert summaries[0] == summaries[1]
        comparison = latest.compare(current, trace)
        values.append(comparison)
        print(
            json.dumps(
                dict(layout=l, binaries=binaries, summary=summaries[0], **comparison),
                sort_keys=True,
            ),
            flush=True,
        )
    assert values[0] == values[1]


def reference(fixture=c01):
    manifest = ROOT.parent / "f20/control-c02.jsonl"
    rows = [json.loads(z) for z in manifest.read_text().splitlines()]
    assert {(r["layout"], r["pair"]) for r in rows} == {
        (l, p) for l in FLAGS for p in ("aot", "portable")
    }
    corpus, raw, n, h, g = fixture()
    a = HOME / (corpus + ".bz2")
    b = HOME / (raw + ".raw")
    assert (digest(a), digest(b)) == (h, g)
    hashes = set()
    for r in rows:
        l, p = r["layout"], r["pair"]
        exe = batch.tree(REF, "verify", p == "portable") / f"target-{p}-{l}/release/sq_driver"
        assert digest(exe) == r["binary"]
        hist = HOME / batch.label(REF, p, l) / (corpus + ".tsv")
        ret = run(exe, "stream", a, b, hist, str(n), stdout=sp.PIPE)
        if corpus == "c02":
            assert digest(hist) == r["rows"] and ret.stdout.decode().strip() == r["exact"]
        hashes.add(digest(hist))
        print(
            json.dumps(
                dict(
                    layout=l,
                    pair=p,
                    binary=digest(exe),
                    rows=digest(hist),
                    exact=ret.stdout.decode().strip(),
                ),
                sort_keys=True,
            ),
            flush=True,
        )
    assert len(hashes) == 1


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("purpose", choices=("observe", "reference"))
    p.add_argument("--corpus", choices=("c01", "c02"), default="c01")
    a = p.parse_args()
    (observe if a.purpose == "observe" else reference)(c02 if a.corpus == "c02" else c01)
