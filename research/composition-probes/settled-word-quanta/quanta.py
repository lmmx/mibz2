"""F8. Deterministic price inputs for final word, tape and position codes."""
import argparse
from collections import Counter, defaultdict
import json
import numpy as np

from geometry import traces
from lab import RAW, FLAGS, HOME, digest
from runs import split_runs

HEADS=(32,64,96,128,192,256)
STRIDES=(512,768,1024)


def recover(t,raw,hz,c):
    """Match a live final short to its first occurrence and check the rest."""
    starts=t.ends-t.lengths
    off=t.row["start"]
    data=np.zeros(t.row["program_bytes"]+16,dtype=np.uint8)
    data[:-16]=raw[off:off+t.row["program_bytes"]]
    win=np.lib.stride_tricks.sliding_window_view(data,16)
    short=np.flatnonzero(t.lengths<=16)
    ids=t.codes[short]
    first=np.full(len(t.widths),len(t.codes),dtype=np.int64)
    np.minimum.at(first,ids,short)
    canonical=np.zeros((len(first),16),dtype=np.uint8)
    live=first<len(t.codes)
    canonical[live]=win[starts[first[live]]]
    got=win[starts[short]]
    mask=np.arange(16)<t.widths[ids,None]
    assert not ((got!=canonical[ids])&mask).any()
    c["matches"]+=len(short)
    c["bytes"]+=t.lengths[short].sum()
    c["unseen"]+=np.sum((t.widths<=16)&(hz==0))
    # Count exact word aliases. Absent words consume their own code.
    for n in range(1,17):
        pre=np.arange(t.widths.size)<t.original
        use=np.flatnonzero((t.widths==n)&pre&live)
        uniq=np.unique(canonical[use,:n],axis=0)
        c[f"sealed{n}"]+=np.sum(pre&(t.widths==n))
        c[f"used{n}"]+=len(use)
        c[f"aliases{n}"]+=len(use)-len(uniq)
        c[f"max{n}"]=max(c[f"max{n}"],int(np.sum(pre&(t.widths==n))))


