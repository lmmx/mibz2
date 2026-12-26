"""F30. Require identical byte traces and order of witnessed transformations."""

from __future__ import annotations

import argparse
import json

import band_control
import hit_control
import hit_values
from control import rows
from lab import FLAGS, HOME, RUST, digest
from repeated import ROOT


def check(kind, corpus_names, label):
    tree = {"bands": band_control.SRC, "hits": hit_control.SRC, "values": hit_values.SRC}[kind]
    path = HOME / f"f30-{label}.out"
    results = [json.loads(s) for s in path.read_text().splitlines()]
    assert len(results) == len(FLAGS) * len(corpus_names)
    prior = {}
    for value in results:
        l = value["layout"]
        corpus = value["corpus"]
        assert corpus in corpus_names and l in FLAGS
        assert value["source"] == hit_control.BASE and value["rustc"] == RUST
        assert value["exe"] == digest(tree / f"target-{l}/release/examples/sq_census")
        file = HOME / f"trace-{corpus}-{l}/rows.tsv"
        assert value["tsv"] == digest(file)
        assert value["programs"] == sum(r["open"] > 0 for r in rows(corpus, l))
        assert l not in prior.setdefault(corpus, {})
        prior[corpus][l] = {k: v for k, v in value.items() if k not in ("exe", "layout")}
    for corpus in corpus_names:
        assert prior[corpus]["D"] == prior[corpus]["J"]
        print(kind, corpus, prior[corpus]["D"]["programs"], prior[corpus]["D"]["ordered"][:16])
    out = ROOT / f"{label}.jsonl"
    out.write_text("".join(json.dumps(d, sort_keys=True) + "\n" for d in results))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("kind", choices=("hits", "values", "bands"))
    parser.add_argument("--corpus", nargs="+", default=["wikidata", "c07", "c06"])
    parser.add_argument("--label")
    a = parser.parse_args()
    check(a.kind, a.corpus, a.label or a.kind)
