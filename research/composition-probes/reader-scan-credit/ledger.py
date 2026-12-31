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


def additive(diffs, cycle, t):
    assert len(diffs) % cycle == 0
    v = [s.mean(diffs[i:i+cycle]) for i in range(0, len(diffs), cycle)]
    mid = s.mean(v)
    half = t * s.stdev(v) / math.sqrt(len(v))
    return [round(x, 4) for x in (mid, mid-half, mid+half)]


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
        if threads == 10:
            def saved(key):
                return [1000*s.mean(d[i,b][key] - d[i,a][key] for a,b in pairs)
                        for i in range(rounds)]
            wall, eof = saved('wall'), saved('last_byte_s')
            post = [w-e for w,e in zip(wall,eof)]
            print(name, 'D+J paired mean savings ms wall, EOF, post',
                  *[additive(values, cycle, t) for values in (wall, eof, post)])
            for arm in ['stock-D','cand-D']:
                v = series(arm)
                print(name,arm,'median CPU/wall',round(s.median(r['cpu']/r['wall'] for r in v),3))


receipts('bench-streaming-8gbs-i9', '20261231T115221Z-7cd5ba61c667', 4, 128, 8, 2.131450)
receipts('bench-streaming-8gbs-v2-i9', '20261231T215404Z-3f8d18710709', 2, 60, 12, 2.776445)
for name in ('run-20261231T130209Z', 'in-memory-20261231T122630Z'):
    with archive('release-scaling/'+name+'.tar.gz') as a:
        groups = c.defaultdict(list)
        widths = c.defaultdict(list)
        for line in a.extractfile(name+'/runs.jsonl').read().splitlines():
            r = json.loads(line)
            if r['arm']=='mibz2' and r['corpus']=='wikidata':
                assert r['termination']=='success' and r['hash']=='a8830caee5c511a6'
                widths[r['threads']].append(r)
            if r['threads']==10 and r['corpus'].startswith('wikidata') and r['arm'].startswith('mibz2') and '@' not in r['arm']:
                groups[r['corpus'], r['arm']].append(r)
        if widths:
            print('File x1 T mask sampled worker counts wall EOF post CPU, median summed runq ms')
            for t,v in sorted(widths.items()):
                assert len(v)==10
                workers = sorted({sum(x.startswith('mibz2-') and x[6:].isdigit()
                                      for x in r['observed_threads'].split()) for r in v})
                print('File',t,v[0]['cpus'],workers,*stats(v)[:4],
                      round(s.median(r['runq_s'] for r in v)*1e3,3))
        for k,v in groups.items():
            print(*k, len(v), v[0]['cpus'], *stats(v))
            main = [dict(z.split('=') for z in x['thread_cpu'].split()).get('main') for x in v]
            print('sampled main seconds', *main, 'max runq ms', round(max(x['runq_s'] for x in v)*1e3,3))
            if k[1] in ('mibz2','mibz2-mem','mibz2-mem-lent'):
                thread = [dict(z.split('=') for z in x['thread_cpu'].split()) for x in v]
                def cpu(names):
                    return [round(1000*sum(float(r.get(n, 0)) for n in names)) for r in thread]
                print('sampled ms scan', cpu(['mibz2-scan']), 'six decode',
                      cpu([f'mibz2-{i}' for i in range(6)]))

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
            assert sum(v['spelling'] > 5 for v in tids.values())==6
            for role,ms in by_role.items():
                times[role].append(ms)
            times['wall'].append(wall)
    print('clock calls', len(times['wall']), {k:round(s.mean(v),4) for k,v in times.items()})
    assert len(times['wall']) == 36
    for k,v in times.items():
        print('6 rounds mean ms',k,additive(v,6,2.570582))
    for k,div in [('scanner',1),('decode',6),('caller',1)]:
        residual = [w-x/div for w,x in zip(times['wall'],times[k])]
        print('wall minus', k, '/', div, 'ms', additive(residual,6,2.570582))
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

with archive('i9-bandwidth-budget/run-20261207T025937Z.tar.gz') as a:
    rates = c.defaultdict(list)
    for line in read(a, 'runs.jsonl').splitlines():
        r = json.loads(line)
        if r['threads'] in (1,6,10):
            rates[r['threads'],r['kernel']].append(r['logical_bytes']/r['seconds']/1e9)
    for (n,kind),v in sorted(rates.items()):
        assert len(v)==7
        gbps = s.median(v)
        print(n,kind,'logical GB/s, GB in x4 @ 8 and 10 GB/s',
              round(gbps,3),*[round(gbps*.838800784/t,3) for t in [8,10]])
