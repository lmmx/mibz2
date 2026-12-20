"""Transfer only the training-block constructor price, then apply plan.py."""
import csv
import json
from pathlib import Path
from statistics import median
import sys

sys.dont_write_bytecode = True
from price import ANCHORS, CostPlanner, IdeaSpec, IMPL, MODE, NBYTES, oracle

DATA = Path(__file__).resolve().parent / 'results'


def rows(name):
    with (DATA / name).open() as f:
        return list(csv.DictReader(f, delimiter='\t'))


def predict(build):
    costs = rows('counts.tsv')
    micro = rows(f'micro-{build}.tsv')
    train_strips = sum(int(d['strips']) for d in costs[:117])
    all_strips = sum(int(d['strips']) for d in costs)
    totals = {}
    for name in ('control', 'rank'):
        series = [r for r in micro if r['arm'] == name]
        assert [int(r['round']) for r in series] == list(range(11))
        totals[name] = {
            k: median(int(r[k]) for r in series) / train_strips
            for k in ['finish_ns', 'index_ns', 'build_ns']
        }
    # Each measured price includes fixed per-byte setup at this distribution.
    # Scaling by V6b construction alone is a hypothesis, tested out of sample.
    o = oracle(build)
    scale = o['construct_price_ns'] / totals['control']['build_ns']
    ctrl = sum(totals['control'].values())
    cand = sum(totals['rank'].values())
    delta_ms = (cand - ctrl) * scale * all_strips / 1e6
    planner = CostPlanner(build)
    base, forecast = [planner.predict(IdeaSpec(impls=IMPL, extra_ms_x1=d), MODE)
                      for d in (0., delta_ms)]
    delta_wall = forecast['predicted']['wall_ms'] - base['predicted']['wall_ms']
    ms = o['split_estimate_ms'] + delta_wall
    # decode_owned starts after the two scan stages. Charge other overhead
    # in full to this prediction, including the small fallback share.
    scan_cpu = sum(base['stages'][k]['cand_ms'] for k in ['magic_scan', 'huffman_scan'])
    worker = o['split_estimate_ms'] / base['predicted']['kappa_worker'] - scan_cpu
    return dict(local_train_ns_per_strip=totals, train_strips=train_strips,
                heldout_strips=all_strips - train_strips,
                change_per_strip_local_ns=cand-ctrl, assumed_i9_scale=scale,
                change_per_strip_i9_ns=scale*(cand-ctrl),
                constructor_ratio=cand/ctrl, worker_ratio=1 + 4*delta_ms/worker,
                planner_delta_wall_x4_ms=delta_wall, delta_cpu_x4_ms=4*delta_ms,
                stack_measured_ms=o['stack_measured_ms'], split_conditional_ms=o['split_estimate_ms'],
                conditional_wall_x4_ms=ms, wall_ratio=ms/o['split_estimate_ms'],
                conditional_gb_s=NBYTES*1e-6/ms)


if __name__ == '__main__':
    if len(sys.argv) > 1:
        DATA = Path(sys.argv[1]).resolve()
    print(json.dumps({build: predict(build) for build in ANCHORS}, indent=2))
