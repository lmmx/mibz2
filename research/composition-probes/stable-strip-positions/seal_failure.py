"""Preserve the first generated-test discrepancy. No decode or test required."""
import ast
from hashlib import sha256
from pathlib import Path
import sys
from profile import save


def main(work,out):
    rows=[]
    for l in "DJ":
        path=work/("s10-prop-"+l+".log")
        lines=path.read_text().splitlines()
        a,b=[ast.literal_eval(t.partition(":")[2]) for t in lines if t.strip().startswith(("left: [","right: ["))]
        bits=(len(a)-1).bit_length()
        assert len(a)==len(b)==648
        mask=(1<<bits)-1
        assert all(x&mask==y&mask for x,y in zip(a,b))
        print(l,[(t[:70]) for t in lines if t.startswith("seal ")])
        for i,v in enumerate((a,b)):
            diff=[i for i,(x,y) in enumerate(zip(a,b)) if x!=y]
            rows.append([l,("reference","candidate")[i],len(v),bits,len(diff),diff[0],v[diff[0]],
                         v[diff[0]]>>bits,sha256(repr(v).encode("ascii")).hexdigest()])
    assert [a[1:] for a in rows[:2]]==[a[1:] for a in rows[2:]]
    save(out/"initial_failure.tsv",
         "layout side m bits different first value code packed_vector_sha256".split(),rows)


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
