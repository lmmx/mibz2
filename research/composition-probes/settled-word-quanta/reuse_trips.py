"""F32. Exact loop populations on stock, checked against F0 and F30."""

from __future__ import annotations

import argparse
import csv
import json
from collections import Counter

import hit_control
from control import TRAIN, rows
from lab import FLAGS, HOME, RAW, RUST, WIKI, build, digest, edit, read
from reuse_trial import ROOT

SRC = HOME / "trips-control"


def observe():
    hit_control.observe(SRC)
    p = SRC / "src/open/interval_rle.rs"

    def add(key):
        return '\n                    crate::sq::inc("sq_' + key + '", 1);'

    for before, key in [
        ("for a in 0..256usize {", "alpha"),
        ("let ab = a as u8;", "active"),
        ("while bl < bh {", "lower"),
        ("while bl < s1 && aa_bands[bl].y_first < hi3 {", "range"),
        ("for &sb in &o.rle_meta.suffix_bands {", "suffix"),
        ("for row in sb.dst..sb.dst + sb.span {", "full"),
        ("for &ib in &o.rle_meta.interior_bands {", "interior"),
        ("while i < end {", "recheck"),
        ("for row in ib.dst..ib.dst + ib.span {", "insert"),
        ("for j in 0..4usize {", "seek"),
        ("for &h in hits.iter() {", "guard"),
        ("while cnt > 0 {", "next"),
        ("for &b in &w[off..off + take] {", "bytes"),
        ("let saved_codes = o.lens.len();", "success"),
    ]:
        edit(p, before, before + add(key))
    q = p.read_text().split("while l < h {")
    assert len(q) == 6
    for i, key in enumerate(("band", "lo2", "hi2", "lo3", "hi3"), 1):
        q[i] = add(key) + q[i]
    p.write_text("while l < h {".join(q))
    s = "hits.push(locate_at(\n            y, rem_off, a"
    edit(p, s, add("boundary") + "\n        " + s)


def run(l, existing):
    f = SRC / ("target-" + l) / "release/examples/sq_census"
    z = HOME / f"trips-wikidata-{l}"
    prior = HOME / f"trace-wikidata-{l}"
    scripts = HOME / f"edits-wikidata-{l}"
    if not existing:
        assert build(SRC, "sq_census", l) == f
        z.mkdir(exist_ok=True)
        stream = HOME / "wikidata.bz2"
        raw = stream.with_suffix(".raw")
        assert digest(stream) == WIKI and digest(raw) == RAW
        msg = read(f, stream, raw, z, prior)
        print(l, msg, flush=True)
    ref = rows(layout=l)
    with (z / "rows.tsv").open() as g:
        counts = [{k: int(v) for k, v in r.items()} for r in csv.DictReader(g, delimiter="\t")]
    totals = {"train": Counter(), "held": Counter()}
    for a, b in zip(ref, counts, strict=True):
        assert a == {k: v for k, v in b.items() if not k.startswith("sq_")}
        op = a["open"]
        if not op:
            continue
        file = f"{op:04}.hits"
        assert (scripts / file).read_bytes() == (z / file).read_bytes()
        c = Counter({k[3:]: v for k, v in b.items() if k.startswith("sq_")})
        assert c["success"] == 1 and c["alpha"] == 256 and c["seek"] == 4
        assert a["hits"] == c["guard"] == c["boundary"] + c["insert"] + c["full"] > 0
        assert c["suffix"] == a["suffix_bands"] and c["interior"] == a["interior_bands"]
        assert c["active"] <= a["aa_bands"] and c["range"] <= a["aa_bands"]
        assert c["recheck"] <= a["interior_recheck_bytes"]
        assert c["guard"] <= c["next"] <= 4 * c["guard"] and c["bytes"] <= 3 * c["guard"]
        c.update(search_bound=4 * (a["hits"] - 1).bit_length())
        totals["train" if op <= TRAIN else "held"].update(c)
    return dict(
        base=hit_control.BASE,
        exe=digest(f),
        rustc=RUST,
        rows=len(counts),
        layout=l,
        sha=digest(z / "rows.tsv"),
        stock=digest(prior / "rows.tsv"),
        **totals,
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--existing", action="store_true", help="read earlier observations")
    p.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    args = p.parse_args()
    if not args.existing:
        observe()
    both = {}
    for l in args.layout:
        result = run(l, args.existing)
        print(l, result, flush=True)
        both[l] = result["sha"]
        (ROOT / f"trips-{l}.json").write_text(json.dumps(result, sort_keys=True, indent=1) + "\n")
    assert len(set(both.values())) == 1
