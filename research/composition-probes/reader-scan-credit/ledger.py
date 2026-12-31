"""Rebuild the receipt and profile tables from git objects. No workstation access."""
import collections as c
import gzip
import hashlib
import io
import json
import math
from pathlib import Path
import statistics as s
import subprocess
import tarfile

PIN = '9aec343acfc5d98ebc4e1829916fa4d39432d6a5'
ROOT = Path(__file__).resolve().parents[3]


def blob(path):
    return subprocess.check_output(['git', 'show', PIN + ':' + path], cwd=ROOT)


def archive(path):
    data = blob(path)
    digest = hashlib.sha256(data).hexdigest()
    assert digest == blob(path + '.sha256').decode().split()[0]
    print(path, digest)
    return tarfile.open(fileobj=io.BytesIO(data))


def read(t, name):
    paths = [p for p in t.getnames() if p.endswith('/' + name)]
    assert len(paths) == 1
    return t.extractfile(paths[0]).read()


def stats(rows):
    return [round(s.median(v) * 1000, 3) for v in (
        [x['wall'] for x in rows], [x['last_byte_s'] for x in rows],
        [x['wall'] - x['last_byte_s'] for x in rows], [x['cpu'] for x in rows],
        [x.get('read_s', 0) for x in rows],
        [x['last_byte_s'] - x.get('read_s', 0) for x in rows])]


def interval(logs, cycle, t):
    v = [s.mean(logs[i:i+cycle]) for i in range(0, len(logs), cycle)]
    mid = s.mean(v)
    half = t * s.stdev(v) / math.sqrt(len(v))
    return [round(math.exp(x), 5) for x in (mid, mid-half, mid+half)]


def receipts(recipe, run, batches, rounds, cycle, t):
    cells = c.defaultdict(dict)
    for i in range(batches):
        b = f'batch-{i:04d}'
        with archive(f'{recipe}/{run}-{b}.tar.gz') as a:
            for r in json.loads(read(a, b+'.json'))['samples']:
                assert r['termination'] == 'success' and not r['err']
                key = (Path(r['file']).stem, r['threads'])
                k = (r['round'], r['arm'].split('@')[0])
                assert k not in cells[key]
                cells[key][k] = r
    print('file T arm wall EOF post CPU preload(0 if absent) EOF-less-preload ms')
    assert len(cells) == (9 if batches == 4 else 18)
    for (name, threads), d in sorted(cells.items()):
        arms = sorted(set(a for _, a in d))
        assert len({r['hash'] for r in d.values()}) == 1
        assert len(d) == rounds * (4 if batches == 4 else 6)
        def series(arm):
            return [d[i, arm] for i in range(rounds)]
        for arm in arms:
            print(name, threads, arm, *stats(series(arm)))
        def ratio(field, pairs):
            logs = [s.mean(math.log(d[i, a][field]/d[i, b][field]) for a,b in pairs)
                    for i in range(rounds)]
            return interval(logs, cycle, t)
        pairs = [('cand-'+l, 'stock-'+l) for l in 'DJ']
        peak = [max(d[i, pair[j]]['rss_kb'] for i in range(rounds) for pair in pairs)
                for j in (1,0)]
        print(name, threads, 'D+J wall', ratio('wall', pairs), 'EOF', ratio('last_byte_s', pairs),
              'CPU', ratio('cpu',pairs), 'peak KiB', *peak, round(peak[1]/peak[0], 4),
              'delta MiB', round((peak[1]-peak[0])/1024,3))
        if 'cand-lent-D' in arms:
            print('lent/read wall', ratio('wall', [('cand-lent-D', 'cand-D')]))


receipts('bench-streaming-8gbs-i9', '20261231T115221Z-7cd5ba61c667', 4, 128, 8, 2.131450)
receipts('bench-streaming-8gbs-v2-i9', '20261231T215404Z-3f8d18710709', 2, 60, 12, 2.776445)
for name in ('run-20261231T130209Z', 'in-memory-20261231T122630Z'):
    with archive('release-scaling/'+name+'.tar.gz') as a:
        groups = c.defaultdict(list)
        for line in a.extractfile(name+'/runs.jsonl').read().splitlines():
            r = json.loads(line)
            if r['threads']==10 and r['corpus'].startswith('wikidata') and r['arm'].startswith('mibz2') and '@' not in r['arm']:
                groups[r['corpus'], r['arm']].append(r)
        for k,v in groups.items():
            print(*k, len(v), v[0]['cpus'], *stats(v))
            main = [dict(z.split('=') for z in x['thread_cpu'].split()).get('main') for x in v]
            print('sampled main seconds', *main, 'max runq ms', round(max(x['runq_s'] for x in v)*1e3,3))

with archive('recalibrate-model/run-20261231T132505Z.tar.gz') as a:
    m = json.loads(read(a, 'calibration.json'))['modes']['stream']
    print('x4', m['wall_ms'], m['cpu_ms'], m['threads'], m['lost'])
    times = c.defaultdict(list)
    for line in gzip.decompress(read(a, 'samples.jsonl.gz')).splitlines():
        r = json.loads(line)
        if (r['mode'], r['release'], r['pass']) != ('stream','v0.5.42','clock'):
            continue
        for i,wall in enumerate(r['ms']):
            tids = c.defaultdict(c.Counter)
            for _, call, tid, stage, _, period in r['cells']:
                if call == i:
                    tids[tid][stage] += period / 1e6
            by_role = c.Counter()
            for v in tids.values():
                role = ('scanner' if v['huffman_scan'] > 50 else 'caller' if v['driver'] > 5
                        else 'decode' if v['spelling'] > 5 else 'residual')
                by_role[role] += sum(v.values())
            assert len(tids)==9 and len(by_role)==4
            for role,ms in by_role.items():
                times[role].append(ms)
            times['wall'].append(wall)
    print('clock calls', len(times['wall']), {k:round(s.mean(v),4) for k,v in times.items()})
    counts = json.loads((ROOT/'research/cost-map/calibrations/v0.5.42/ledger.json').read_text())['modes']['stream']['stages']
    print('stage x4 cpu_ms, backend-bound %, x1 simulated D1/L2 misses (low/high)')
    for k,v in m['stages'].items():
        print(k,round(v['cpu_ms'],3),round(m['counters'][k]['be_bound_pct'],2),
              counts.get(k, {}).get('l1_misses'), counts.get(k, {}).get('l2_misses'))
    print('stage x1 M instructions, M branch misses, IPC, retiring%, front%, bad speculation%, backend%')
    for k,v in m['counters'].items():
        print(k,round(v['instructions']/4e6,2),round(v['branch_misses']/4e6,3),
              *(round(v[q],2) for q in ['ipc','retiring_pct','fe_bound_pct','bad_spec_pct','be_bound_pct']))
    for key in ['reads','writes','l1_misses','l2_misses']:
        print(key,[sum(v[key][i] for v in counts.values()) for i in [0,1]])
