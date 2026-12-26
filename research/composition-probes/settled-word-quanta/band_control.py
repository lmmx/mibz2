"""F27d. Reference observer only. Verify creation counts before using them in prices."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

import census
import preedit
from control import rows
from extended_corpora import CORPORA
from lab import FLAGS, HOME, RUST, append, build, digest, edit, read

BASE = "a60552acc7deef25c68515f50932acc87cb3634f"
SRC = HOME / "band-control"

OBSERVE = r"""
        if crate::sq::observing() {
            let mut v = vec![o.bands.len() as u32, u32::try_from(codes).unwrap()];
            v.resize(2 + codes, 0);
            let mut previous = 0;
            for &band in &o.bands {
                let end = band.end();
                let c = band.code() as usize;
                assert!(end > previous && c < codes);
                if c >= 256 && self.widths[c] != super::LONG {
                    assert_eq!(v[2+c], 0, "second short band");
                }
                v[2+c] += end-previous;
                previous=end;
            }
            assert_eq!(previous as usize, m);
            assert!(v[258..].iter().all(|&count| count>0));
            for (i, &(row, old)) in o.rle_meta.revert.iter().enumerate() {
                let final_edge = o.edges[row];
                assert_eq!((final_edge >> bits) as usize, codes+i);
                assert_eq!((final_edge^old)&((1u32<<bits)-1),0);
                assert!(((old >> bits) as usize)<codes);
                v.push(old >> bits);
            }
            assert_eq!(v.len(),2+self.widths.len());
            crate::sq::keep(v);
        }"""

CHECK = r"""
        assert_eq!(w, std::fs::read(&file).unwrap());
        crate::sq::check_mass(&occurrences, original);
"""

VERIFY = r"""
pub(crate) fn check_mass(visits: &[usize], codes:usize) {
    ORIGINALS.with(|saved| {
        let full=saved.borrow();
        assert_eq!(full[1] as usize,codes);
        assert_eq!(full.len(),2+visits.len());
        let mut restored=visits[..codes].to_vec();
        for (i,&old) in full[codes+2..].iter().enumerate() {
            assert_eq!(visits[codes+i],1);
            restored[old as usize]+=1;
        }
        for (i,&n) in restored.iter().enumerate() {
            assert_eq!(n,full[i+2] as usize,"band multiplicity {i}");
        }
    })
}
"""


def observe():
    original = census.BASE
    try:
        census.BASE = BASE
        census.instrument(SRC)
    finally:
        census.BASE = original
    src = SRC / "src"
    append(src / "sq.rs", preedit.AUX + VERIFY)
    prog = src / "open/out_tail_tour/program.rs"
    edit(prog, "        self.len = end;", "        self.len = end;" + OBSERVE)
    edit(
        prog,
        "        let mut w = std::io::BufWriter::new(std::fs::File::create(file).unwrap());",
        "        let mut w = Vec::<u8>::new();",
    )
    edit(prog, "        w.flush().unwrap();", CHECK)
    edit(
        src / "placed/contiguous.rs",
        '            prog.trace(&buf.pre, &dst, &mut row, dir.join(format!("{open:04}.bin")));',
        """            let prior=std::path::Path::new(&args[4]);
            prog.trace(&buf.pre, &dst, &mut row, prior.join(format!("{open:04}.bin")));
            sq::save(dir.join(format!("{open:04}.mass")));""",
    )


def check(exe, l, corpus):
    bz = HOME / (corpus + ".bz2")
    raw = bz.with_suffix(".raw")
    assert (digest(bz), digest(raw)) == CORPORA[corpus]
    prior = HOME / f"trace-{corpus}-{l}"
    target = HOME / f"mass-{corpus}-{l}"
    target.mkdir(exist_ok=True)
    msg = read(exe, bz, raw, target, prior).strip()
    assert digest(target / "rows.tsv") == digest(prior / "rows.tsv")
    records = [r for r in rows(corpus, l) if r["open"]]
    hashes = hashlib.sha256()
    prefix = 0
    for r in records:
        op = r["open"]
        b = (target / f"{op:04}.mass").read_bytes()
        n = r["raw_words"]
        assert int.from_bytes(b[4:8], "little") == n
        assert len(b) == 4 * (2 + n + r["edit_words"])
        original = (HOME / f"preedit-{l}" if corpus == "wikidata" else prior) / f"{op:04}.ids"
        if original.exists():
            prefix += 1
            assert b[:4] + b[8 + 4 * n :] == original.read_bytes()
        hashes.update(hashlib.sha256(b).digest())
    return dict(
        source=BASE,
        rustc=RUST,
        exe=digest(Path(exe)),
        layout=l,
        corpus=corpus,
        check=msg,
        programs=len(records),
        f2=prefix,
        ordered=hashes.hexdigest(),
        tsv=digest(target / "rows.tsv"),
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--existing", action="store_true")
    p.add_argument("--layout", choices=FLAGS, nargs="+", default=list(FLAGS))
    p.add_argument("--corpus", nargs="+", choices=CORPORA, default=["wikidata", "c07", "c06"])
    a = p.parse_args()
    if not a.existing:
        observe()
    for l in a.layout:
        exe = build(SRC, "sq_census", l)
        for corpus in a.corpus:
            print(json.dumps(check(exe, l, corpus), sort_keys=True), flush=True)
