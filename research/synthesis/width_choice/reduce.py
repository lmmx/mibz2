import csv,sys
with open(sys.argv[1]) as f:g=[{k:int(v) for k,v in x.items()} for x in csv.DictReader(f)]
assert len(g)==431*6
for b in (8,16):
    for j in range(3):
        z=[x for x in g if x['mode']==j and x['B']==b]
        assert len(z)==431 and len(set(x['i'] for x in z))==431
        def total(k):return sum(x[k] for x in z)
        def peak(k):return max(x[k] for x in z)
        freq=[total(f'use{i}') for i in range(18)]
        dist=[total(f'def{i}') for i in range(18)]
        assert sum(freq)==total('cloned') and sum(dist)==total('frames')
        assert sum(freq[b+1:])==total('refs')
        assert all(x['state']==4+16*x['depth']+4*(193 if j and x['state']>=776 else 1) for x in z)
        print(f'limit {b} mode {j} max logical verification storage {peak("state")} vs {peak("was")} B')
        print('frames',total('frames'),'copies',total('cloned'),'depth',peak('depth'),'former flag patterns',total('collision'))
        print('0..4,5..8,9..16,rest frames',sum(dist[:5]),sum(dist[5:9]),sum(dist[9:17]),dist[-1])
        print('0..4,5..8,9..16,rest copies',sum(freq[:5]),sum(freq[5:9]),sum(freq[9:17]),freq[-1])
        print('fresh,refs,marks,packed u32s',*[total(x) for x in ['fresh','refs','marks','small']])
