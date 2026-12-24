"""Price whole equal-word image-cohort moves in marked right-end induction.

An unmarked rightmost source band must strictly exceed the entire rightmost
image spelling cohort in live width. No mark-bearing operand is allowed.
A qualifying batch of k>=2 steps has one geometry splice in a representation
with group names, a known suffix mass, and both ends of the group available.
We count disjoint opportunities, without timing such a representation.
"""

from argparse import ArgumentParser
from collections import Counter
from itertools import product
from pathlib import Path
import numpy as np
from w16_proxy_overlay_check import BandList, rle1, sa_doubling


def census(t, verify=False):
    n = len(t)
    sa = sa_doubling(t, True)
    p = int(np.nonzero(sa == 0)[0][0])
    last = np.frombuffer(t, np.uint8)[(sa - 1) % n]
    cuts = sorted(set([0, p, p + 1, n] + (np.nonzero(last[1:] != last[:-1])[0] + 1).tolist()))
    labels = last[cuts[:-1]].tolist()
    width = np.diff(cuts).tolist()
    mark = [v == p for v in cuts[:-1]]
    ids = list(range(len(width)))
    images = BandList(sorted(ids, key=labels.__getitem__))
    sources = BandList(ids)
    w = labels.copy()
    names = {}
    sizes = {c: 1 for c in labels}
    mass = Counter()
    cnt = Counter()
    nm = Counter()
    for j in ids:
        mass[w[j]] += width[j]
        cnt[w[j]] += 1
        nm[w[j]] += mark[j]
    steps = 0
    credit = Counter()
    batchend = -1
    batch = None
    last_strict = None
    streak = 0

    def close_streak(k, signature):
        for threshold in (2, 4, 8, 16):
            if k >= threshold:
                credit[f"uniform streaks of at least {threshold}"] += 1
                credit[f"uniform saving at threshold {threshold}"] += k - 1
                if sizes[signature[1]] + sizes[signature[2]] <= 16:
                    credit[f"inline result uniform saving at threshold {threshold}"] += k - 1
                if sizes[signature[2]] <= 16:
                    credit[f"short loser uniform saving at threshold {threshold}"] += k - 1
                if sizes[signature[2]] == 1:
                    credit[f"byte loser uniform saving at threshold {threshold}"] += k - 1

    while sources.last != images.last:
        x, v = sources.last, images.last
        u, h = w[x], w[v]
        strict = (x, u, h) if width[x] > width[v] and not mark[x] and not mark[v] else None
        if strict is not None and strict == last_strict:
            streak += 1
            credit["all uniform strict-suffix saving"] += 1
        else:
            close_streak(streak, last_strict)
            streak = int(strict is not None)
        last_strict = strict
        if (
            steps >= batchend
            and cnt[h] >= 2
            and u != h
            and not mark[x]
            and not nm[h]
            and width[x] > mass[h]
        ):
            batchend = steps + cnt[h]
            credit["batches"] += 1
            credit["saved elementary steps"] += cnt[h] - 1
            k = cnt[h]
            credit["max cohort"] = max(credit["max cohort"], k)
            credit["literal V saving" if h < 256 else "nonterminal V saving"] += k - 1
            credit["literal V batches" if h < 256 else "nonterminal V batches"] += 1
            credit["long loser savings" if sizes[h] > 16 else "short loser savings"] += k - 1
            credit[
                "long result savings" if sizes[h] + sizes[u] > 16 else "short result savings"
            ] += k - 1
            if verify:
                suffix = []
                z = v
                while z >= 0 and w[z] == h:
                    suffix.append(z)
                    z = images.prev[z]
                assert len(suffix) == cnt[h] and x not in suffix
                batch = (h, x, suffix, width[x] - mass[h], images.next[x])
        if batch and verify:
            assert x == batch[1] and h == batch[0]
            assert v == batch[2][len(batch[2]) - (batchend - steps)]
        key = u, h
        name = names.setdefault(key, 256 + len(names))
        sizes[name] = sizes[u] + sizes[h]
        sz = min(width[x], width[v])
        m = mark[x] or mark[v]
        mass[u] -= sz
        mass[h] -= sz
        mass[name] += sz
        if width[x] == sz:
            cnt[u] -= 1
            nm[u] -= mark[x]
        if width[v] == sz:
            cnt[h] -= 1
            nm[h] -= mark[v]
        cnt[name] += 1
        nm[name] += m
        if width[v] > width[x]:
            width[v] -= sz
            new = x
            sources.remove(x)
            sources.insert_after(x, v)
        elif width[x] > width[v]:
            width[x] -= sz
            new = v
            images.remove(v)
            images.insert_after(v, x)
        else:
            new = x
            images.remove(v)
            sources.remove(x)
            sources.replace(v, x)
        w[new] = name
        mark[new] = m
        steps += 1
        if steps == batchend and batch and verify:
            h, x, suffix, finalwidth, oldnext = batch
            assert width[x] == finalwidth
            # If X's image previously immediately preceded the removed
            # suffix, the next surviving image after the batch is the end.
            surviving = -1 if oldnext in suffix else oldnext
            z = x
            for j in reversed(suffix):
                assert images.next[z] == j and w[j] == name
                z = j
            assert images.next[z] == surviving
            batch = None
    close_streak(streak, last_strict)
    assert credit["all uniform strict-suffix saving"] == credit["uniform saving at threshold 2"]
    credit["elementary steps"] = steps
    return credit


