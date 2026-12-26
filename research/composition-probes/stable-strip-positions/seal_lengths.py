"""Verify the matched-length reference and retain all fresh-vs-warm differences."""
import ast
import csv
from hashlib import sha256
from pathlib import Path
import sys

from profile import save


def main(work,out):
    with (out/"initial_failure.tsv").open() as f:
        prior={(r["layout"],r["side"]): r["packed_vector_sha256"]
               for r in csv.DictReader(f,delimiter="\t")}
    rows=[]
    for l in "DJ":
        stream=(work/("s10h-prop-"+l+".log")).read_text()
        assert "test result: ok. 4 passed" in stream
        assert "stable columns 5411 built 4161 accepted 294 changed 97 hits 201805 widths 63" in stream
        lines=stream.splitlines()
        for side,temp in [("reference","cold"),("candidate","warm")]:
            record,=[v for v in lines if v.startswith("initial_old_"+temp+" ")]
            nums=ast.literal_eval(record.partition(" ")[2])
            digest=sha256(repr(nums).encode("ascii")).hexdigest()
            assert digest==prior[l,side]
        group=[list(map(int,v.split()[1:])) for v in lines if v.startswith("warm_seal ")]
        assert group[0]==[5898,648,335,188,1174,239]
        assert all(h<1024 and s<1024<=b and 0<d<=m for n,m,h,s,b,d in group)
        if l=="D":
            rows=group
        assert rows==group
        print(l,len(group),sum(r[-1] for r in group),"both reference vectors matched")
    save(out/"lengths.tsv","n m header cold_tail warm_tail different".split(),rows)


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
