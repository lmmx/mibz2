"""Check the committed lazy-evaluation count on a one-long-join family.

Run with Python 3. All symbols here denote encoded symbols.
"""

from itertools import takewhile


def binary_debruijn(order):
    state = [0] * (order + 1)
    out = bytearray()

    def generate(t, period):
        if t > order:
            if order % period == 0:
                out.extend(state[1 : period + 1])
            return
        state[t] = state[t - period]
        generate(t + 1, period)
        if state[t - period] == 0:
            state[t] = 1
            generate(t + 1, t)

    generate(1, 1)
    return bytes(out)


def text_for(order):
    word = binary_debruijn(order)
    doubled = word * 2
    pivot = doubled.index(bytes([1]) + bytes(order - 1))
    word = doubled[pivot : pivot + len(word)]
    # Use 0 for the unique sentinel and 1, 2 for the binary symbols.
    return bytes([0]) + bytes(1 + c for c in word + word[:order])


def common_prefix(a, b):
    return sum(1 for _ in takewhile(lambda x: x[0] == x[1], zip(a, b)))


def evaluate(text, threshold, cyclic):
    n = len(text)
    words = [text[p:] + (text[:p] if cyclic else b"") for p in range(n)]
    sa = sorted(range(n), key=words.__getitem__)
    bwt = [text[p - 1] for p in sa]
    heights = [0] + [common_prefix(words[a], words[b]) for a, b in zip(sa, sa[1:])]
    joins = [b for b in range(1, n) if bwt[b - 1] != bwt[b] and heights[b] >= threshold]
    assert len(joins) == 1
    join = joins[0]
    limits = [0] * n
    results = []
    for k in range(1, 2 ** (threshold - 2) + 1):
        # Extending to radius k only introduces rank pairs exactly k apart.
        for i in range(n - k):
            a, b = sorted((sa[i], sa[i + k]))
            length = min(min(heights[i + 1 : i + k + 1]), n - b)
            limits[b] = max(limits[b], length)
        marked = set(sa[max(join - k, 0) : min(join + k, n)])
        p = evaluations = copies = gaps = 0
        previous_literal = False
        while p < n:
            if p in marked or not previous_literal:
                evaluations += 1
            else:
                assert limits[p] < threshold
            if limits[p] >= threshold:
                copies += 1
                previous_literal = False
                p += limits[p]
            else:
                if not previous_literal:
                    gaps += 1
                previous_literal = True
                p += 1
        assert (copies, gaps, evaluations) == (1, 1, 2 * k + 1)
        results.append(evaluations)
    return results


if __name__ == "__main__":
    configurations = 0
    for order in range(2, 10):
        word = text_for(order)
        for cyclic in (False, True):
            counts = evaluate(word, order, cyclic)
            configurations += len(counts)
            if order == 8:
                print(
                    "cyclic" if cyclic else "linear", [(k, counts[k - 1]) for k in (1, 2, 4, 8, 64)]
                )
    print(configurations, "configurations with one copy, one gap, one join and E(k) = 2k + 1")