def check_suffix(t):
    """Explicit endpoint splice against k elementary relinks for whole and partial suffixes."""
    n = len(t)
    sa = sorted(range(n), key=lambda i: t[i:] + t[:i])
    row = sa.index(0)
    last = bytes(t[p - 1] for p in sa)
    starts = sorted({0, n, row, row + 1} | {i for i in range(1, n) if last[i] != last[i - 1]})
    w = [b - a for a, b in zip(starts, starts[1:])]
    words = [last[a : a + 1] for a in starts[:-1]]
    marked = [a == row for a in starts[:-1]]
    src = list(range(len(w)))
    img = sorted(src, key=words.__getitem__)

    def step():
        x, v = src[-1], img[-1]
        key = words[x] + words[v]
        flag = marked[x] or marked[v]
        if w[x] > w[v]:
            w[x] -= w[v]
            img.pop()
            img.insert(img.index(x) + 1, v)
            survivor = v
        elif w[x] < w[v]:
            w[v] -= w[x]
            src.pop()
            src.insert(src.index(v) + 1, x)
            survivor = x
        else:
            img.pop()
            src.pop()
            src[src.index(v)] = x
            survivor = x
        words[survivor] = key
        marked[survivor] = flag

    counts = Counter()
    while src[-1] != img[-1]:
        x = src[-1]
        V = words[img[-1]]
        suffix = []
        mass = 0
        for v in reversed(img):
            if x == v or marked[x] or marked[v] or words[v] != V or mass + w[v] >= w[x]:
                break
            mass += w[v]
            suffix.append(v)
        if len(suffix) < 2:
            step()
            continue
        k = len(suffix)
        counts["whole" if k == sum(words[b] == V for b in img) else "partial"] += 1
        base = img[:-k]
        at = base.index(x) + 1
        image_after = base[:at] + suffix[::-1] + base[at:]
        expected_src = src.copy()
        expected_width = w.copy()
        expected_words = words.copy()
        expected_marks = marked.copy()
        expected_width[x] -= mass
        key = words[x] + V
        for v in suffix:
            expected_words[v] = key
        for _ in suffix:
            step()
        assert img == image_after and src == expected_src and w == expected_width
        assert words == expected_words and marked == expected_marks
    return counts


if __name__ == "__main__":
    ap = ArgumentParser(description=__doc__)
    ap.add_argument("--check", action="store_true")
    ap.add_argument("paths", nargs="*")
    args = ap.parse_args()
    if args.check:
        count = 0
        total = Counter()
        splices = Counter()
        for q, m in ((2, 10), (3, 7)):
            for n in range(1, m + 1):
                for word in product(range(q), repeat=n):
                    t = bytes(word)
                    if (t + t).find(t, 1) != n:
                        continue
                    total.update(census(t, True))
                    splices.update(check_suffix(t))
                    count += 1
        print(
            count,
            "primitive columns;",
            total["batches"],
            "whole-cohort splices verified; independent suffix checks",
            dict(splices),
        )
    for path in args.paths:
        print(path, dict(census(rle1(Path(path).read_bytes()[:200000]), True)), flush=True)
