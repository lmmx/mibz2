"""Check the threshold-copy activation marks on primitive cyclic BWT blocks.

Brute-force oracle and check of the event-based greedy sweep. Distances and
thresholds are encoded bytes. Run with Python 3. No external dependencies.
"""

from bisect import bisect_right
from itertools import product


def activation_list(text, sa, radius, threshold, disjoint):
    n = len(text)
    rotations = [text[i:] + text[:i] for i in sa]
    bwt = [text[i - 1] for i in sa]
    long_joins = [
        j
        for j in range(1, n)
        if bwt[j - 1] != bwt[j] and rotations[j - 1][:threshold] == rotations[j][:threshold]
    ]
    halo = set()
    for b in long_joins:
        halo.update(range(max(0, b - radius), min(n, b + radius)))
    primary = sa.index(0)
    halo.update(range(max(0, primary - radius), min(n, primary + radius + 1)))

    events = set()
    for x in halo:
        p = sa[x]
        if p == 0 or p + threshold > n:
            continue
        for y in range(max(0, x - radius), min(n, x + radius + 1)):
            q = sa[y]
            if q >= p or (disjoint and p - q < threshold):
                continue
            if q != 0 and bwt[y] == bwt[x]:
                continue
            if rotations[x][:threshold] == rotations[y][:threshold]:
                events.add(p)
                break
    return sorted(events)


def direct_limits(text, sa, radius, disjoint):
    n = len(text)
    limit = [0] * n
    for x, p in enumerate(sa):
        for q in sa[max(0, x - radius) : x + radius + 1]:
            if q >= p:
                continue
            cap = min(n - p, p - q) if disjoint else n - p
            w = 0
            while w < cap and text[p + w] == text[q + w]:
                w += 1
            limit[p] = max(limit[p], w)
    return limit


def greedy(limit, threshold, events=None):
    phrases = []
    p = 0
    while p < len(limit):
        if limit[p] >= threshold:
            phrases.append((p, limit[p]))
            p += limit[p]
        elif events is None:
            p += 1
        else:
            j = bisect_right(events, p)
            p = events[j] if j < len(events) else len(limit)
    return phrases


def check_prefix_cycle(text, starts, threshold):
    """Read L-byte cyclic contexts from truncated words between successive marks."""
    n = len(text)
    clipped = []
    for i, p in enumerate(starts):
        q = starts[(i + 1) % len(starts)]
        width = (q - p) % n or n
        clipped.append((text[p:] + text[:p])[: min(width, threshold)])
    following = b""
    got = [b""] * len(starts)
    for _ in range(2):
        for j in reversed(range(len(starts))):
            following = (clipped[j] + following)[:threshold]
            got[j] = following
    assert got == [(text[p:] + text[:p])[:threshold] for p in starts]
    return dict(zip(starts, got))


def prefix_match(a, b):
    return next(
        (i for i, (left, right) in enumerate(zip(a, b)) if left != right), min(len(a), len(b))
    )


def residual_oracle(text, sa):
    """Build unary connection metadata and check the capped residual at every rank gap."""
    n = len(text)
    isa = {p: x for x, p in enumerate(sa)}
    psi = [isa[(p + 1) % n] for p in sa]
    first = [text[p] for p in sa]
    last = [text[p - 1] for p in sa]
    rotations = [text[p:] + text[:p] for p in sa]
    clip_marks = {0, n - 1}
    clip_marks.update(j for b in range(1, n) if last[b - 1] != last[b] for j in (b - 1, b))
    starts = sorted(sa[x] for x in clip_marks)
    connections = []
    bottoms = set()
    for x in range(1, n):
        e, depth = x, 0
        while first[e - 1] == first[e] and psi[e] == psi[e - 1] + 1:
            e = psi[e]
            depth += 1
            assert depth < n
        connections.append((e, depth))
        bottoms.add(e)
    positive = full = pairwise = 0
    for bound in range(1, min(6, n) + 1):
        contexts = check_prefix_cycle(text, starts, bound)
        residuals = {}
        for e in bottoms:
            if first[e - 1] != first[e]:
                residuals[e] = 0
            else:
                u, v = psi[e - 1], psi[e]
                assert u in clip_marks and v in clip_marks
                h = 1 + prefix_match(contexts[sa[u]], contexts[sa[v]])
                residuals[e] = min(bound, h)
                positive += 1
        out = [min(bound, a + residuals[e]) for e, a in connections]
        for x, value in enumerate(out, 1):
            assert value == min(bound, prefix_match(rotations[x - 1], rotations[x]))
            full += 1
        for i in range(n):
            for j in range(i + 1, n):
                assert min(out[i:j]) == min(bound, prefix_match(rotations[i], rotations[j]))
                pairwise += 1
    return full, pairwise, positive


def main():
    texts = cases = transitions = eligible_events = 0
    gap_values = pair_values = positive_residuals = 0
    for alphabet, max_length in ((2, 10), (3, 7)):
        for n in range(1, max_length + 1):
            for letters in product(range(alphabet), repeat=n):
                text = bytes(letters)
                if (text + text).find(text, 1) < n:
                    continue
                sa = sorted(range(n), key=lambda p: text[p:] + text[:p])
                gaps, pairs, positive = residual_oracle(text, sa)
                gap_values += gaps
                pair_values += pairs
                positive_residuals += positive
                for radius in (1, 2, 3):
                    for disjoint in (False, True):
                        limit = direct_limits(text, sa, radius, disjoint)
                        for threshold in range(1, min(4, n) + 1):
                            events = activation_list(text, sa, radius, threshold, disjoint)
                            activation = {
                                p for p in range(1, n) if limit[p - 1] < threshold <= limit[p]
                            }
                            assert activation <= set(events)
                            assert all(limit[p] >= threshold for p in events)
                            assert greedy(limit, threshold, events) == greedy(limit, threshold)
                            transitions += len(activation)
                            eligible_events += len(events)
                            cases += 1
                texts += 1
    print(
        f"{gap_values:,} capped adjacent LCPs, {pair_values:,} rank-pair extents, {positive_residuals:,} positive residual cases"
    )
    print(f"{texts:,} primitive words, {cases:,} threshold/source/radius cases")
    print(f"{transitions:,} positive transitions covered by {eligible_events:,} eligible events")
    print("Direct and event-successor greedy parses agree in every case")


if __name__ == "__main__":
    main()
