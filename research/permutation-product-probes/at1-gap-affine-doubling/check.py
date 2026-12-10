#!/usr/bin/env python3
"""Run-space gap doubling. All interval endpoints are half-open row ranks."""
import argparse
from bisect import bisect_right
from collections import Counter
from dataclasses import dataclass
import itertools
import json
from pathlib import Path
from gap_reference import paths


@dataclass(frozen=True)
class Piece:
    lo: int
    hi: int
    a: int  # target = a*x+b, a in {0,1}
    b: int
    s: int  # accumulated distance = s*x+t
    t: int
    done: bool

    def value(self, x):
        return self.a*x+self.b, self.s*x+self.t


def merge(left, right, affine):
    if left.hi != right.lo or left.done != right.done:
        return None
    x = left.lo
    f, d = left.value(x)
    if left.hi-left.lo > 1:
        a, s = left.a, left.s
    elif right.hi-right.lo > 1:
        a, s = right.a, right.s
    else:
        f2, d2 = right.value(right.lo)
        a, s = f2-f, d2-d
    if a not in (0, 1) or (not affine and s != 0):
        return None
    b, t = f-a*x, d-s*x
    for p in (left, right):
        for y in (p.lo, p.hi-1):
            if p.value(y) != (a*y+b, s*y+t):
                return None
    return Piece(left.lo, right.hi, a, b, s, t, left.done)


def append(out, p, affine):
    if out:
        combined = merge(out[-1], p, affine)
        if combined is not None:
            out[-1] = combined
            return
    out.append(p)


def contract(initial, n, affine):
    """Compose stopped successors; no row array in the construction."""
    pieces = []
    for p in initial:
        append(pieces, p, affine)
    ledger = {"initial_pieces": len(pieces), "rounds": 0,
              "piece_visits": 0, "destination_lookups": 0,
              "intersections": 0, "peak_pieces": len(pieces),
              "piece_counts": [len(pieces)]}
    while any(not p.done for p in pieces):
        if ledger["rounds"] > n.bit_length():
            raise ValueError("partial gap map contains a cycle")
        starts = [p.lo for p in pieces]
        out = []
        for p in pieces:
            ledger["piece_visits"] += 1
            if p.done:
                append(out, p, affine)
                continue
            x = p.lo
            while x < p.hi:
                y, d = p.value(x)
                ledger["destination_lookups"] += 1
                q = pieces[bisect_right(starts, y)-1]
                end = min(p.hi, q.hi-p.b) if p.a else p.hi
                assert end > x and q.lo <= y < q.hi
                z = Piece(x, end, q.a*p.a, q.a*p.b+q.b,
                          p.s+q.s*p.a, p.t+q.s*p.b+q.t, q.done)
                append(out, z, affine)
                ledger["intersections"] += 1
                x = end
        pieces = out
        ledger["rounds"] += 1
        ledger["piece_counts"].append(len(pieces))
        ledger["peak_pieces"] = max(ledger["peak_pieces"], len(pieces))
    ledger["final_pieces"] = len(pieces)
    return pieces, ledger


def prepare(runs):
    if not runs or any(type(w) is not int or w <= 0 for _, w in runs):
        raise ValueError("nonempty positive integer maximal runs required")
    if any(not isinstance(c, str) or len(c) != 1 or ord(c) >= 256 for c, _ in runs):
        raise ValueError("symbols must be one-byte strings")
    if any(runs[i][0] == runs[i-1][0] for i in range(1, len(runs))):
        raise ValueError("adjacent equal symbols are not maximal runs")
    totals = Counter()
    for c, w in runs:
        totals[c] += w
    cstart, n = {}, 0
    for c in sorted(totals):
        cstart[c] = n
        n += totals[c]
    seen, x, records = Counter(), 0, []
    for c, w in runs:
        f = cstart[c]+seen[c]
        records.append((x, w, f, c))
        seen[c] += w
        x += w
    buckets = {c: [] for c in cstart}
    for record in records:
        buckets[record[3]].append(record)
    by_f = [record for c in cstart for record in buckets[c]]
    forward, reverse = [], []
    for x, w, f, _ in by_f:
        forward.append(Piece(f, f+1, 0, f, 0, 0, True))
        if w > 1:
            forward.append(Piece(f+1, f+w, 1, x-f, 0, 1, False))
    for x, w, f, _ in records:
        reverse.append(Piece(x, x+1, 0, x, 0, 0, True))
        if w > 1:
            reverse.append(Piece(x+1, x+w, 1, f-x, 0, 1, False))
    return n, records, by_f, forward, reverse