def allocate(t,hz,stride,cut,scale,low,q,final):
    """Class size (high widths) or row stride (low widths), in 8B or 4B cells."""
    widths=t.widths
    orig=t.original
    stop=(1<<min(16,32-t.row["bits"]))-1
    # Keeping the original lens and slot arrays until the edit is accepted
    # makes the seal and post-edit capacities separate conditions.
    bound=stride*(cut+1)
    hotlen=len(widths) if final else orig
    tokens=np.full(len(widths),-1,dtype=np.int64)
    units=(widths+scale-1)//scale
    units=np.maximum(1,units)
    if low:
        assert cut==15 and scale==8
        used=bytearray(bound)
        row=[0]*16
        for i,w in enumerate(map(int,widths[:hotlen])):
            if w>cut:
                continue
            off=row[w]*16+w
            k=int(units[i])
            while off+k<=bound and (used[off] or (k==2 and used[off+1])):
                off+=16
                q["probes"]+=1
            if off+k<=bound:
                used[off:off+k]=bytes([1])*k
                row[w]=off//16+1
                tokens[i]=off
    else:
        for w in range(cut+1):
            idx=np.flatnonzero(widths[:hotlen]==w)
            step=max(1,(w+scale-1)//scale)
            take=idx[:stride//step]
            tokens[take]=w*stride+np.arange(len(take))*step
    chosen=tokens>=0
    indices=tokens[chosen]
    extracted=indices%16 if low else indices//stride
    assert (extracted==widths[chosen]).all()
    assert np.unique(indices).size==len(indices)
    assert (indices+units[chosen]<=bound).all()
    if not low:
        assert np.array_equal(tokens[:256],stride+np.arange(256))
    # Count all edits as initial suffix slots even if they will later
    # be redirected to free cells. Application is after proof of success.
    sealed=bound+(~chosen[:orig]).sum()
    peak=sealed+len(widths)-orig
    fits=peak<=stop
    extras=(widths<=16)&~chosen
    ok=bool(fits and not extras.any())
    admitted=hz[chosen].sum()
    x=t.row["program_bytes"]
    q.update(blocks=1,prefix=bound,raw_fits=int(sealed<=stop),fit=int(fits),
             strict=int(ok),fit_bytes=int(fits)*x,strict_bytes=int(ok)*x,
             strict_visits=int(ok)*len(t.codes),strict_long=int(ok)*t.row["long"],
             lane_conflict=int(fits and sealed>1<<(31-t.row["bits"])),
             short_visit=hz[widths<=16].sum(),hot=admitted,
             chosen=int(chosen.sum()),suffix_ids=int((~chosen).sum()),
             short_escapes=hz[extras].sum(),short_escape_ids=extras.sum(),
             late_returns=hz[orig:][chosen[orig:]].sum(),
             payload=widths[chosen].sum(),slots=units[chosen].sum()*scale,
             width_holes=bound*scale-widths[chosen].sum(),
             short_escape_bytes=hz[extras]@widths[extras])
    q["peak"]=max(int(peak),q["peak"])
    q["headroom"]=min(q.get("headroom",65535),int(stop-peak))
    # Live lines at one nominal alignment. Count exposure only, not misses.
    b=indices*scale
    livehz=hz[chosen]
    loc=b[livehz>0]
    lines,rev=np.unique(loc//64,return_inverse=True)
    index=np.bincount(lines%64,minlength=64)
    q["lines"]+=len(lines)
    q["at_ninth"]+=livehz[livehz>0][index[(lines%64)[rev]]>8].sum()
    q["over_line"]+=livehz[b%64>48].sum()
    q["over_page"]+=livehz[b%4096>4080].sum()
    assert admitted+hz[extras].sum()==hz[widths<=16].sum()


def windows(t,c):
    width=t.lengths
    hits=width>16
    starts,stops,short,ex=split_runs(t,hits)
    ended=np.r_[0,t.ends]
    remaining=ended[-1]-ended[starts]
    c.update(short=short.sum(),pages=len(t.sizes),runs=len(starts),long=hits.sum())
    for head in HEADS:
        # Extend a 16-bit view by head bytes. Bound still accounts for 256
        # preceding 16-byte short stores and one first LONG head.
        win=65536+head
        ok=(remaining>=4096+head)&(ended[-1]>=win)
        base=np.minimum(ended[starts],max(0,ended[-1]-win))
        pos=ended[starts]-base
        before=ended[stops-ex.astype(np.int64)]-ended[starts]
        assert np.all(pos[ok]+before[ok]<=65536)
        if np.any(ok&ex):
            assert np.all(pos[ok&ex]+before[ok&ex]<=65535)
        c[f"s{head}"]+=short[ok].sum()
        c[f"l{head}"]+=ex[ok].sum()
        c[f"clamp{head}"]+=np.sum(ok&(pos>0))
        c[f"late{head}"]+=np.sum(~ok)


def measure(t,c,classes):
    v=t.lengths
    fr=t.row
    tape=fr["seal_long_bytes"]+fr["edit_tape_bytes"]
    long=t.widths[t.widths>16]
    assert tape==long.sum()
    prefix=(long.cumsum()-long)
    assert long.size>0
    x=fr["program_bytes"]
    y=v[v>16]
    c.update(blocks=1,output=x,tape=tape,long=y.size,long_bytes=y.sum(),
             short=(v<=16).sum(),dict_long=len(long),
             fits16=int(tape<=65536),fit_bytes=int(tape<=65536)*x,
             starts16=int(prefix[-1]<=65535),zero_to_64k=max(0,65536-tape),
             at_32k=int(tape<=32768),at_48k=int(tape<=49152),at_128k=int(tape<=131072))
    c["peak_tape"]=max(c["peak_tape"],tape)
    c["max_word"]=max(c["max_word"],int(y.max()))
    c["max_entry"]=max(c["max_entry"],int(long.max()))
    c["literal"]+=np.sum(t.codes<256)
    tile=np.array(list(t.tiles()),dtype=np.int64)
    ends=t.ends
    pos=ends-v
    for h in HEADS:
        w=classes[str(h)]
        marks=np.flatnonzero(v>h)
        following=np.r_[pos[marks[1:]],x] if marks.size else np.array([],dtype='i8')
        limit=ends[tile[np.searchsorted(tile,marks,side="right")]-1]
        gaps=np.minimum(following,limit)-ends[marks]
        assert (gaps>=0).all()
        # Round the continuation relative to h, including choices not
        # aligned to 64. Distinguish the original final overcopy.
        k=(np.maximum(0,y-h)+63)//64
        bytes_out=k*64+h
        assert np.all(bytes_out>=y) and marks.size==(k>0).sum()
        group=(gaps//64)
        w.update(hits=marks.size,bytes=v[marks].sum(),first_only=(k==0).sum(),
                 one=(k==1).sum(),two=(k==2).sum(),more=(k>=3).sum(),
                 extra=k.sum(),stores=bytes_out.sum(),seams=gaps.size,
                 empty=(gaps==0).sum(),lt16=(gaps<16).sum(),lt64=(gaps<64).sum(),
                 gap64=group.sum(),partial=(gaps%64!=0).sum(),
                 full_gap=(gaps%64==0).sum(),gap_bytes=gaps.sum(),
                 ge4=(group>=4).sum(),first_group=marks.size-np.sum(group==0),
                 pos16=np.sum(pos[marks]%16==0),pos64=np.sum(pos[marks]%64==0))
        for j in range(1,9):
            w[f"q{j}"]+=(k==j).sum()


def collect(split,layout):
    raw=HOME/((split if split.startswith("c0") else "wikidata")+".raw")
    if split in ("train","held"):
        assert digest(raw)==RAW
    reference=np.memmap(raw,dtype=np.uint8,mode="r")
    allwords,aliases,views=Counter(),Counter(),Counter()
    classes,forms=defaultdict(Counter),defaultdict(Counter)
    for t in traces(split,layout):
        hz=np.bincount(t.codes,minlength=len(t.widths))
        recover(t,reference,hz,aliases)
        windows(t,views)
        measure(t,allwords,classes)
        for b in (9,10):
            for cut in range(12,17):
                for scale in (4,8):
                    tag=f"w{cut}-b{b}-s{scale}"
                    allocate(t,hz,1<<b,cut,scale,False,forms[tag],True)
        for count in STRIDES:
            allocate(t,hz,count,15,8,True,forms[f"low-{count}"],True)
        allocate(t,hz,512,16,8,False,forms["w16-before-edits"],False)
    assert aliases["matches"]==allwords["short"]==views["short"]
    assert aliases["bytes"]+allwords["long_bytes"]==allwords["output"]
    return dict(split=split,all=allwords,aliases=aliases,windows=views,quanta=classes,forms=forms)


if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--split",default="train",choices=["train","held",*(f"c{i:02}" for i in range(8))])
    args=p.parse_args()
    d,j=[collect(args.split,layout) for layout in FLAGS]
    assert d==j
    print(json.dumps(d,indent=2,sort_keys=True,default=int))
