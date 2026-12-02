"""Exact reference only: explicitly charges an unrolled orbit, not compression."""

from dataclasses import dataclass


@dataclass(frozen=True)
class Shortcut:
    row: int
    word: tuple[int, ...]
    destination: int


def literal(p, labels, start, length):
    row = start
    output = []
    for _ in range(length):
        output.append(labels[row])
        row = p[row]
    return tuple(output), row


def certify(p, labels, row, length):
    word, destination = literal(p, labels, row, length)
    return Shortcut(row, word, destination)


def validate(p, labels, shortcuts):
    n = len(p)
    if n == 0 or sorted(p) != list(range(n)) or len(labels) != n:
        raise ValueError("invalid labelled permutation")
    by_row = [[] for _ in p]
    for shortcut in shortcuts:
        if not 0 <= shortcut.row < n or len(shortcut.word) < 2:
            raise ValueError("invalid shortcut source or length")
        expected = literal(p, labels, shortcut.row, len(shortcut.word))
        if expected != (shortcut.word, shortcut.destination):
            raise ValueError("uncertified shortcut")
        by_row[shortcut.row].append(shortcut)
    return by_row


def dispatch(p, labels, shortcuts, start, horizon, *, greedy=False):
    by_row = validate(p, labels, shortcuts)
    if not 0 <= start < len(p) or horizon < 0:
        raise ValueError("invalid start or horizon")
    # This is H+1 explicit original-coordinate rows: not a compact product.
    rows = [start]
    for _ in range(horizon):
        rows.append(p[rows[-1]])
    costs = [0] * (horizon + 1)
    choices = [None] * horizon
    inspected = 0
    for offset in range(horizon - 1, -1, -1):
        options = [(1, None)]
        for shortcut in by_row[rows[offset]]:
            options.append((min(len(shortcut.word), horizon - offset), shortcut))
        inspected += len(options)
        if greedy:
            step, chosen = max(options, key=lambda option: option[0])
        else:
            step, chosen = min(
                options, key=lambda option: 1 + costs[offset + option[0]]
            )
        costs[offset] = 1 + costs[offset + step]
        choices[offset] = (step, chosen)
    output = []
    offset = 0
    path = []
    while offset < horizon:
        step, chosen = choices[offset]
        path.append((rows[offset], step))
        output.extend((labels[rows[offset]],) if chosen is None else chosen.word[:step])
        offset += step
    return {
        "visits": len(path),
        "output": tuple(output),
        "destination": rows[-1],
        "path": path,
        "orbit_rows": len(rows),
        "options_inspected": inspected,
    }