def query(pieces, starts, x):
    p = pieces[bisect_right(starts, x)-1]
    assert p.lo <= x < p.hi and p.done
    return p.value(x)


def solve(runs, primary, selected=None, affine=True):
    n, records, by_f, fwd, rev = prepare(runs)
    if type(primary) is not int or not 0 <= primary < n:
        raise ValueError("primary out of bounds")
    heads = [x for x, _, _, _ in records]
    selected = heads if selected is None else selected
    headset = set(heads)
    if any(type(b) is not int or b not in headset for b in selected):
        raise ValueError("selected row is not a run head")
    fwd, fc = contract(fwd, n, affine)
    rev, rc = contract(rev, n, affine)
    fs, rs = [p.lo for p in fwd], [p.lo for p in rev]
    fstarts = [f for _, _, f, _ in by_f]

    def psi(x):
        start, width, f, _ = by_f[bisect_right(fstarts, x)-1]
        assert f <= x < f+width
        return start+x-f

    ends = {}
    for b in heads:
        terminal, distance = query(fwd, fs, b)
        ends[b] = (distance+1, psi(terminal))
    h0, j0 = query(rev, rs, primary)
    absolute, h, q = {}, h0, -j0 % n
    for _ in heads:
        if h in absolute:
            raise ValueError("head successor map is not one cycle")
        absolute[h] = q
        length, h = ends[h]
        q = (q+length) % n
    if h != h0 or q != -j0 % n:
        raise ValueError("invalid weighted head cycle")
    output = []
    for b in selected:
        length, nxt = ends[b]
        source = None if b == 0 else query(rev, rs, b-1)
        output.append({"head": b, "span": length, "next_head": nxt,
                       "source_head": None if source is None else source[0],
                       "source_offset": None if source is None else source[1],
                       "sa": absolute[b]})
    ledger = {"n": n, "r": len(heads), "run_input_records_read": 2*len(records),
              "alphabet_sort_items": len(set(c for c, _ in runs)),
              "run_bucket_writes": len(records), "gap_map_record_visits": 2*len(records),
              "forward": fc, "reverse": rc,
              "all_head_endpoint_queries": len(heads),
              "terminal_psi_queries": len(heads), "primary_membership_queries": 1,
              "selected_source_membership_queries": sum(b != 0 for b in selected),
              "weighted_head_hops": len(heads), "selected_outputs": len(selected),
              "unselected_head_endpoint_queries": len(headset-set(selected)),
              "unselected_head_rank_hops": len(headset-set(selected)),
              "unselected_spans_sum": sum(ends[b][0] for b in headset-set(selected)),
              "all_spans_sum": sum(length for length, _ in ends.values()),
              "selected_spans_sum": sum(ends[b][0] for b in selected),
              "short_threshold": 8,
              "short_chain_endpoint_queries": sum(ends[b][0] < 8 for b in heads),
              "short_chain_rank_hops": sum(ends[b][0] < 8 for b in heads),
              "short_chain_rows_represented": sum(length for length, _ in ends.values() if length < 8),
              "selected_source_queries_into_short_chains": sum(
                  row["source_head"] is not None and ends[row["source_head"]][0] < 8
                  for row in output)}
    return output, ledger


def bwt(word):
    n = len(word)
    sa = sorted(range(n), key=lambda p: word[p:]+word[:p])
    last = [word[(p-1) % n] for p in sa]
    runs = []
    for c in last:
        if runs and runs[-1][0] == c:
            runs[-1][1] += 1
        else:
            runs.append([c, 1])
    return runs, sa.index(0), sa


