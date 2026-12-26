"""F8a price inputs. Actual joint support on unmodified post-edit traces."""
import argparse
from collections import Counter
import csv
import hashlib
import io
import json
import numpy as np

from geometry import analyze, traces
from lab import FLAGS, HOME
from runs import split_runs

SHORT = 17 * 512
HEADS = (64, 128)
SIZES = (2, 4, 8, 16)


def ids(t, q):
    widths = t.widths
    stop = (1 << min(16, 32 - t.row["bits"])) - 1
    short = widths <= 16
    suffix = widths[~short]
    assert suffix.size > 0
    edit = widths.size - t.original
    old = int(np.sum(widths[:t.original] > 16))
    raw = int(suffix.sum())
    assert raw == t.row["seal_long_bytes"] + t.row["edit_tape_bytes"]
    peak = SHORT + old + edit
    hz = np.bincount(t.codes, minlength=widths.size)
    ok = peak <= stop and widths.max() <= 16384
    q.update(stop=stop, tape=raw, old_long=old, edit=edit, peak=peak,
             bound=SHORT+t.original-256, suffix=peak-SHORT,
             editing_short=np.sum(widths[t.original:]<=16),
             fit_raw=int(SHORT+t.original-256<=stop))
    counts = np.bincount(widths[short],minlength=17)
    # One bound per ordinal start. For zero-width edits still take a cell.
    for scale in (4, 8):
        steps = np.maximum(1, (np.arange(17)+scale-1)//scale)
        fit = ok and (counts*steps).max() <= 512
        q["strict"+str(scale)] = int(fit)
        q["bytes"+str(scale)] = counts @ steps * scale
        loc = np.full(len(widths),-1,dtype="i8")
        within = np.zeros(64, dtype="i8")
        for w in range(17):
            sel = np.flatnonzero(widths==w)
            loc[sel] = (w*512 + steps[w]*np.arange(len(sel))) * scale
        if fit:
            assert np.all(loc[short]//(scale*512)==widths[short])
            assert np.all(loc[short]+widths[short] <= SHORT*scale)
            live = short & (hz>0)
            starts = loc[live]
            lines = np.unique(starts//64)
            np.add.at(within, lines%64, 1)
            q[f"crowded{scale}"] = hz[live][within[starts//64%64]>8].sum()
            # Price the mean over alignments allowed by a 16-byte aligned
            # allocator, as well as the nominal +0 split exposure.
            q[f"split{scale}"] = hz[live][starts%64>48].sum()
            q[f"split4x{scale}"] = sum(hz[live][(starts+s)%64>48].sum()
                                               for s in (0,16,32,48))
        else:
            q[f"crowded{scale}"] = q[f"split{scale}"] = q[f"split4x{scale}"] = 0
    strict = q["strict8"]
    # Original byte tape. A 16-bit view only requires starts to fit,
    # with a separately checked continuation. Do not truncate the end.
    q["start16"] = strict * int(raw-suffix[-1] < 65536)
    q["tape16"] = strict * int(raw <= 65536)
    q["zero16"] = max(0,65536-raw)
    q["offset2"] = strict * int(np.sum((suffix[:-1]+1)//2) < 65536)
    q["offset4"] = strict * int(np.sum((suffix[:-1]+3)//4) < 65536)
    # Direct codes occupy variable cell extents. Reserve the old dense
    # append for every edit. After success move its LONGs beyond it.
    for scale in (4, 8, 16, 32):
        sizes = (suffix + 2 + scale - 1)//scale
        bound = SHORT + sizes.sum() + edit
        q[f"direct_peak{scale}"] = bound
        q[f"direct_data{scale}"] = (bound-SHORT)*scale
        for b in (14, 15):
            q[f"d{b}s{scale}"] = strict * int(bound<=min(1<<b,stop))
    # The record has a two-byte length and one complete first head.
    # Unlike a variable record it also needs a pointer to the rest.
    # The lower bound below grants the pointer in existing descriptor space.
    for head in HEADS:
        peak = SHORT + (head//8+1)*len(suffix) + edit
        q[f"fixed_peak{head}"] = peak
        q[f"fixed{head}"] = strict * int(peak<=min(1<<15,stop))
        # Encode exact width for 17..head with b bits per width. Reserve
        # a conventional fallback append and large body suffix.
        m = np.bincount(suffix[suffix<=head],minlength=head+1)
        for b in (4,5,6):
            limit = SHORT + (head-16)*(1<<b) + (suffix>head).sum() + edit
            q[f"w{head}b{b}"] = strict * int(m.max()<=1<<b and limit<=stop)
    return q


def grouped(t,q):
    width = t.lengths
    long = width>16
    starts,stops,shorts,ex = split_runs(t,long)
    ends = np.r_[0,t.ends]
    left = ends[-1] - ends[starts]
    page_end = t.sizes.cumsum()
    # A LONG at a page end creates an empty final run. Assign that
    # run to the previous page. Its group and exit counts are zero.
    which = np.searchsorted(page_end, starts, side="right")
    which[shorts + ex.astype(int)==0] -= 1
    limit = page_end[which]
    assert np.all(stops<=limit)
    for head in HEADS:
        ok = (left>=4096+head)&(ends[-1]>=65536+head)
        for k in SIZES:
            full = np.where(ok,shorts//k,0)
            used = k*full
            exits = ok & ex & (starts+used+k<=limit)
            inside = np.where(exits,shorts,used)
            actions = width[stops[exits]-1]>head
            rest = shorts-inside + (ex & ~exits)
            assert np.all(rest>=0)
            assert inside.sum()+exits.sum()+rest.sum()==len(t.codes)
            assert np.all(shorts[exits]-used[exits]<k)
            assert np.all((inside<=shorts)&(used<=inside))
            touched = (full>0)|exits
            x = dict(groups=full.sum(), views=touched.sum(),
                     clamp=np.sum(touched & (left<65536+head)),
                     exits=exits.sum(), selected=actions.sum(), shorts=inside.sum(),
                     exact_short=(shorts-inside).sum(), exact_long=(ex&~exits).sum(),
                     exact_pages=np.unique(which[rest>0]).size)
            q.update({f"h{head}k{k}_{key}": val for key,val in x.items()})
        v = width[long]
        q[f"h{head}_extra"] = ((np.maximum(0,v-head)+63)//64).sum()
        q[f"h{head}_stores"] = len(v)*head + 64*q[f"h{head}_extra"]
        large = t.widths[t.widths>head]
        q[f"h{head}_tail"] = (large%64+64).sum()
    return q


def one(t,layout,split):
    q = Counter()
    cuts = {h+1:Counter() for h in HEADS}
    analyze(t,q,cuts,Counter())
    for n,y in cuts.items():
        for key in ("visits","bytes","codes","code_bytes","fast","tile_full64","tile_full16",
                    "tile_partial16","tile_zero","tile_bytes","tile_count"):
            q[f"h{n-1}_{key}"] = y[key]
    q["open"] = t.row["open"]
    if split=="train":
        pre = HOME / f"preedit-{layout}/{q['open']:04}.ids"
        q["bands"] = np.fromfile(pre,dtype="<u4",count=1)[0]
    ids(t,q)
    grouped(t,q)
    return {k:int(v) for k,v in q.items()}


def total(rows, guard=None):
    a = Counter()
    for row in rows:
        if guard is None or row[guard]:
            a.update(row)
    return a


def summary(rows):
    allrows = total(rows)
    tests = ["strict4","strict8","start16","tape16","offset2","offset4"]
    tests += [f"d{b}s{s}" for s in (4,8,16,32) for b in (14,15)]
    tests += [f"fixed{n}" for n in HEADS]
    tests += [f"w{n}b{b}" for n in HEADS for b in (4,5,6)]
    r = {}
    for guard in tests:
        a = total(rows,guard)
        n = a["visits"]-a["long"]
        r[guard] = dict(blocks=a["blocks"],output=a["output"],visits=a["visits"],
                        long=a["long"],short=n,groups=a["h128k8_groups"],
                        hot=a["h128k8_shorts"],exit=a["h128k8_exits"],
                        omitted=a["h128_bytes"],eligible_tape=a["tape"])
    assert r["strict8"]["blocks"]==allrows["strict8"]
    return r


if __name__=="__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--split",default="train",choices=["train","held","c07","c06","c05","c04"])
    opts=p.parse_args()
    d,j=[[one(t,layout,opts.split) for t in traces(opts.split,layout)] for layout in FLAGS]
    assert d==j and d
    out=io.StringIO()
    w=csv.DictWriter(out,fieldnames=list(d[0]),delimiter="\t",lineterminator="\n")
    w.writeheader()
    w.writerows(d)
    data=out.getvalue().encode()
    (HOME/f"admission-{opts.split}.tsv").write_bytes(data)
    print(json.dumps(dict(split=opts.split,digest=hashlib.sha256(data).hexdigest(),
                          results=summary(d)),sort_keys=True,indent=2))
