from collections import Counter
from tolls import read
from densecut import rows
a=read('corridor')
assert len(a)==1724
ref={(x['i'],x['lambda']):x for x in read('together')}
s=Counter()
for k,r in enumerate(a):
    i,q=divmod(k,4);assert i==r['i'] and q==r['q']
    assert ref[i,16]['dual']==r['dual']
    if r['lambda']:
        p=ref[i,r['lambda']]
        assert all(p[h]==r[h] for h in ('n','m1','m2','kept_hash','cut','work'))
    else:
        b=rows[3*i]
        assert not r['cut'] and r['n']==b['n'] and r['m1']==b['a'] and r['m2']==b['b']
    assert r['work']==4*(r['n']-r['cut'])+8*r['m1']+24*r['m2']
    assert r['pieces']==sum(r['b'+str(i)] for i in range(9))
    assert r['pieces']+r['edge']==r['cut']
    r['at_start']=int(bool(r['front']))
    r['at_end']=int(bool(r['back']))
    s.update(r)
for k in ('n','m1','m2','work','dual','cut','pieces','at_start','at_end'):print(k,s[k])
print('mean cut run',s['cut']/s['pieces'],'peak',max(r['peak'] for r in a))
print('counts in [2^j,2^(j+1)), j=0..7,8+',*(s['b'+str(i)] for i in range(9)))
z=next(z for z in read('together_limits') if z['k']==10 and z['us10']==838800)
assert s['work']==z['work'] and s['cut']==z['new_hi'] and s['dual']==z['dual']
assert -((z['room']*1024-z['dual'])//(16*1024))==z['new_lo']
