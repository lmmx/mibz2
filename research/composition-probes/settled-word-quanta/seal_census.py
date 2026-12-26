"""F11. Joint proof costs at the real deferred seal, no candidate code."""
from collections import Counter
import json
import numpy as np

from admission import SHORT
from geometry import traces
from group_work import table
from lab import FLAGS, HOME
from wire_checks import admissions


def one(layout):
    rows=table(HOME/f"current-wikidata-{layout}/rows.tsv")
    q=Counter()
    guard=Counter()
    high=Counter()
    for t,x in zip(traces("train",layout),admissions("train"),strict=True):
        s=rows[t.row["i"]]
        assert s["open"]==t.row["open"]==x["open"]
        assert s["sq_seals"]==1
        assert s["sq_retained"]==s["retained"]
        assert s["sq_bands"]==x["bands"]
        assert s["sq_long_bands"]+s["sq_literal_bands"]+s["sq_short_bands"]==x["bands"]
        assert 256+s["sq_short_bands"]+x["old_long"]==t.original
        assert s["scan_long"]==s["sq_verified"]==x["old_long"]
        assert s["scan_bytes"]==s["seal_long_bytes"]
        assert s["sq_windows129"]<=s["sq_windows65"]<=s["scan_windows"]
        q.update({k:v for k,v in s.items() if k.startswith("sq_")})
        q.update(blocks=1,output=x["output"],original=t.original,
                 windows=s["scan_windows"],tape=s["scan_bytes"],stop=x["stop"],
                 edits=x["edit"],long_edits=x["dict_long"]-x["old_long"])
        for cut in (65,129):
            width=t.widths[:t.original]
            orig=width[width>=cut]
            new=t.widths[t.original:]
            late=new[new>=cut]
            assert s[f"sq_words{cut}"]==len(orig)
            assert s[f"sq_bytes{cut}"]==orig.sum()
            assert s[f"sq_vec{cut}"]==np.sum((orig+15)//16)
            assert s[f"sq_part{cut}"]==np.sum(orig%16!=0)
            q[f"edit_seed{cut}"]+=len(late)
            q[f"edit_bytes{cut}"]+=late.sum()
            q[f"edit_vec{cut}"]+=np.sum((late+15)//16)
            q[f"edit_part{cut}"]+=np.sum(late%16!=0)
        # A nonempty node may be cut at up to 255 symbol boundaries.
        # Count conservative caps before the first slot is produced.
        assert x["bands"]<=s["sq_allocated"]+256
        bounds={"allocated":s["sq_allocated"]+256,"most":s["sq_most"]+256,
                "retained":s["sq_retained"],"bands":x["bands"],
                "nonliteral":x["bands"]-s["sq_literal_bands"],
                "sealed":t.original-256,"suffix":x["old_long"]}
        for k,b in bounds.items():
            high[k]=max(high[k],b)
            guard[k]+=int(SHORT+b<=x["stop"])
            guard[k+"_edits"]+=int(SHORT+b+x["edit"]<=x["stop"])
            guard[k+"_u16"]+=int(SHORT+b<=65535)
        step=(np.arange(1,17)+3)//4
        short=t.widths[(t.widths>0)&(t.widths<=16)]
        before=t.widths[:t.original]
        pre=np.bincount(before[before<=16],minlength=17)[1:]
        counts=np.bincount(short,minlength=17)[1:]
        assert pre[0]==256
        ok=bool((counts*step<=512).all() and x["peak"]<=x["stop"]
                and t.widths.max()<=16384)
        assert ok==bool(x["strict4"])
        # Width zero has a canonical ID and has no committed bytes.
        def fixed(count):
            return bool(((count-1)*step+4<=512).all())
        strict=ok and fixed(counts)
        guard.update(strict=int(ok),whole_at_seal=int(fixed(pre)),whole=int(strict),
                     whole_bytes=x["output"]*int(strict),
                     strict_words=x["h128_visits"]*int(strict),
                     strict_bytes=x["h128_bytes"]*int(strict),
                     failed_after=int(fixed(pre) and not fixed(counts)))
        # Current metadata counts already folded word tails for every
        # admitted program. Include every seed cost on the failed ones.
        for k in ("sq_bytes65","sq_vec65","sq_bytes129","sq_vec129","sq_words65",
                  "sq_words129","sq_windows65","sq_windows129"):
            q[k+"_unqualified"]+=s[k]*int(not strict)
    return dict(total=q,guard=guard,maxima=high)


if __name__=="__main__":
    d,j=[one(layout) for layout in FLAGS]
    assert d==j
    print(json.dumps(d,sort_keys=True,indent=2,default=int))
