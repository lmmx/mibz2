"""F33b. Read available band samples. Restored links must reproduce all final visits."""

from __future__ import annotations

import argparse
import hashlib
import json

import hit_control
import numpy as np
from control import rows
from extended_corpora import CORPORA
from follow_census import ROOT
from hit_control import BASE
from lab import FLAGS, HERE, HOME, RUST, build, digest, edit, read

SRC = HOME / "follow-control"


def observe():
    hit_control.observe(SRC)
    src = SRC / "src"
    f = src / "open/out_tail_tour/program.rs"
    line = "        self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;"
    edit(
        f,
        line,
        "        let before=crate::sq::observing().then(||o.edges[..m].to_vec());\n"
        + line
        + "\n        if let Some(b)=before{assert_eq!(b,&o.edges[..m]);}",
    )
    edit(f, "            crate::sq::keep(v);", (HERE / "follow_verify.rs").read_text())
    edit(
        src / "sq.rs",
        "        assert_eq!(at,v.len());",
        "        assert_eq!(at+12*(v[0]+v[2]) as usize,v.len());",
    )
    edit(src / "placed/contiguous.rs", '"{open:04}.hits"', '"{open:04}.follower"')


def file(corpus, l, op):
    return HOME / f"sample-{corpus}-{l}/{op:04}.follower"


def sample(corpus, l, op):
    data = file(corpus, l, op).read_bytes()
    prior = (HOME / f"edits-{corpus}-{l}/{op:04}.hits").read_bytes()
    assert data.startswith(prior)
    bands, raw, edits, _ = map(int, np.frombuffer(prior, dtype="<u4", count=4))
    table = np.frombuffer(data, dtype="<u4", offset=len(prior)).reshape(bands + edits, 12)
    assert np.all(table[:bands, 0] < raw)
    assert np.array_equal(table[bands:, 0], np.arange(raw, raw + edits))
    assert table[:, 2].min() >= 1
    assert np.all(table[:, 3:12:3].max() < table[:bands, 2].sum())
    assert np.all(table[:, 4:12:3] < raw + edits) and np.all(table[:, 5:12:3] < raw + edits)
    assert np.all(np.diff(table[:, 3:12:3].astype(np.int64), axis=1) >= 0)
    return table


def check(corpus, l, existing):
    bz = HOME / f"{corpus}.bz2"
    raw = bz.with_suffix(".raw")
    z = file(corpus, l, 1).parent
    ref = HOME / f"trace-{corpus}-{l}"
    assert (digest(bz), digest(raw)) == CORPORA[corpus]
    exe = SRC / f"target-{l}/release/examples/sq_census"
    if not existing:
        z.mkdir(exist_ok=True)
        print(l, corpus, read(exe, bz, raw, z, ref), flush=True)
    assert digest(z / "rows.tsv") == digest(ref / "rows.tsv")
    h = hashlib.sha256()
    n = 0
    v = 0
    for r in rows(corpus, l):
        if r["open"]:
            n += 1
            assert r["open"] == n
            data = sample(corpus, l, n)
            assert data[:, 2].sum() == r["visits"] + r["edit_words"]
            v += r["visits"]
            h.update(hashlib.sha256(data.tobytes()).digest())
    return dict(
        base=BASE,
        rustc=RUST,
        exe=digest(exe),
        layout=l,
        corpus=corpus,
        programs=n,
        visits=v,
        samples=h.hexdigest(),
        trace=digest(z / "rows.tsv"),
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--corpus", nargs="+", choices=list(CORPORA), default=["wikidata", "c07", "c06"])
    p.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    p.add_argument("--resume", action="store_true")
    p.add_argument("--existing", action="store_true")
    args = p.parse_args()
    if not (args.existing or args.resume):
        observe()
    out = []
    for l in args.layout:
        if not args.existing:
            build(SRC, "sq_census", l)
        for c in args.corpus:
            r = check(c, l, args.existing)
            print(l, c, r["samples"][:16], flush=True)
            out.append(r)
    for c in args.corpus:
        assert len({r["samples"] for r in out if r["corpus"] == c}) == 1
    if set(args.layout) == set(FLAGS):
        for item in out:
            (ROOT / f"samples-{item['corpus']}-{item['layout']}.json").write_text(
                json.dumps(item, indent=1, sort_keys=True) + "\n"
            )
