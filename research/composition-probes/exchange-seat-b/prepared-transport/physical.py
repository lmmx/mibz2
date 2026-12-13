"""Apply the prepared directories to literal owner sweeps of the five-permutation family."""

from array import array
from functools import reduce
from operator import xor
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT/'ordinary-crc-rounds'))
from family import dot, mul
from ranks import Directory, Query


class Tapes:
    def __init__(self, family, open_heads):
        self.f = family
        self.open_heads = open_heads
        self.passes = 0

    def pass_heads(self):
        xs,ys = self.open_heads()
        self.passes += 1
        for _ in xs:
            pass
        return ys

    def sweep(self, ys, who, requests, masks=None):
        """One traversal of the specified owner. All other slots are drained."""
        f = self.f
        b = (f.m-1).bit_length()
        levels = {f.steps.index(key): handler for key,handler in requests.items()}
        for h,offset,group,_ in f.groups:
            width = len(group) if who=='A' else sum(value>1 for _,value in group)
            src = group[0][0]
            index_start = len(f.prefix[h])+1
            delta = offset-index_start
            if (f.owner[h]==who and h in levels and src%3==0
                    and 2<=delta<=2*b and delta%2==0):
                r = b-delta//2
                a = (src//3) % (1<<r)
                assert width==f.m>>r
                levels[h].absorb(r,a,(1-next(ys) for _ in range(width)))
            elif (masks is not None and who=='B' and h in (0,f.length+1)
                  and offset==index_start+2*b+4):
                assert width==3*f.m
                bits = array('B',[0])*f.m
                for i in range(f.m):
                    triple = tuple(next(ys) for _ in range(3))
                    assert triple in ((1,0,1), (0,1,1) if h==0 else (1,1,0))
                    bits[i] = triple!=(1,0,1)
                masks['v' if h==0 else 'u'] = bits
            else:
                for _ in range(width):
                    next(ys)

    def finish(self, ys):
        for _ in ys:
            pass

    def mixed(self, factor=1):
        """Three physical passes. Efficient window bound applies to few-run inputs."""
        f = self.f
        assert f.length==5
        left0, right4 = ('b',0), ('f',4)
        left1, right3 = ('b',1), ('f',3)
        centre = ('f',2)
        dirs = {k: Directory(f.m,factor) for k in (left0,right4,left1,right3,centre)}
        masks = {}
        ys = self.pass_heads()
        self.sweep(ys,'A',dirs)
        self.sweep(ys,'B',dirs,masks)
        self.finish(ys)
        left = array('I',(w if bit else 0 for w,bit in zip(f.w,masks['v'])))
        direct_change = mul(f.cv,reduce(xor,left,0))
        right = masks['u']
        peaks = []
        ys = self.pass_heads()
        for who,l,r in (('A',left0,right4),('B',left1,right3)):
            ql,qr = Query(dirs[l],left),Query(dirs[r],right)
            self.sweep(ys,who,{l:ql,r:qr})
            peaks.append(ql.masks.size+qr.masks.size)
            left,right = ql.values(),qr.values()
        self.finish(ys)
        ys = self.pass_heads()
        qc = Query(dirs[centre],right)
        self.sweep(ys,'A',{centre:qc})
        right = qc.values()
        peaks.append(qc.masks.size)
        self.sweep(ys,'B',{})
        self.finish(ys)
        mixed = mul(f.cm,dot(left,right))
        return mixed, mixed ^ direct_change, sum(d.table.size for d in dirs.values()), max(peaks)
