import sys
class BW:
    def __init__(s): s.bits=[]
    def put(s,v,n):
        for i in range(n-1,-1,-1): s.bits.append((v>>i)&1)
    def bytes(s):
        b=s.bits+[0]*((-len(s.bits))%8)
        return bytes(int(''.join(map(str,b[i:i+8])),2) for i in range(0,len(b),8))
RUNA,RUNB,MTF1,EOB=0,1,2,3
def block(w, syms):
    w.put(0x314159265359,48); w.put(0xdeadbeef,32); w.put(0,1); w.put(0,24)
    w.put(0x8000>>6,16)            # range 0x60..0x6f in use ('a'=0x61,'b'=0x62)
    w.put((1<<14)|(1<<13),16)      # bits for 0x61, 0x62 within the range (MSB = 0x60)
    nsel=-(-len(syms)//50)
    w.put(2,3); w.put(nsel,15)            # 2 groups, one selector per 50 symbols
    for _ in range(nsel): w.put(0,1)      # every selector -> group 0
    for g in range(2):
        w.put(2,5)
        for _ in range(4): w.put(0,1)     # all four symbols length 2
    for s in syms: w.put(s,2)             # canonical: RUNA=00 RUNB=01 MTF1=10 EOB=11
def stream(syms):
    w=BW(); w.put(0x425a6831,32); block(w,syms)
    w.put(0x177245385090,48); w.put(0,32); return w.bytes()
cross=[MTF1]*60+[RUNA]*30+[MTF1,EOB]       # run spans bitmap word 0 -> 1 (positions 60..89)
inword=[MTF1]*5+[RUNA]*30+[MTF1,EOB]       # run wholly inside word 0
lead=[RUNA]*30+[MTF1,EOB]                  # run before any literal (lead path)
prefix=([MTF1]+[RUNA]*5)*1000              # first chunk: long runs, so the probe promotes to the direct path
direct70=prefix+[MTF1]+[RUNA]*70+[MTF1,EOB]  # over-long run in a later chunk: always crosses a bitmap word
direct30=prefix+[MTF1]+[RUNA]*30+[MTF1,EOB]
control=[MTF1]*60+[RUNA]*3+[MTF1,EOB]          # well-formed except its CRCs
out=sys.argv[1]
for n,s in [('run30_cross_word',cross),('run30_in_word',inword),('run30_lead',lead),('control_run3_bad_crc',control),('direct_run70',direct70),('direct_run30',direct30)]:
    open(f'{out}/{n}.bz2','wb').write(stream(s))
