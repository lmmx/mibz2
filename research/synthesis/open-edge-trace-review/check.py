#!/usr/bin/env python3
"""Source-level demand trace audit; instrumentation is never a timing probe."""
import collections
import hashlib
import json
import os
from pathlib import Path
import random
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).resolve().parent


def source_instrument(source):
    replacements = {
        'self.edges[self.anchors[usize::from(lane.seg)] as usize]':
            'crate::read_edge("start", self.edges, self.anchors[usize::from(lane.seg)] as usize)',
        'self.edges[lane.j as usize]':
            'crate::read_edge("hit", self.edges, lane.j as usize)',
        'edges[j[i] as usize]':
            'crate::read_edge("batch", edges, j[i] as usize)',
    }
    # Two identical expression sites have different roles; replace separately.
    assert source.count('edges[j[i] as usize]') == 2
    source = source.replace(
        '(0..K).any(|i| edges[j[i] as usize] & TAG != 0)',
        '(0..K).any(|i| crate::read_edge("budget", edges, j[i] as usize) & TAG != 0)',
    )
    for old, new in replacements.items():
        assert source.count(old) == 1, old
        source = source.replace(old, new)
    old = '            self.word(lane, edge);'
    assert source.count(old) == 1
    source = source.replace(old, '            crate::emitted(self.anchors[usize::from(lane.seg)], lane.seg);\n' + old)
    old = '                let code = (e[i] >> bits) as usize;'
    assert source.count(old) == 1
    source = source.replace(old, '                crate::emitted(j[i], lanes[i].seg);\n' + old)
    for operator, kind in [('|= TAG', 'tag-set'), ('&= !TAG', 'tag-clear')]:
        old = f'        edges[a as usize] {operator};'
        assert source.count(old) == 1
        source = source.replace(old, f'        crate::tag_event("{kind}", a);\n' + old)
    return source


WRAPPER = r'''
use std::cell::RefCell;
thread_local! { static EVENTS: RefCell<Vec<(String,usize,usize)>> = const { RefCell::new(Vec::new()) }; }
fn read_edge(kind: &str, edges: &[u32], row: usize) -> u32 {
    EVENTS.with(|v| v.borrow_mut().push((kind.into(),row,0))); edges[row]
}
fn tag_event(kind:&str, row:u32) { EVENTS.with(|v| v.borrow_mut().push((kind.into(),row as usize,0))); }
fn emitted(row:u32, seg:u8) { EVENTS.with(|v| v.borrow_mut().push(("emit".into(),row as usize,seg as usize))); }
const INLINE:usize=16;
const LONG:u8=255;
fn long_word<'a>(slot:&[u8;INLINE], spelling:&'a [u8])-> &'a [u8] {
    let a=u32::from_ne_bytes(slot[0..4].try_into().unwrap()) as usize;
    let n=u32::from_ne_bytes(slot[4..8].try_into().unwrap()) as usize; &spelling[a..a+n]
}
fn repeat(n:usize,out:&mut Vec<u8>) { while out.len()<n { let old=out.clone();out.extend_from_slice(&old[..old.len().min(n-out.len())]); } }
#[allow(clippy::too_many_arguments)]
fn emit(_: &[u32],_: &[u32],_: &[u8],_: &[[u8;INLINE]],_: &[u8],_:usize,_:u32,_:u32,_:&mut Vec<u8>) { panic!("unexpected fallback"); }
mod lanes;
fn main(){
    let args:Vec<String>=std::env::args().collect();
    let mut edges:Vec<u32>=std::fs::read_to_string(&args[1]).unwrap().split_whitespace().map(|s| s.parse().unwrap()).collect();
    let original=edges.clone();let n=edges.len();let mark=args[2].parse().unwrap();
    let bits=usize::BITS-(n-1).leading_zeros();
    assert!(lanes::fits(false,1,n as u32,bits));
    let mut arena=lanes::Arena::default();let mut out=Vec::new();
    lanes::walk(&mut edges,&[],&[[b'x';INLINE]],&[1],n,mark,bits,&mut arena,&mut out);
    assert_eq!(out,vec![b'x';n]);assert_eq!(edges,original);
    EVENTS.with(|v| for (k,r,s) in v.borrow().iter(){println!("{k}\t{r}\t{s}");});
}
'''


