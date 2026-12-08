"""Exact union of certified overlapping first-return maps; no payload reads."""

from dataclasses import dataclass


@dataclass(frozen=True)
class Edge:
    target: int
    steps: int
    word: int


@dataclass(frozen=True)
class View:
    target: int
    steps: int
    word: int
    prefix_bytes: int


def positive_int(value):
    return type(value) is int and value > 0


def validate(edges, lengths, common):
    if any(type(x) is not int or x < 0 for x in edges):
        raise ValueError("invalid original row")
    if {e.target for e in edges.values()} != set(edges):
        raise ValueError("not an original-coordinate permutation")
    for edge in edges.values():
        if type(edge.target) is not int or edge.target < 0:
            raise ValueError("invalid original target row")
        if type(edge.word) is not int or edge.word < 0:
            raise ValueError("invalid word identity")
        if not positive_int(edge.steps):
            raise ValueError("steps must be positive integers")
        length = lengths.get(edge.word)
        if type(length) is not int or length < 0:
            raise ValueError("word has no nonnegative byte length")
    unseen = set(edges)
    # One stable key scan avoids repeatedly restarting iteration over a set
    # whose deleted buckets can otherwise make many short cycles expensive.
    for x in edges:
        if x not in unseen:
            continue
        cycle = set()
        while x not in cycle:
            cycle.add(x)
            unseen.remove(x)
            x = edges[x].target
        if not cycle & common:
            raise ValueError("input cycle misses the common anchors")


def events(edges, lengths, common, start):
    """One common-anchor arc, with both step and byte prefix coordinates."""
    out = []
    row, steps, size = start, 0, 0
    while True:
        edge = edges[row]
        out.append((steps, size, row, edge))
        steps += edge.steps
        size += lengths[edge.word]
        row = edge.target
        if row in common:
            return out, (steps, size, row, None)


def merge_union(a, b, lengths):
    """Return prefix views plus record counts. Inputs certify one p and labels.

    Lengths may describe compressed words of arbitrarily large logical size.
    Payload equality and same-base-permutation provenance are caller obligations.
    """
    common = a.keys() & b.keys()
    validate(a, lengths, common)
    validate(b, lengths, common)
    result = {}
    scans = 0
    for start in common:
        left, end_l = events(a, lengths, common, start)
        right, end_r = events(b, lengths, common, start)
        scans += len(left) + len(right)
        if end_l != end_r:
            raise ValueError("common arc endpoint/step/byte totals disagree")
        i = j = 0
        merged = []
        while i < len(left) or j < len(right):
            if j == len(right) or (i < len(left) and left[i][0] < right[j][0]):
                event = left[i]
                i += 1
            elif i == len(left) or right[j][0] < left[i][0]:
                event = right[j]
                j += 1
            else:
                if left[i][:3] != right[j][:3]:
                    raise ValueError("simultaneous events disagree")
                event = left[i]
                i += 1
                j += 1
            merged.append(event)
        merged.append(end_l)
        for current, following in zip(merged, merged[1:]):
            t, size, row, edge = current
            dt = following[0] - t
            db = following[1] - size
            if not 0 < dt <= edge.steps or not 0 <= db <= lengths[edge.word]:
                raise ValueError("inconsistent step or byte offsets")
            if row in result:
                raise ValueError("duplicate original row")
            result[row] = View(following[2], dt, edge.word, db)
    if result.keys() != a.keys() | b.keys():
        raise ValueError("incomplete union coverage")
    return result, {"input_edges_scanned": scans, "output_edges": len(result)}
