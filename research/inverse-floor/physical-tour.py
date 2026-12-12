"""Offline-only recheck from the evidence branch, including the frozen scorer."""
import hashlib,io,json,pathlib,statistics,subprocess,tarfile,tempfile
pin="6c65738016f404c58a8fcaa6a8a9b575f0e73739"
commit="8ab109583727dc253f5a330f83de224563c32d40"
receipt='receipts/bench-sentinel-tour-paid/20261212T130901Z-6c65738016f4'
sha="dac994881925e1106aa8e0204600f35d8db88766d06fb56ec75b5496e103a50a"
probe='research/composition-probes/sentinel-tour-paid'
def fetch(path,ref=commit):
    return subprocess.check_output(['git','show',ref+':'+path])
end=json.loads(fetch(receipt+'/ended.json'))
e=json.loads(fetch(receipt+'/evidence.json'))
assert end['pin']==pin and end['exit']==0 and end['outcome']=='passed'
archive=fetch(e['bundle'],e['evidence_commit'])
assert len(archive)==e['size'] and hashlib.sha256(archive).hexdigest()==sha==e['sha256']
assert fetch(e['bundle']+'.sha256').decode().split()[0]==sha
print('pin',pin,'bundle',sha)
with tempfile.TemporaryDirectory() as tmp:
    root=pathlib.Path(tmp)/probe
    root.mkdir(parents=True)
    folder=root/pathlib.Path(e['run']).name
    folder.mkdir()
    with tarfile.open(mode='r:gz',fileobj=io.BytesIO(archive)) as tg:
        for entry in tg.getmembers():
            path=pathlib.PurePosixPath(entry.name)
            assert entry.isfile() and len(path.parts)==2 and path.parts[0]==folder.name
            (folder/path.name).write_bytes(tg.extractfile(entry).read())
    assert (folder/'commit.txt').read_text().strip()==pin
    for filename in ("physical.py",):
        (root/filename).write_bytes(fetch(probe+'/'+filename,pin))
    score=subprocess.check_output(['python3','-B',root/'physical.py','score',folder])
    assert score==(folder/'outcome.txt').read_bytes()
    print(score.decode(),end='')
    rows=[json.loads(x) for x in (folder/'measure.jsonl').read_text().splitlines()]
assert len(rows)==108 and all(x['bytes']==838800784 and x['fold']==2207528678264994632 and x['blocks']==1724 for x in rows)
print('round route workers S_ms C_ms T_ms T/S T/C dCPU_C-T dW_C-T dCPU-w*dW')
values={}
for i in range(1,13):
    for route in ['seq','w3','d10']:
        abc={x['mode']:x for x in rows if x['round']==i and x['route']==route}
        s,c,t=map(abc.get,'SCT')
        n=t['workers']
        a,b,d=[x['ms'] for x in (s,c,t)]
        cpu=10*(c['ticks']-t['ticks'])
        res=cpu-n*(b-d)
        print(i,route,n,f'{a:.5f} {b:.5f} {d:.5f} {d/a:.5f} {d/b:.5f} {cpu} {b-d:.5f} {res:.5f}')
        values.setdefault(route,[]).append((cpu,b-d,res,t['hwm']/s['hwm'],t['hwm']/c['hwm']))
for route,vals in values.items():
    print(route,'medians',*[round(statistics.median(col),5) for col in zip(*vals)])
