"""Audit two executed regions in the three pinned lane-width binaries using machine PCs and call arcs."""
from collections import Counter, defaultdict
from dataclasses import dataclass
import gzip
from itertools import pairwise
import json
import re
import subprocess
import sys

PIN = '835e2a1e95ae44bf57f4985b070a4ce179675c51'
RESULTS = 'research/composition-probes/t116-pinned-rust-screen/results'
ROOT = '<mibz2::open::Kernel>::try_run_with::<true, true>'
# (entry, first instruction *after* the region). Pre-repeat stops before repeat's
# length test. The larger region includes that test, ending at the common return.
CUTS = {
    4: {'assembly': (0x1e9b9, 0x1f1c0), 'wire_to_output': (0x1ccab, 0x1cf69)},
    8: {'assembly': (0x1e50d, 0x1f2d0), 'wire_to_output': (0x1cebb, 0x1f15a)},
    16: {'assembly': (0x1ea00, 0x1f7f6), 'wire_to_output': (0x1d2b2, 0x1f67e)},
}


def read(name):
    data = subprocess.check_output(['git', 'show', f'{PIN}:{RESULTS}/{name}'])
    return (gzip.decompress(data) if name.endswith('.gz') else data).decode()


def position(token, old):
    if token == '*':
        return old
    value = int(token, 0)
    return old + value if token[0] in '+-' else value


@dataclass
class Profile:
    own: dict
    child: dict
    calls: dict


def profile(width):
    lines = read(f'k{width}-whole.callgrind.gz').splitlines()
    assert 'positions: instr line' in lines
    assert 'events: Ir Dr Dw I1mr D1mr D1mw ILmr DLmr DLmw' in lines
    names = {}
    for line in lines:
        m = re.fullmatch(r'c?fn=\((\d+)\) (.+)', line)
        if m:
            names[m[1]] = m[2]
    own, child = defaultdict(Counter), defaultdict(Counter)
    calls = defaultdict(Counter)
    pc = 0
    caller = callee = count = None
    for line in lines:
        m = re.match(r'(fn|cfn)=\((\d+)\)', line)
        if m:
            if m[1] == 'fn':
                caller = names[m[2]]
            else:
                callee = names[m[2]]
        elif line.startswith('calls='):
            count = int(line.split()[0][6:])
        elif re.match(r'^[*+0-9-]', line):
            fields = line.split()
            pc = position(fields[0], pc)
            if caller == ROOT:
                values = list(map(int, fields[2:]))
                if count is None:
                    dest = own[pc]
                else:
                    dest = child[pc]
                    calls[pc][callee] += count
                for event, n in enumerate(values):
                    dest[event] += n
            count = None
    expected = json.loads(read('summary.json'))[f'k{width}']['whole']['self_functions'][ROOT]
    assert [sum(c[j] for c in own.values()) for j in range(9)] == expected
    return Profile(own, child, calls)


def graph(assembly, own):
    instructions = {}
    for line in assembly.splitlines():
        match = re.match(r'^\s*([a-f0-9]+):\t[^\t]*\t(.+)$', line)
        if match:
            instructions[int(match[1],16)] = match[2]
    live = {ip for ip, counts in own.items() if counts[0]}
    assert live <= instructions.keys()
    successors = defaultdict(set)
    indirect = []
    for ip, nxt in pairwise(sorted(instructions)):
        if ip not in live:
            continue
        words = instructions[ip].split()
        if words[0].startswith('j'):
            if words[1].startswith('*'):
                assert words[0] in ('jmp', 'jmpq')
                indirect.append(ip)
                continue
            target = int(words[1],16)
            if target in live:
                successors[ip].add(target)
        if words[0] not in ('jmp','jmpq','ret','retq','ud2','hlt') and nxt in live:
            successors[ip].add(nxt)
    if indirect:
        # K8/K16 dispatch the live-lane count with one computed jump. Every
        # executed target below lacks any direct predecessor. Their visit counts
        # exhaust all dispatches, ruling out additional targets on this run.
        assert len(indirect) == 1
        incoming = {target for targets in successors.values() for target in targets}
        targets = live - incoming - {min(live)}
        dispatch, = indirect
        assert sum(own[target][0] for target in targets) == own[dispatch][0]
        successors[dispatch].update(targets)
    return instructions, successors


def single_entry_region(succ, entry, exit_ip):
    # A conditional may contribute both edges. Proving a unique cut on this
    # superset is sufficient, without guessing whether either edge was taken.
    sites = set()
    pending = [entry]
    while pending:
        pc = pending.pop()
        if pc != exit_ip and pc not in sites:
            sites.add(pc)
            assert succ[pc], 'unexpected side exit'
            pending.extend(succ[pc])
    incoming = {target for pc, targets in succ.items() if pc not in sites
                for target in targets if target in sites}
    outgoing = {target for pc in sites for target in succ[pc] if target not in sites}
    assert incoming == {entry} and outgoing == {exit_ip}, (incoming,outgoing)
    return sites


def measure(width):
    p = profile(width)
    # Independent archive: the walk-only capture enables collection at the
    # specialised run roots. All nine totals equal the full file's direct arcs.
    roots = [pc for pc,names in p.calls.items()
             if all(re.fullmatch(r'<mibz2::open::lanes::Walk>::run::<[0-9]+>', n) for n in names)]
    assert len(roots) == width
    line, = [line for line in read(f'k{width}-walk.callgrind.gz').splitlines()
             if line.startswith('summary:')]
    assert [sum(p.child[pc][j] for pc in roots) for j in range(9)] == list(map(int,line[8:].split()))
    asm, succ = graph(read(f'k{width}.asm.gz'), p.own)
    result = {}
    for label, (entry, exit_ip) in CUTS[width].items():
        assert p.own[entry][0] == p.own[exit_ip][0] == 233
        sites = single_entry_region(succ, entry, exit_ip)
        own, child = Counter(), Counter()
        for pc in sites:
            own.update(p.own[pc])
            child.update(p.child[pc])
        result[label] = {
            'entry': hex(entry), 'stop_before': hex(exit_ip), 'visits': 233,
            'executed_static_instructions': len(sites),
            'own_Ir': own[0], 'callee_Ir': child[0], 'inclusive_Ir': own[0]+child[0],
            'inclusive_DLmr': own[7]+child[7], 'inclusive_DLmw': own[8]+child[8],
        }
        if label == 'assembly':
            result[label]['calls'] = [
                {'pc':hex(pc),'instruction':asm[pc],'calls':dict(p.calls[pc]),
                 'inclusive_Ir':p.child[pc][0]}
                for pc in sorted(sites) if p.calls[pc]
            ]
    return result


if __name__ == '__main__':
    print(json.dumps({str(k):measure(k) for k in map(int,sys.argv[1:] or [4])}, indent=2))