def primitive(word):
    return all(word != word[k:]+word[:k]
               for k in range(1, len(word)) if len(word) % k == 0)


def scalar(runs, primary):
    n, records, by_f, _, _ = prepare(runs)
    psi, first = [0]*n, [None]*n
    for x, w, f, c in records:
        for j in range(w):
            psi[f+j] = x+j
            first[f+j] = c
    sa, row = [-1]*n, primary
    for pos in range(n):
        if sa[row] != -1:
            raise ValueError("ψ is not one cycle")
        sa[row] = pos
        row = psi[row]
    assert row == primary
    heads = {x for x, _, _, _ in records}
    membership, ends, chains = {}, {}, {}
    for b in heads:
        row, offset, chain = b, 0, []
        while True:
            membership[row] = (b, offset)
            chain.append(row)
            row, offset = psi[row], offset+1
            if row in heads:
                break
        ends[b], chains[b] = (offset, row), chain
    answer = []
    for b in sorted(heads):
        src = (None, None) if b == 0 else membership[b-1]
        length, nxt = ends[b]
        match = None
        if b:
            x, y, match = b-1, b, 0
            while match < length and first[x] == first[y]:
                match += 1
                x, y = psi[x], psi[y]
        assert match is None or match >= length-1
        answer.append({"head": b, "span": length, "next_head": nxt,
                       "source_head": src[0], "source_offset": src[1],
                       "sa": sa[b], "true_copy_prefix": match})
    return answer, {"psi_materialized_rows": n, "position_walk_steps": n,
                    "chain_walk_steps": n, "chains": chains}, sa


def check_word(word):
    runs, primary, sa = bwt(word)
    ref, refcost, actual_sa = scalar(runs, primary)
    assert sa == actual_sa
    want = [{k: v for k, v in row.items() if k != "true_copy_prefix"} for row in ref]
    ledgers = {}
    for affine in (False, True):
        got, cost = solve(runs, primary, affine=affine)
        assert got == want, (word, affine, got, want)
        ledgers["affine" if affine else "constant"] = cost
    direct, owner, direct_cost = paths(runs, primary, [row['head'] for row in ref if row['head']])
    for row in ref:
        b = row['head']
        assert (direct[b][0], direct[b][2]) == (row['span'], row['next_head'])
        if b:
            assert owner[b-1] == (row['source_head'], row['source_offset'])
    direct_cost['contractions'] = direct_cost['ties']+direct_cost['strict']
    direct_cost['unit_paths_settled_without_navigation'] = len(runs)-direct_cost['s']
    direct_cost['requested_marks'] = len(owner)
    ledgers['direct_gap_reference'] = direct_cost
    return {"word": word, "runs": runs, "primary": primary, "outputs": ref,
            "costs": ledgers, "scalar": refcost}


def de_bruijn(order):
    a, sequence = [0]*(2*order), []
    def db(t, p):
        if t > order:
            if order % p == 0:
                sequence.extend(a[1:p+1])
        else:
            a[t] = a[t-p]
            db(t+1, p)
            for j in range(a[t-p]+1, 2):
                a[t] = j
                db(t+1, t)
    db(1, 1)
    return ''.join('ab'[x] for x in sequence)


