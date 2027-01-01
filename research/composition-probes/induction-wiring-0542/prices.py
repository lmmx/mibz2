"""Reprice measured changes in the two stages from the frozen instruction accounting."""
from pathlib import Path
import csv

def get(name):
    rows = csv.reader(Path(name+'.tsv').read_text().splitlines(),delimiter='\t')
    next(rows)
    by_fn={}
    for row in rows:
        if row[0]=='address':
            break
        by_fn[row[0]]=tuple(map(int,row[1:4]))
    sites = list(rows)
    # Count dynamic stack operands in the BM8 address range including inlined helpers.
    # The TSV's 10k site threshold means estimates only for rare branches.
    pages=[int(row[0],16) for row in sites if row[2]=='eliminate_narrow_bm8_avx2']
    stack = sum(int(row[4]) for row in sites
                if min(pages)<=int(row[0],16)<=max(pages) and '[rsp' in row[3])
    return by_fn,stack

print('input layout stage base_Ir IW_Ir base_Bc IW_Bc base_Bcm IW_Bcm lower_Ir_pct lower_Bcm_pct priced_Mcycles'.replace(' ','\t'))
for f in ['wiki','h06']:
    for l in ['D','J']:
        (a,s),(b,t)=[get(f'{x}-{l}-{f}') for x in ['base','IW']]
        for name in ('induction','wiring','both'):
            def v(d):
                if name=='both':
                    return tuple(x+y for x,y in zip(d['induction'],d['wiring']))
                return d[name]
            i,c,m=v(a)
            j,d,n=v(b)
            print(f,l,name,i,j,c,d,m,n,round(100*(1-j/i),3),round(100*(1-n/m),3),
                  round(((i-j)/4+(m-n)*14)/1e6,4),sep='\t')
        import sys
        print(f,l,'BM8 rsp refs incl helpers',s,t,file=sys.stderr)
