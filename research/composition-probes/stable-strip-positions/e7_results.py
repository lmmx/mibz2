"""Census and paid counts with E7.md's REP adjustment, including the two old builds."""
import argparse
import csv
from pathlib import Path
import re

import profile as stages
from profile import save, sha
import score

HERE = Path(__file__).resolve().parent
CAPTURES = 117
SPLITS = ("train", "held", "distinct")
OUTPUT = HERE/"results/E7"
SCORE = ["scope", "layout", "U_stock", "U_candidate", "ratio",
         "issue_only", "double_misses"] + ["delta_"+k for k in score.EVENTS]


def census(work, out):
    order = []
    for corpus, reference in (("wiki","stock"), ("h06","distinct")):
        path = HERE/"results"/(reference+".tsv")
        with path.open() as f:
            rows = [{k:int(v) for k,v in r.items()} for r in csv.DictReader(f,delimiter="\t")]
        e7 = []
        for r in rows:
            if not r["captured"]:
                continue
            split = "distinct" if reference=="distinct" else "train" if r["block"] < 217 else "held"
            s, n, m = r["strips"], r["n"], r["m"]
            use = s >= 205 and 20*s+20 <= max(m,17*s+12)
            if use:
                e7.append(f"E7 {s} {n} {m}")
            order.append([split,r["block"],n,m,s,int(use)])
        for layout in "DJ":
            stem = work/f"e7-{layout}-{corpus}"
            assert stem.with_suffix(".tsv").read_bytes() == path.read_bytes()
            lines = stem.with_suffix(".path").read_text().splitlines()
            assert lines[:-1] == e7
            print(layout,lines[-1],len(e7),"dual arrivals")
    assert [r[1] for r in order if not r[-1]] == [79,97]
    save(out/"paths.tsv", ["slice","block","n","m","strips","e7"], order)
    return order


def corrections(out):
    with (out/"paths.tsv").open() as f:
        rows=list(csv.DictReader(f,delimiter="\t"))
    eligible=[sum(int(r["strips"]) for r in rows if r["slice"]==k and int(r["e7"])) for k in SPLITS]
    assert eligible==[365856,378927,435712]
    return dict(zip(SPLITS,[(3 - 12 * .022 * 4.881) * s for s in eligible]))


def training(work, out):
    extra = dict(arrivals=">::induced_arrivals", builder="::slots::build_arrivals",
                 contact="::slots::eliminate_arrivals", cold="::slots::put_long")
    stages.LABEL.update(extra)
    raw,parts,audit,hashes=[],[],[],[]
    for layout in "DJ":
        name = f"e7-sim-{layout}"
        stem = name+"-wiki-217"
        check = (work/f"{stem}.check").read_text().strip()
        assert check == (work/f"stock-sim-{layout}-wiki-217.check").read_text().strip()
        audit += stages.code(work,name,layout)
        groups = re.split(r"\n(?=[0-9a-f]{16} <)", (work/(name+".asm")).read_text())
        for fn in extra.values():
            s, = [s for s in groups if s.partition("\n")[0].endswith(fn+">:")]
            audit.append([layout,fn,sha(s.encode()),len(s.splitlines())-1,s.count("%ymm"),
                          s.count("%xmm"),s.count("vpshufb"),s.count("tzcnt")])
        cg = work/f"{stem}.cg"
        names,t = stages.arcs(cg)
        hashes.append([layout,sha((work/"bin"/name).read_bytes()),sha(cg.read_bytes()),check])
        raw += [[layout,k]+v for k,v in t.items()]
        for k in ("reduce","nodes","eliminate","bottom"):
            assert t[k][0]==2, (layout,k,t[k][0])
        assert t["builder"][0]==t["contact"][0]==115 and t["arrivals"][0]==117
        for k,more in (("reduce","arrivals"),("nodes","builder"),("eliminate","contact")):
            t[k]=[x+y for x,y in zip(t[k],t[more])]
        # The two declined calls enter both constructors. Stages checks
        # direct captures. Preserve the uncombined calls in arcs.tsv.
        before = dict(stages.LABEL)
        for key in extra:
            del stages.LABEL[key]
        groups=stages.stages(t,CAPTURES,{"reduce":119,"bottom":2})
        stages.LABEL.update(before)
        parts += [[layout,k]+v[1:] for k,v in groups.items()]
    save(out/"arcs.tsv",["layout","arc"]+names,raw)
    save(out/"parts.tsv",["layout","stage"]+names[1:],parts)
    save(out/"machine.tsv",["layout","fn","objdump_sha256","lines","ymm","xmm","vpshufb","tzcnt"],audit)
    save(out/"inputs.tsv",["layout","binary_sha256","simulation_sha256","check"],hashes)
    rows = score.training(out,"DJ",corrections(out)["train"])
    save(out/"score.tsv",SCORE,rows)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("work",type=Path)
    p.add_argument("mode",choices=["census","training","workers"])
    p.add_argument("--out",type=Path,default=OUTPUT)
    a=p.parse_args()
    a.out.mkdir(exist_ok=True,parents=True)
    if a.mode=="census":
        census(a.work,a.out)
    elif a.mode=="training":
        training(a.work,a.out)
    else:
        save(a.out/"worker_score.tsv",SCORE,
             score.workers(a.out,a.work,"e7","DJ",SPLITS,corrections(a.out)))


if __name__=="__main__":
    main()