def census(binary=14, ternary=9, rows_output=None):
    groups = []
    raw = ["alphabet\tword\tn\tr\tdirect_gap_contractions\tconstant_intersections\taffine_intersections\tconstant_final_pieces\taffine_final_pieces\tweighted_head_hops\tscalar_psi_walk_steps"]
    for alphabet, limit in (("ab", binary), ("abc", ternary)):
        for n in range(1, limit+1):
            total = Counter()
            maxima = {"constant": (0, ''), "affine": (0, '')}
            for letters in itertools.product(alphabet, repeat=n):
                word = ''.join(letters)
                if not primitive(word):
                    continue
                item = check_word(word)
                if rows_output:
                    metrics = []
                    for metric in ('intersections', 'final_pieces'):
                        for arm in ('constant', 'affine'):
                            metrics.append(sum(item['costs'][arm][d][metric] for d in ('forward', 'reverse')))
                    fields = [alphabet, word, n, len(item['runs']),
                              item['costs']['direct_gap_reference']['contractions'],
                              *metrics, len(item['runs']), n]
                    raw.append('\t'.join(map(str, fields)))
                total["words"] += 1
                total["n"] += n
                total["r"] += len(item["runs"])
                total['direct_gap_contractions'] += item['costs']['direct_gap_reference']['contractions']
                total['direct_gap_unit_paths'] += item['costs']['direct_gap_reference']['unit_paths_settled_without_navigation']
                for arm in ('constant', 'affine'):
                    cost = item['costs'][arm]
                    work = 0
                    for direction in ("forward", "reverse"):
                        for metric in ("piece_visits", "destination_lookups", "intersections", "final_pieces"):
                            total[arm+'_'+direction+'_'+metric] += cost[direction][metric]
                        work += cost[direction]["intersections"]
                    ratio = work/len(item["runs"])
                    if ratio > maxima[arm][0]:
                        maxima[arm] = (ratio, word)
            groups.append({"alphabet": alphabet, "length": n,
                           "totals": dict(total), "max_intersections_per_r": maxima})
    families = []
    a, b = 'b', 'a'
    for order in range(2, 17):
        a, b = b, b+a
        families.append({"family": "fibonacci", "order": order, **check_word(b)})
    for order in range(1, 10):
        families.append({"family": "de_bruijn", "order": order, **check_word(de_bruijn(order))})
    for n in (4, 8, 16, 32, 64, 128, 256, 512, 1024, 2048):
        families.append({"family": "unary_tail", "order": n, **check_word('a'*(n-1)+'b')})
    for m in (2, 4, 8, 16, 32, 64, 128, 256, 512, 1024):
        word = 'a'*m+'b'+'a'*(m-1)+'b'
        item = check_word(word)
        assert item['runs'] == [['b', 2], ['a', 2*m-1]]
        families.append({"family": "two_run_modular", "order": m, **item})
    for item in families:
        item.pop("word")
        item.pop("outputs")
        item["scalar"].pop("chains")
    if rows_output:
        Path(rows_output).write_text('\n'.join(raw)+'\n')
    return {"reference_pin": "026d55c0783345c6e8e6f6df48f21b50cfdf0a8a",
            "exhaustive": groups, "families": families,
            "trace": check_word('abcabcxabcabcy')}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--runs', help='JSON run pairs; requires --primary')
    parser.add_argument('--primary', type=int)
    parser.add_argument('--selected', help='JSON selected head rows; default all')
    parser.add_argument('--word', default='abcabcxabcabcy')
    parser.add_argument('--constant', action='store_true')
    parser.add_argument('--census', action='store_true')
    parser.add_argument('--binary', type=int, default=14)
    parser.add_argument('--ternary', type=int, default=9)
    parser.add_argument('--output')
    parser.add_argument('--rows-output', help='per-word TSV for --census')
    args = parser.parse_args()
    if args.census:
        result = census(args.binary, args.ternary, args.rows_output)
    elif args.runs:
        runs = json.loads(args.runs)
        selected = None if args.selected is None else json.loads(args.selected)
        output, costs = solve(runs, args.primary, selected, not args.constant)
        reference, scalar_cost, _ = scalar(runs, args.primary)
        index = {row['head']: row for row in reference}
        for row in output:
            assert all(index[row['head']][key] == value for key, value in row.items())
            row['true_copy_prefix'] = index[row['head']]['true_copy_prefix']
        result = {'outputs': output, 'costs': costs, 'scalar_verification': scalar_cost}
    else:
        if not primitive(args.word):
            raise ValueError('word must be primitive')
        result = check_word(args.word)
    text = json.dumps(result, indent=2, sort_keys=True)+'\n'
    if args.output:
        Path(args.output).write_text(text)
    else:
        print(text, end='')


if __name__ == '__main__':
    main()
