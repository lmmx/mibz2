"""Repeat P11's controls and evaluate the two uses of J1."""
from collections import Counter
import csv
from pathlib import Path
import sys
import p11
from profile import save,sha

P=Path(__file__).resolve().parent
NAMES=p11.FIELDS+p11.EXTRA
EXTRA=[a+d for a in ("bands","chunks") for d in
       ("-epoch","-flat","-last","-epoch-last","-flat-last")]


def main(work, out):
    def read(name):
        with (P/"results"/(name+".tsv")).open() as f:
            return list(csv.DictReader(f,delimiter="\t"))
    ref={(int(d["block"]),d["method"]):d for d in read("P11/counts")}
    modes=p11.MODES+EXTRA
    total={m:Counter() for m in modes}
    data=work/"p11.trace"
    assert sha(data.read_bytes())==read("P11/inputs")[0]["trace_sha256"]
    rows=[]
    with data.open("rb") as f:
        src=p11.Reader(f)
        for old in read("P3")[:-1]:
            r={k:int(v) for k,v in old.items()}
            i=r["block"]
            block=p11.Block(src,r)
            for m in modes:
                c=p11.check(block,m)
                assert c["where_reads"]==int(ref[i,"nested"]["where_reads"])
                if m in p11.MODES:
                    assert all(int(ref[i,m][field])==c[field] for field in p11.FIELDS)
                else:
                    rows.append([i,m]+[c[k] for k in NAMES])
                total[m].update(c)
        assert not f.read(1)
    summary=[]
    for m in modes:
        c=total[m]
        summary.append([m]+[c[k] for k in NAMES])
        print(f"{m:18}",*[c[k] for k in "link_reads source_u16 second third all_prefix queue_seg skip cut epoch_start ordinal".split()])
    out.mkdir(parents=True,exist_ok=True)
    save(out/"counts.tsv",["block","method"]+NAMES,rows)
    save(out/"summary.tsv",["method"]+NAMES,summary)


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
