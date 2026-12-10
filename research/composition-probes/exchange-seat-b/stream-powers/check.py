"""Test fixed-pass LF scatter powers. No successor lookup during construction."""
from collections import Counter
from itertools import product


def power_table(last, p):
    alphabet = sorted(set(last))
    counts = Counter(last)
    start = {}
    at = 0
    for c in alphabet:
        start[c] = at
        at += counts[c]
    records = [(i, '') for i in range(len(last))]
    for _ in range(p):
        next_pos = start.copy()
        out = [None] * len(last)
        for c, (target, w) in zip(last, records):
            out[next_pos[c]] = (target, c + w)
            next_pos[c] += 1
        records = out
    return records


def emit(table, n, primary):
    row = primary
    output = ''
    reads = 0
    while len(output) < n:
        row, word = table[row]
        output += word
        reads += 1
    return output[:n], reads


if __name__ == '__main__':
    necklaces = marks = 0
    for n in range(1, 11):
        for letters in product('abc', repeat=n):
            t = ''.join(letters)
            rotations = sorted(t[i:] + t[:i] for i in range(n))
            if rotations[0] != t or len(set(rotations)) != n:
                continue
            necklaces += 1
            marks += n
            last = ''.join(w[-1] for w in rotations)
            for p in (1, 2, 3, 4, 10):
                table = power_table(last, p)
                for primary, expected in enumerate(rotations):
                    word, reads = emit(table, n, primary)
                    assert word == expected and reads == (n+p-1)//p
    print(f'primitive_necklaces={necklaces} marked_rotations={marks} strides=1,2,3,4,10')
    # A first record need not identify the output. Find a reproducible small
    # collision without giving a minimax solver its answer.
    seen = {}
    for letters in product('ab', repeat=6):
        t = ''.join(letters)
        rotations = sorted(t[i:] + t[:i] for i in range(6))
        if rotations[0] != t or len(set(rotations)) != 6:
            continue
        last = ''.join(w[-1] for w in rotations)
        table = power_table(last, 1)
        for primary, rotation in enumerate(rotations):
            key = (last.count('a'), primary, table[primary])
            if key in seen and seen[key][0] != last:
                print('same first record:', key, seen[key], (last, rotation))
                raise SystemExit
            seen[key] = last, rotation
