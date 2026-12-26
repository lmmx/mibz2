"""F30b. Extract exactly the original words named by the edit lists, verification only."""

from __future__ import annotations

import argparse
import hashlib
import json

import hit_control
import numpy as np
from control import rows
from hit_control import BASE, CORPORA
from lab import FLAGS, HOME, RUST, build, digest, edit, read

SRC = HOME / "hit-values"


def observe():
    hit_control.observe(SRC)
    src = SRC / "src"
    edit(
        src / "open/out_tail_tour/program.rs",
        "            crate::sq::keep(v);",
        """            let mut seen=vec![false;codes];
            for &(_,edge) in &o.rle_meta.revert {
                let code = (edge>>bits) as usize;
                if !seen[code] {
                    let source=word(code);
                    v.extend([code as u32,source.len() as u32]);
                    v.extend(source.iter().copied().map(u32::from));
                    seen[code]=true;
                }
            }
            crate::sq::keep(v);""",
    )
    edit(src / "sq.rs", "        assert_eq!(at,v.len());", "        assert!(at<=v.len());")
    edit(src / "placed/contiguous.rs", '"{open:04}.hits"', '"{open:04}.values"')


def source(corpus, l, op):
    path = HOME / f"words-{corpus}-{l}/{op:04}.values"
    prior = (HOME / f"edits-{corpus}-{l}/{op:04}.hits").read_bytes()
    data = path.read_bytes()
    assert data.startswith(prior)
    v = np.frombuffer(data, dtype="<u4", offset=len(prior))
    sources = {}
    at = 0
    while at < len(v):
        k, width = map(int, v[at : at + 2])
        assert k not in sources and 0 < width <= 1_000_000
        w = v[at + 2 : at + 2 + width]
        assert w.max() <= 255 and len(w) == width
        sources[k] = bytes(w.astype(np.uint8))
        at += 2 + width
    assert at == len(v)
    return sources


def check(exe, l, corpus):
    target = HOME / f"words-{corpus}-{l}"
    target.mkdir(exist_ok=True)
    bz = HOME / f"{corpus}.bz2"
    prior = HOME / f"trace-{corpus}-{l}"
    raw = bz.with_suffix(".raw")
    assert (digest(bz), digest(raw)) == CORPORA[corpus]
    msg = read(exe, bz, raw, target, prior).strip()
    assert digest(target / "rows.tsv") == digest(prior / "rows.tsv")
    records = [r for r in rows(corpus, l) if r["open"]]
    h = hashlib.sha256()
    for r in records:
        op = r["open"]
        originals = source(corpus, l, op)
        degree, first, events = hit_control.script(corpus, l, op)
        assert list(originals) == list(dict.fromkeys(code for _, code, _ in events))
        assert all(len(originals[code]) > steps[-1][0] for _, code, steps in events)
        h.update(hashlib.sha256((target / f"{op:04}.values").read_bytes()).digest())
    return dict(
        source=BASE,
        rustc=RUST,
        exe=digest(exe),
        layout=l,
        corpus=corpus,
        programs=len(records),
        ordered=h.hexdigest(),
        tsv=digest(target / "rows.tsv"),
        check=msg,
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--existing", action="store_true")
    p.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    p.add_argument("--corpus", nargs="+", choices=CORPORA, default=["wikidata", "c07", "c06"])
    a = p.parse_args()
    if not a.existing:
        observe()
    for l in a.layout:
        exe = build(SRC, "sq_census", l)
        for corpus in a.corpus:
            print(json.dumps(check(exe, l, corpus), sort_keys=True), flush=True)
