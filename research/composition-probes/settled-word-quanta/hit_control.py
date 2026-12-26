"""F30. Add a verification-only RLE1 script and origin witness to the F27 control."""

from __future__ import annotations

import argparse
import hashlib
import json

import census
import numpy as np
import preedit
from band_control import BASE
from control import rows
from extended_corpora import CORPORA
from lab import FLAGS, HOME, RUST, append, build, digest, edit, read

SRC = HOME / "hit-control"

OBSERVE = r"""
        if crate::sq::observing() {
            let mut v=vec![o.bands.len() as u32, codes as u32, o.rle_meta.revert.len() as u32,
                    o.rle_meta.hits.len() as u32];
            v.resize(4+3*codes,0);
            let mut prev=0;
            for b in &o.bands {
                let code=b.code() as usize;
                let span=b.end()-prev;
                assert!(span>0 && code<codes);
                v[4+code]+=span;
                v[4+codes+code]+=1;
                if v[4+codes+code]==1{
                    v[4+2*codes+code]=span;
                }
                prev=b.end();
            }
            assert_eq!(prev as usize,m);
            let word=|id:usize| {
                let slot=&self.slots[id];
                if self.widths[id]==super::LONG {
                    super::super::long_word(slot,&self.long)
                }else{
                    &slot[..self.widths[id] as usize]
                }
            };
            let mut start=0;
            let mut last=None;
            let hits=&o.rle_meta.hits;
            for (i,&(row,old)) in o.rle_meta.revert.iter().enumerate() {
                let link=o.edges[row];
                assert_eq!((link>>bits)as usize,codes+i);
                assert_eq!(link&((1<<bits)-1),old&((1<<bits)-1));
                assert!(last.is_none_or(|r|r<row));
                last=Some(row);
                let source=(old>>bits) as usize;
                assert!(source<codes);
                let bytes=word(source);
                let mut j=start;
                let mut result=Vec::new();
                let mut at=0;
                while j<hits.len() && hits[j].row as usize==row {
                    let h=hits[j];
                    let pos=h.j as usize;
                    assert!(at<=pos && pos<bytes.len());
                    if pos>=4 {
                        assert_eq!(&bytes[pos-4..pos],&[h.letter;4]);
                    }
                    let n=bytes[pos] as usize;
                    result.extend_from_slice(&bytes[at..pos]);
                    result.extend(std::iter::repeat_n(h.letter,n));
                    at=pos+1;
                    j+=1;
                }
                assert!(j>start);
                result.extend_from_slice(&bytes[at..]);
                assert_eq!(result,word(codes+i));
                v.extend([row as u32,source as u32,(j-start)as u32]);
                for h in &hits[start..j] {
                    v.extend([h.j,u32::from(h.letter)]);
                }
                start=j;
            }
            assert_eq!(start,hits.len());
            assert_eq!(v.len(),4+3*(codes+o.rle_meta.revert.len())+2*start);
            crate::sq::keep(v);
        }"""

VERIFY = r"""
pub(crate) fn verify_hits(occurrences:&[usize],original:usize){
    ORIGINALS.with(|r|{
        let v=r.borrow();
        assert_eq!(v[1] as usize,original);
        let mut at=4+3*original;
        let mut count=occurrences[..original].to_vec();
        for (i,&n) in occurrences[original..].iter().enumerate(){
            assert_eq!(n,1);
            assert!(i<v[2] as usize);
            count[v[at+1]as usize]+=1;
            at+=3+2*v[at+2]as usize;
        }
        assert_eq!(at,v.len());
        assert_eq!(v[2]as usize,occurrences.len()-original);
        for (i,c) in count.into_iter().enumerate(){
            assert_eq!(c,v[4+i]as usize);
        }
    });
}
"""


def observe(tree=SRC):
    old = census.BASE
    try:
        census.BASE = BASE
        census.instrument(tree)
    finally:
        census.BASE = old
    src = tree / "src"
    append(src / "sq.rs", preedit.AUX + VERIFY)
    f = src / "open/out_tail_tour/program.rs"
    edit(f, "        self.len = end;", "        self.len = end;" + OBSERVE)
    edit(
        f,
        "        let mut w = std::io::BufWriter::new(std::fs::File::create(file).unwrap());",
        "        let mut w = Vec::<u8>::new();",
    )
    edit(
        f,
        "        w.flush().unwrap();",
        """        assert_eq!(w, std::fs::read(&file).unwrap());
        crate::sq::verify_hits(&occurrences,original);""",
    )
    edit(
        src / "placed/contiguous.rs",
        '            prog.trace(&buf.pre, &dst, &mut row, dir.join(format!("{open:04}.bin")));',
        """            let prior=std::path::Path::new(&args[4]);
            prog.trace(&buf.pre,&dst,&mut row,prior.join(format!("{open:04}.bin")));
            sq::save(dir.join(format!("{open:04}.hits")));""",
    )


def script(corpus, l, op):
    file = HOME / f"edits-{corpus}-{l}/{op:04}.hits"
    data = np.fromfile(file, dtype="<u4")
    bands, n, edits, hits = map(int, data[:4])
    assert len(data) == 4 + 3 * (n + edits) + 2 * hits
    masses, degree, first = data[4 : 4 + 3 * n].reshape(3, n)
    assert degree.sum() == bands and np.all((first == 0) == (masses == 0))
    assert np.all(first <= masses) and np.all(first[degree == 1] == masses[degree == 1])
    events = []
    index = 4 + 3 * n
    for _ in range(edits):
        row, code, k = map(int, data[index : index + 3])
        assert code < n and k >= 1
        index += 3
        choices = data[index : index + 2 * k].reshape(k, 2)
        index += 2 * k
        steps = tuple((int(j), int(a)) for j, a in choices)
        assert all(a < 256 for j, a in steps)
        assert all(a[0] < b[0] for a, b in zip(steps, steps[1:]))
        assert not events or events[-1][0] < row
        events.append((row, code, steps))
    assert index == len(data)
    v = np.fromfile(HOME / f"mass-{corpus}-{l}/{op:04}.mass", dtype="<u4")
    assert v[0] == bands and v[1] == n and np.array_equal(v[2 : 2 + n], masses)
    assert np.array_equal(v[2 + n :], [code for _, code, _ in events])
    return degree, first, events


def check(exe, l, corpus):
    bz = HOME / f"{corpus}.bz2"
    raw = bz.with_suffix(".raw")
    assert (digest(bz), digest(raw)) == CORPORA[corpus]
    prior = HOME / f"trace-{corpus}-{l}"
    target = HOME / f"edits-{corpus}-{l}"
    target.mkdir(exist_ok=True)
    msg = read(exe, bz, raw, target, prior).strip()
    assert digest(target / "rows.tsv") == digest(prior / "rows.tsv")
    records = [r for r in rows(corpus, l) if r["open"]]
    h = hashlib.sha256()
    for r in records:
        op = r["open"]
        degree, first, events = script(corpus, l, op)
        assert len(degree) == r["raw_words"] and len(events) == r["edit_words"]
        h.update(hashlib.sha256((target / f"{op:04}.hits").read_bytes()).digest())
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
