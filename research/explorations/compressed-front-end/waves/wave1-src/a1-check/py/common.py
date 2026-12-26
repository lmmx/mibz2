import numpy as np
D='/tmp/cfe/wave1/a1-check/data'
IDX=[l.rstrip('\n').split(' ') for l in open(D+'/index.txt')]
RAW=np.memmap(D+'/syms.bin',dtype=np.uint8,mode='r')
def block(i):
    r=IDX[i]; at,n,p,rows,big=map(int,r[1:6])
    seq=[int(x) for x in r[7].split(',')] if r[7] else []
    return RAW[at:at+n],p,rows,bool(big),seq