def control(edges, mark):
    """Independent source-control interpreter (no slab/word implementation)."""
    n = len(edges)
    anchors = [(mark + k * n // 16) % n for k in range(16)]
    tags = set(anchors)
    events = [('tag-set', row, 0) for row in anchors]
    lanes = []
    steps, next_seg = 0, 0

    def read(kind, row):
        events.append((kind, row, 0))
        return edges[row]

    def hit(lane):
        read('hit', lane[0])
        return lane[0] in tags

    def start():
        nonlocal steps, next_seg
        while next_seg < 16 and steps < n:
            seg = next_seg
            next_seg += 1
            row = anchors[seg]
            successor = read('start', row)
            events.append(('emit', row, seg))
            steps += 1
            lane = [successor, seg]
            if not hit(lane):
                return lane
        return None

    for _ in range(4):
        lane = start()
        if lane is not None:
            lanes.append(lane)
    while lanes:
        k = len(lanes)
        budget = (n - steps) // k
        tagged = False
        for _ in range(budget):
            succ = [read('batch', lane[0]) for lane in lanes]
            if any(lane[0] in tags for lane in lanes):
                tagged = True
                break
            for lane, successor in zip(lanes, succ, strict=True):
                events.append(('emit', lane[0], lane[1]))
                lane[0] = successor
            steps += k
        if not tagged:
            for lane in lanes:
                read('budget', lane[0])
                if lane[0] in tags:
                    tagged = True
                    break
        assert tagged
        i = 0
        while i < len(lanes):
            if hit(lanes[i]):
                replacement = start()
                if replacement is None:
                    lanes[i] = lanes[-1]
                    lanes.pop()
                    continue
                lanes[i] = replacement
            i += 1
    events.extend(('tag-clear', row, 0) for row in anchors)
    return events


def uniform(edges, mark):
    """Declared one-dispatch-per-active-lane abstraction, no eager starts."""
    n = len(edges)
    anchors = [(mark + k * n // 16) % n for k in range(16)]
    tags = set(anchors)
    lanes = [[row, seg] for seg, row in enumerate(anchors[:4])]
    next_seg = 4
    result = []
    while lanes:
        finished = []
        for lane in lanes:
            row, seg = lane
            result.append(('emit', row, seg))
            lane[0] = edges[row]
            finished.append(lane[0] in tags)
        i = 0
        while i < len(lanes):
            if finished[i]:
                if next_seg < 16:
                    lanes[i] = [anchors[next_seg], next_seg]
                    next_seg += 1
                    i += 1
                else:
                    lanes[i] = lanes[-1]
                    finished[i] = finished[-1]
                    lanes.pop()
                    finished.pop()
            else:
                i += 1
    return result


def cycle(rows):
    out = [0] * len(rows)
    for row, nxt in zip(rows, rows[1:] + rows[:1], strict=True):
        out[row] = nxt
    return out


def fixtures():
    yield 'ring-256', list(range(256)), 0
    yield 'anchor-chain-256', list(range(0, 256, 16)) + [x for x in range(256) if x % 16], 0
    # Short, unequal, and long segments; deterministic and independent of corpus.
    for seed in range(126):
        n = [256, 257, 512, 1024][seed % 4]
        rows = list(range(n))
        random.Random(seed).shuffle(rows)
        yield f'shuffle-{seed}-{n}', rows, (seed * 37) % n


def main():
    source = (ROOT / 'src/open/lanes.rs').read_text()
    instrumented = source_instrument(source)
    records = []
    with tempfile.TemporaryDirectory(prefix='open-edge-trace-') as tmp:
        tmp = Path(tmp)
        (tmp / 'lanes.rs').write_text(instrumented)
        (tmp / 'main.rs').write_text(WRAPPER)
        rustc = os.environ.get('RUSTC', 'rustc')
        version = subprocess.check_output([rustc, '--version'], text=True).strip()
        subprocess.run([rustc, '--edition=2021', '-Awarnings', '-O', str(tmp / 'main.rs'), '-o', str(tmp / 'walk')], check=True)
        for name, rows, mark in fixtures():
            edges = cycle(rows)
            (tmp / 'edges.txt').write_text(' '.join(map(str, edges)))
            raw = subprocess.check_output([str(tmp / 'walk'), str(tmp / 'edges.txt'), str(mark)], text=True)
            actual = [(a, int(b), int(c)) for a, b, c in (line.split('\t') for line in raw.splitlines())]
            expected = control(edges, mark)
            assert actual == expected, name
            emitted = [e for e in actual if e[0] == 'emit']
            assert len(emitted) == len(edges)
            assert len({r for _, r, _ in emitted}) == len(edges)
            abstract = uniform(edges, mark)
            assert sorted(emitted) == sorted(abstract)
            first = next((i for i, (a, b) in enumerate(zip(emitted, abstract, strict=True)) if a != b), None)
            counts = dict(collections.Counter(e[0] for e in actual))
            reads = sum(v for k, v in counts.items() if k not in ('emit', 'tag-set', 'tag-clear'))
            assert 0 <= reads - len(edges) <= 144
            records.append({'name': name, 'n': len(edges), 'mark': mark, 'events': counts,
                            'abstract_emission_order_differs': emitted != abstract,
                            'first_difference': None if first is None else {'index': first, 'source': emitted[first], 'uniform': abstract[first]},
                            'source_prefix': emitted[:20], 'uniform_prefix': abstract[:20],
                            'trace_sha256': hashlib.sha256(raw.encode()).hexdigest()})
    summary = {'source_sha256': hashlib.sha256(source.encode()).hexdigest(), 'rustc': version,
               'cases': len(records), 'source_interpreter_matches': len(records),
               'different_emission_orders': sum(r['abstract_emission_order_differs'] for r in records),
               'total_emits': sum(r['n'] for r in records),
               'total_source_reads': sum(sum(v for k, v in r['events'].items() if k not in ('emit', 'tag-set', 'tag-clear')) for r in records),
               'total_tag_mutations': sum(r['events']['tag-set'] + r['events']['tag-clear'] for r in records),
               'scope': 'Instrumented source reads, not optimized machine loads or hardware misses.'}
    result = {'summary': summary, 'cases': records}
    (HERE / 'results.json').write_text(
        '{\n\"summary\": ' + json.dumps(result['summary']) + ',\n\"cases\": [\n'
        + ',\n'.join(json.dumps(row) for row in result['cases']) + '\n]}\n'
    )
    print(json.dumps(summary, indent=2))


if __name__ == '__main__':
    main()
