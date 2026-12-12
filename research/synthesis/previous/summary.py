import csv,sys
r=[{k:v if k=='k'else int(v)for k,v in a.items()}for a in csv.DictReader(open(sys.argv[1]))]
print('order lazy calls fresh copy bytes stored single fill over max_depth long long_bytes max_word')
for key in "WHULRDB":
 for policy in (0,1):
    rows=[x for x in r if x['k']==key and x['lazy']==policy]
    assert [x['i']for x in rows]==list(range(431))
    for x in rows:
        assert x['calls']==x['fresh']+x['copy'] and x['n']==x['fresh']+x['bytes']
    print(key,policy,*[sum(x[j]for x in rows)for j in 'calls fresh copy bytes stored single fill over'.split()],max(x['peak']for x in rows),*(sum(x[j]for x in rows)for j in ('long','coverage')),max(x['longest']for x in rows))
if len(sys.argv)>2:
 a=[{k:v if k=='k'else int(v) for k,v in b.items()} for b in csv.DictReader(open(sys.argv[2]))]
 print('order strips chains one fresh record parent calls max floor')
 for key in "WHULRDB":
    x=[y for y in a if y['k']==key]
    assert [y['i']for y in x]==list(range(431))
    for y,z in zip(x,[w for w in r if w['k']==key and not w['lazy']]):
        assert y['calls']==z['calls']==y['r']+y['record']+y['parent']
        assert y['fresh']==z['fresh']>=y['r']+y['chains']
        assert y['calls']>=y['r']+2*y['chains']-y['one']
    print(key,*[sum(y[j]for y in x)for j in 'r chains one fresh record parent calls'.split()],max(y['max']for y in x),sum(y['r']+2*y['chains']-y['one']for y in x))
