"""Explicit application fixture for the top_3gram_flat_c32_1lane contract.

Discovery, dense fixture conversion and expansion here cost O(n) or more. This
is not the Rust run-based discovery or a replacement online constructor.
"""

from first_return import Domain, Words, first_return, query, sparse


def column_map(column):
    if not column:
        raise ValueError("empty column")
    # Stable sorting L positions constructs inverse LF = forward FL.
    fl = sorted(range(len(column)), key=lambda row: column[row])
    return fl, [bytes([column[row]]) for row in fl]


def top_interval(fl, labels):
    keys = [labels[x] + labels[fl[x]] + labels[fl[fl[x]]] for x in range(len(fl))]
    best, lo = (0, 0), 0
    for hi in range(1, len(fl) + 1):
        if hi == len(fl) or keys[hi] != keys[lo]:
            if hi - lo > best[1] - best[0]:
                best = (lo, hi)
            lo = hi
    return best


def construct(column, mark):
    n = len(column)
    if not 0 <= mark < n:
        raise ValueError("marked row outside column")
    fl, labels = column_map(column)
    lo, hi = top_interval(fl, labels)
    # Merge overlapping/adjacent intervals; no implicit original/rank conversion.
    intervals = []
    for start, end in sorted([(lo, hi), (mark, mark + 1)]):
        if intervals and start <= intervals[-1][1]:
            intervals[-1] = (intervals[-1][0], max(end, intervals[-1][1]))
        else:
            intervals.append((start, end))
    anchors, words = Domain(n, intervals), Words()
    bands = sparse.from_rows(range(n), fl, labels, words)
    result, counts = first_return(bands, Domain(n, [(0, n)]), anchors, words)
    return result, anchors, words, counts, (lo, hi)


def replay(bands, words, mark, n):
    """Same marked-cycle then repetition semantics as the named Rust consumer."""
    if n < 1:
        raise ValueError("positive replay length required")
    starts = [b.lo for b in bands]
    row, output = mark, bytearray()
    while True:
        row, word = query(bands, starts, row, words)
        if not word:
            raise ValueError("byte-source replay requires nonempty return words")
        output.extend(word)
        if row == mark or len(output) >= n:
            break
    return (bytes(output) * ((n + len(output) - 1) // len(output)))[:n]
