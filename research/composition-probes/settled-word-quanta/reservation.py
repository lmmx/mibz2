"""F11a. Support of a fixed store at seal and an actual length bound per block."""
import argparse
from collections import Counter
import csv
import io
import json
import numpy as np

from admission import SHORT,total
from geometry import traces
from group_work import table
from lab import FLAGS, HOME, digest
from runs import split_runs
from wire_checks import admissions

GROUPS=(4,8,16)
LIMITS=("clip","whole","page","const")
GUARDS=("native","u16")


def entries(t,q,r):
    # At most one band per allocated node plus 255 extra cuts when
    # intersected with monotonically increasing alphabet endpoints.
    assert q["open"]==r["open"] and r["sq_seals"]==1
    assert r["sq_bands"]<=r["sq_allocated"]+256
    for k,v in r.items():
        if k.startswith("sq_") and not k.endswith("steps"):
            q[k]=v
    q["bands"]=r["sq_bands"]
    q["raw"]=t.original
    q["reset"]=r["sq_allocated"]+256+SHORT
    w=t.widths
    high=max(128,((int(w.max())+63)//64)*64)
    q["maximum"]=high
    q["under4k"]=int(high<=4096)
    short=w[(w>=1)&(w<=16)]
    cells=(np.arange(1,17)+3)//4
    allids=np.bincount(short,minlength=17)[1:]
    before=w[:t.original]
    raw=np.bincount(before[before<=16],minlength=17)[1:]
    assert not (before==0).any() and raw[0]==256
    limit=(512-4)//cells+1
    spill=np.maximum(0,raw-limit).sum()
    hot=allids<=limit
    extent=SHORT+q["old_long"]+spill
    q["actual"]=int(extent)
    q["raw_spill"]=int(spill)
    q["miss_short"]=int(np.maximum(0,allids-limit).sum())
    q["raw_fits"]=int(spill==0)
    q["final_fits"]=int(hot.all())
    q["retry"]=int(extent+q["edit"]>q["stop"])
    q["regenerate"]=int(extent>q["stop"])
    q["redirects"]=q["editing_short"]
    for g in GUARDS:
        preflight=q["stop"] if g=="native" else 65535
        use=q["reset"]<=preflight
        q[g+"_try"]=int(use)
        q[g+"_reseal"]=int(use and q["regenerate"])
        q[g+"_second"]=int(use and q["retry"] and not q["regenerate"])
        ok=use and hot.all() and not q["retry"] and high<=16384
        q[g+"_ok"]=int(ok)
        assert not ok or q["strict4"]
    for n in (65,129):
        late=w[t.original:]
        late=late[late>=n]
        q[f"late{n}"]=len(late)
        q[f"late_data{n}"]=late.sum()
        q[f"late_vec{n}"]=((late+15)//16).sum()
        q[f"late_part{n}"]=(late%16!=0).sum()
        q[f"late_tail{n}"]=(late%64+64).sum()
        sel=before[before>=n]
        assert len(sel)==q.get(f"sq_words{n}",0) and sel.sum()==q.get(f"sq_bytes{n}",0)
    return high


def count(t,q,r):
    high=entries(t,q,r)
    width=t.lengths
    starts,ends,shorts,exit_long=split_runs(t,width>16)
    output=np.r_[0,t.ends]
    room=output[-1]-output[starts]
    pages=t.sizes.cumsum()
    which=np.searchsorted(pages,starts,side="right")
    which[shorts+exit_long.astype(int)==0]-=1
    left=pages[which]-starts
    assert left.max()<=256 and np.all(left>=shorts+exit_long)
    length=np.where(exit_long,width[ends-1],0)
    rounded=((length+63)//64)*64
    clips=output[-1]-output[ends-1]<rounded
    # "page" is an upper estimate. A previously failed test in the
    # same page stays failed even if the shorter remaining page later fits.
    limits=dict(clip=4096+128,whole=4096+high,page=16*left+high,const=65536+128)
    for kind,min_room in limits.items():
        eligible=(room>=min_room)&(output[-1]>=65536+128)
        if kind=="page":
            fail=np.full(len(t.sizes),len(starts),dtype="i8")
            bad=np.flatnonzero(~eligible)
            np.minimum.at(fail,which[bad],bad)
            eligible=np.arange(len(starts))<fail[which]
        assert np.all(room[eligible]>=16*left[eligible]+128)
        for k in GROUPS:
            full=np.where(eligible,shorts//k,0)
            mask=eligible & exit_long & (left-k*full>=k)
            n=np.where(mask,shorts,k*full)
            a=mask & (length>128)
            ticket=a & ~clips
            called=a & clips
            if kind!="clip":
                assert not called.any()
            touched=mask|(full!=0)
            last=shorts-n+(exit_long&~mask)
            assert last.sum()+n.sum()+mask.sum()==len(t.codes)
            count=(rounded[ticket]-128)//64
            v=dict(groups=full.sum(),views=touched.sum(),shorts=n.sum(),exits=mask.sum(),
                   selected=a.sum(),exact_short=shorts.sum()-n.sum(),
                   exact_long=(exit_long&~mask).sum(),exact_pages=np.unique(which[last>0]).size,
                   clamp=np.sum(touched & (room<65536+128)),clip=called.sum(),
                   more1=np.sum(count==1),more2=np.sum(count==2),more3=np.sum(count==3),
                   more4=np.sum(count==4),even=np.sum(count%2==0),more=count.sum(),
                   extra_pairs=np.maximum(0,(count-3)//2).sum(),
                   exact_multiple=(length[ticket]%64==0).sum())
            prefix=f"{kind}{k}_"
            q.update({prefix+key:z for key,z in v.items()})
            if kind=="clip":
                for key,z in v.items():
                    old=f"h128k{k}_"+key
                    if old in q:
                        assert q[old]==z,(q["open"],key,z,q[old])
    return {k:int(v) for k,v in q.items()}


def census(split,layout):
    name="wikidata" if split in ("train","held") else split
    current=table(HOME/f"current-{name}-{layout}/rows.tsv")
    return [count(t,Counter(q),current[t.row["i"]])
            for q,t in zip(admissions(split),traces(split,layout),strict=True)]


def report(rows):
    a=total(rows)
    out={k:a[k] for k in ("blocks","under4k","raw_fits","final_fits","raw_spill","miss_short")}
    for g in GUARDS:
        t=total(rows,g+"_try")
        x=total(rows,g+"_ok")
        y={k:x[k] for k in ("blocks","output","visits","long","h128_visits","h128_bytes")}
        y["short"]=x["visits"]-x["long"]
        y["attempted"]=t["blocks"]
        y["reseal"]=t[g+"_reseal"]
        y["retry"]=t[g+"_second"]
        y["seed_all"]=t["sq_bytes129"]
        y["seed_used"]=x["sq_bytes129"]
        for k in GROUPS:
            for kind in LIMITS:
                name=kind+str(k)
                y[name]={key.removeprefix(name+"_"):v for key,v in x.items() if key.startswith(name+"_")}
        out[g]=y
    return out


if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--split",choices=["train","held","c07","c06","c05","c04"],default="train")
    args=p.parse_args()
    a,b=[census(args.split,k) for k in FLAGS]
    assert a==b
    f=io.StringIO()
    w=csv.DictWriter(f,fieldnames=sorted(set().union(*(x.keys() for x in a))),delimiter="\t",
                     lineterminator="\n",restval="0")
    w.writeheader()
    w.writerows(a)
    path=HOME/f"reservation-{args.split}.tsv"
    path.write_text(f.getvalue())
    print(json.dumps(dict(split=args.split,sha=digest(path),summary=report(a)),
                     sort_keys=True,indent=1))
