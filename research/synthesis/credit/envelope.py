"""Tight capacities for preserving an H-slot service discipline."""
from collections import Counter
import csv,itertools
data=[{k:int(v)for k,v in r.items()} for r in csv.DictReader(open('case.csv'))]
def eligible(t):
    return t['selectors']<=20 and 0<t['n'] and t['tight_bound']<=32768
def maxima(a,h):
    ans=[0]*h
    total=0
    for i in range(len(a)):
        v=sorted(a[max(0,i+1-h):i],reverse=True)
        total=max(total,sum(v))
        for j,x in enumerate(v):ans[j]=max(ans[j],x)
    return ans[:-1],total
def test():
    # Check simultaneous matching by exhaustive assignment.
    checks=0
    for h in range(1,5):
        caps=list(itertools.combinations_with_replacement(range(1,4),h))
        for v in itertools.product(range(1,4),repeat=5):
            low,total=maxima(v,h)
            want=[3,*low]
            assert sum(low)>=total
            # At the start of every job allow a maximum request of 3.
            for c in caps:
                ok=True
                for i in range(5):
                    u=(*v[max(0,i+1-h):i],3)
                    ok &= any(all(x<=y for x,y in zip(u,z)) for z in itertools.permutations(c,len(u)))
                assert ok==all(x<=y for x,y in zip(want,reversed(c)))
                checks+=1
    print('brute families, caps',checks)
def profile():
    d=data*4
    bits=[int(not eligible(t)) for t in d]
    print('blocks',len(d),'ordinary',sum(bits),'maximum ordinary streak',max(len(list(g))for k,g in itertools.groupby(bits)if k))
    print('max small tight',max(t['tight_bound']for t in data if eligible(t)),
          'max small symbols',max(t['symbols']for t in data if eligible(t)))
    # Small physical inventory here consists of exactly 2B/symbol and the
    # header bound on eventual decoded storage. Excludes a Symbols header,
    # allocator slack, scratch space, the active loan, and all ordinary jobs.
    charge=[0 if b else 2*t['symbols']+t['tight_bound'] for b,t in zip(bits,d)]
    # Best guarantee using a shared byte reservoir with H admission rosters.
    print('H late-regular early-regular late-side envelope_bytes_Q envelope_bytes_all_small')
    for h in (8,9,12,16,17,24,32,40,48,64):
        reg=1+sum(maxima(bits,h)[0])
        early=max(sum(bits[max(0,i-h+1):i+1])for i in range(len(bits)))
        cap,total=maxima(charge,h)
        # Keep h-reg cheapest small items in side storage in each suffix
        # of h-1 occupants; others may consume ordinary allowances.
        small=h-reg
        best=[0]*small
        bestsum=0
        for i in range(len(bits)):
            suf=charge[max(0,i-h+1):i]
            side=sorted(x for x in suf if x>0)[:max(0,len(suf)-(reg-1))]
            assert len(side)==max(0,len(suf)-(reg-1))
            bestsum=max(bestsum,sum(side))
            for j,x in enumerate(reversed(side)):best[j]=max(best[j],x)
        print(h,reg,early,small,bestsum,total,'side profiles',best,'budget',sum(best))
test();profile()
print('budget fixed-charge eligible h8 h9 h16 h24 h32')
for b in (1024,2048,4096,8192,16384,32768):
    for z in (0,336):
        a=[x['selectors']<=20 and 2*x['symbols']+x['tight_bound']+z<=b for x in data]*4
        profiles=[1+max(sum(not y for y in a[max(0,i-h+1):i]) for i in range(len(a)))for h in (8,9,16,24,32)]
        print(b,z,sum(a),*profiles)
