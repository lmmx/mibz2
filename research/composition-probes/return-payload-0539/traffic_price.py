"""LL data *fills* in the specified simulator only. No DRAM or time claim."""
import collections,gzip,re,sys
from pathlib import Path
def cg(p,extra=()):
    s=gzip.open(p,'rt').read()
    ev=re.search(r'^events: (.*)$',s,re.M).group(1).split()
    def get(x):
        c=collections.Counter(dict(zip(ev,map(int,x.split()))))
        c.update(data=c['DLmr']+c['DLmw'],d1=c['D1mr']+c['D1mw'])
        return c
    r={k:get(re.search('^'+k+': (.*)$',s,re.M).group(1)) for k in ('totals','summary')}
    items=['::indexed::meet','::direct_addresses','::construction_through_edit','ranks::front','::construct_ranks','::try_program_ranks','::chase_pages','::emit','::attempt_budget', '::seat_strips', '::induced_out_scratch_flat_with','::wire_fwd_edges','::plan_block','::emit_pages','::attempt_with','::eliminate_narrow_bm8_avx2','::spell_inline_long_avx2','::run_out_u16_const_bits']
    for item in [*items,*extra]:
        c=collections.Counter()
        for num in set(re.findall(r'^[c]?fn=\((\d+)\) [^\n]*'+re.escape(item)+r'(?:::\<.*\>)?$',s,re.M)):
            for n,x in re.findall(r'^cfn=\('+num+r'\)[^\n]*\ncalls=(\d+)[^\n]*\n\S+ ([\d ]+)',s,re.M):
                c.update(get(x))
                c['calls']+=int(n)
        if c:r[item]=c
    return r
if __name__=='__main__':
    ref=None
    keys='calls Ir Dr Dw d1 DLmr DLmw data Bcm'.split()
    print('inclusive where named. D1=d1,LL=data, primary totals, check summary.')
    print(' '.join(keys))
    for p in sys.argv[1:]:
        print(Path(p).name)
        rows=cg(p)
        ref=ref or rows
        for k,c in rows.items():
            print(k,*[c[n] for n in keys],end='')
            if k in ref:
                print(' |',*[f'{n}={c[n]/ref[k][n]:.5f}' for n in ('Ir','data','Bcm') if ref[k][n]])
            else:print()
