"""Compress known raw bytes, place their marked BWT cycle, then run physical RLE1."""
import bz2
from pathlib import Path
from random import Random
import subprocess
import tempfile

from check import place

here=Path(__file__).resolve().parent
repo=here.parents[3]
cases={
    'single-byte': b'Z'*90000,
    'two-byte': b'ab'*45000,
    'banana': b'banana'*15000,
    'count': b'AAAAAAB'*12850,
    'cross-seam': b'AABAAA'*14000,
    'eight-retained-cycles': (b'AAAAAAB'+Random(731).randbytes(8192)+b'C')*8,
    'broken-period': b'banana'*15000+b'!',
}


def decode(encoded):
    output=bytearray();last=-1;streak=0
    for c in encoded:
        if streak==4:
            output.extend([last]*c);last=-1;streak=0
        else:
            output.append(c);streak=streak+1 if c==last else 1;last=c
    assert streak!=4
    return bytes(output)


with tempfile.TemporaryDirectory() as t:
    p=Path(t); exe=p/'columns'
    subprocess.run(['g++','-O2','-std=c++17','-I',repo/'docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar',
                    here/'columns.cpp','-o',exe],check=True)
    files=[]
    for name,raw in cases.items():
        f=p/name; f.write_bytes(bz2.compress(raw)); files.append(f)
    lines=iter(subprocess.check_output([exe,*files],text=True).splitlines())
    print('fixture,encoded_rows,retained,period,excluded_retained,excluded_cycles,decoded')
    for name,raw in cases.items():
        n,q,out,runs=map(int,next(lines).split())
        assert out==len(raw)
        psi=[0]*n; first=bytearray(n); last=bytearray(n);keep=bytearray(n)
        for _ in range(runs):
            src,dst,width,byte=map(int,next(lines).split())
            psi[dst:dst+width]=range(src,src+width)
            first[dst:dst+width]=bytes([byte])*width
            last[src:src+width]=bytes([byte])*width
            if width<=16: keep[src:src+width]=b'\1'*width
        keep[q]=1
        rows=[x for x in range(n) if keep[x]]; index={x:i for i,x in enumerate(rows)}
        words=[]; succ=[]
        for x in rows:
            word=bytearray([first[x]]);y=psi[x]
            while not keep[y]: word.append(first[y]);y=psi[y]
            words.append(word);succ.append(index[y])
        order=sorted(range(len(rows)),key=lambda i:(last[rows[succ[i]]],rows[succ[i]]))
        encoded,period,off,roots=place(succ,words,index[q],order,n)
        assert decode(encoded)==raw==bz2.decompress((p/name).read_bytes())
        print(f'{name},{n},{len(rows)},{period},{off},{roots},{out}')
    assert next(lines,None) is None
