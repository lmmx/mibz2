#!/usr/bin/env python3
"""Merge the climb instances' results into one round manifest (synth/MANIFEST.md).

Usage: manifest.py OUT.md TAG=JOURNAL [TAG=JOURNAL ...]
A journal is a workflow run's journal.jsonl (one JSON object a line; 'started' rows carry the agent label,
'result' rows its return value). Inventor labels are 'inv:<task>', checker labels 'chk:<task>:<k>' with the
task id cut to 48 and 40 characters. The status rules are the climb's merge rules (synth/workflow/pic-climb.js):
pruned when the inventor or checker stops it, the checker refutes it or marks a duplicate; sub-bar when the
smaller ceiling is under the bar; shortlist when the smaller realistic saving clears the bar, the checker
reproduced the numbers and the semantics are checked or proved; survivor otherwise; checking while no check has
returned. Without a journal (another session), rebuild from synth/pool*.jsonl instead.
"""
import json
import sys

BAR = 10.58
LATE = {}  # candidate key -> check result from a separate check run (labels 'chk:<key>')


def num(x):
    return x if isinstance(x, (int, float)) else None


def stem(label, prefix):
    s = label[len(prefix):]
    if prefix == 'chk:':
        h, _, k = s.rpartition(':')
        if not k.isdigit():
            return s, None  # a late check addressed by candidate key (chk:<key>), applied in main()
        return h.rstrip('.'), int(k)
    return s.rstrip('.'), None


def load(tag, path):
    started, results = {}, {}
    for line in open(path):
        d = json.loads(line)
        if d.get('type') == 'started':
            started[d['agentId']] = d.get('label') or ''
        elif d.get('type') == 'result':
            results[d['agentId']] = d.get('result')
    invs, chks, running = {}, {}, []
    for a, lab in started.items():
        if a not in results:
            running.append(lab)
            continue
        r = results[a]
        if not isinstance(r, dict):
            continue
        if lab.startswith('inv:'):
            invs[stem(lab, 'inv:')[0]] = r
        elif lab.startswith('chk:'):
            s, k = stem(lab, 'chk:')
            if k is None:
                LATE[s] = r
            else:
                chks[(s, k)] = r
    rows = []
    for task, inv in invs.items():
        for k, c in enumerate(inv.get('candidates') or [], 1):
            chk = next((v for (s, kk), v in chks.items() if kk == k and task.startswith(s)), None)
            ceil_i, est_i = num(c.get('ceiling_ms_x1')), num(c.get('est_saving_ms_x1'))
            if chk:
                ceil = min(x for x in (ceil_i, num(chk.get('own_ceiling_ms_x1'))) if x is not None) if ceil_i is not None else num(chk.get('own_ceiling_ms_x1'))
                est = min(x for x in (est_i, num(chk.get('own_est_saving_ms_x1'))) if x is not None) if est_i is not None else num(chk.get('own_est_saving_ms_x1'))
            else:
                ceil, est = ceil_i, est_i
            if c.get('verdict') == 'stop':
                status = 'pruned (inventor STOP)'
            elif not chk:
                status = 'checking' if any(l.startswith('chk:') and task.startswith(stem(l, 'chk:')[0]) for l in running) else 'unchecked'
            elif chk.get('refuted') or chk.get('semantics') == 'refuted':
                status = 'pruned (refuted)'
            elif chk.get('verdict') == 'stop':
                status = 'pruned (checker STOP)'
            elif chk.get('duplicate_of'):
                status = 'pruned (duplicate of %s)' % chk.get('duplicate_of')
            elif ceil is not None and ceil < BAR:
                status = 'sub-bar'
            elif est is not None and est >= BAR and chk.get('reproduced') and chk.get('semantics') in ('checked', 'proved'):
                status = 'SHORTLIST'
            else:
                status = 'survivor'
            rows.append({'tag': tag, 'task': task, 'k': k, 'key': c.get('key'), 'title': c.get('title') or '',
                         'sig': c.get('signature') or '', 'ceil': ceil, 'est': est, 'status': status,
                         'novelty': c.get('novelty'), 'file': inv.get('file') or '',
                         'check': (chk or {}).get('reason', '') if chk else ''})
    return rows, running


def fmt(x):
    return '-' if x is None else ('%.2f' % x).rstrip('0').rstrip('.')


def main():
    out = sys.argv[1]
    allrows, runs = [], {}
    for spec in sys.argv[2:]:
        tag, path = spec.split('=', 1)
        rows, running = load(tag, path)
        allrows += rows
        runs[tag] = running
    for r in allrows:  # a late check of a candidate whose own check never returned (its instance was stopped)
        c = LATE.get(r['key'])
        if c and r['status'] in ('checking', 'unchecked'):
            for f, g in (('ceil', 'own_ceiling_ms_x1'), ('est', 'own_est_saving_ms_x1')):
                v = num(c.get(g))
                if v is not None:
                    r[f] = v if r[f] is None else min(r[f], v)
            r['status'] = ('pruned (refuted)' if c.get('refuted') else 'pruned (checker STOP)' if c.get('verdict') == 'stop'
                           else 'sub-bar' if r['ceil'] is not None and r['ceil'] < BAR else 'survivor') + ' [late check]'
    for r in allrows:
        if r['status'] == 'checking':
            r['status'] = 'unchecked'  # its instance was stopped before the check returned
    order = {'SHORTLIST': 0, 'survivor': 1, 'checking': 2, 'unchecked': 3, 'sub-bar': 4}
    allrows.sort(key=lambda r: (order.get(r['status'].split(' ')[0], 5), -(r['est'] if r['est'] is not None else -99)))
    L = ['# Climb round manifest (R01, all instances)', '',
         'Generated by synth/workflow/manifest.py from the workflow journals; x1 CPU ms over the 233 Open blocks,',
         'route 10t_direct, release 0.5.35, pin 10ffe9de12b6; bar %.2f. Ceiling and realistic saving are the smaller of' % BAR,
         'the inventor\'s and the checker\'s. Instances: a = map cells (wf_d53eccb1-306), b = seed mechanisms',
         '(wf_842a9757-ac1), w = whole-call cells (wf_eae303d6-a19), c = late checks by key (wf_13c7ffa0-106). Replay: open the file and its --k--check.md and',
         'rerun the witness commands named there (scripts under synth/C/scripts/).', '',
         '| status | inst | key | mechanism | ceiling | est | novelty | file |', '|---|---|---|---|---|---|---|---|']
    for r in allrows:
        L.append('| %s | %s | %s | %s | %s | %s | %s | %s |' % (r['status'], r['tag'], r['key'], r['title'][:120].replace('|', '/'),
                                                             fmt(r['ceil']), fmt(r['est']), r['novelty'] or '-', r['file'].replace('/home/user/mibz2/', '')))
    L += ['', '## In flight when the run ended (instances a and b were stopped on the owner\'s instruction to conclude; none of these returned)', '']
    for t, rr in runs.items():
        L.append('- %s: %s' % (t, ', '.join(rr) if rr else '(none)'))
    open(out, 'w').write('\n'.join(L) + '\n')
    print(len(allrows), 'candidates;', sum(1 for r in allrows if r['status'] == 'SHORTLIST'), 'shortlisted')


if __name__ == '__main__':
    main()
