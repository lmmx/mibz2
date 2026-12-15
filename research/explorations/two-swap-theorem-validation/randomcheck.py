"""Random words beyond the exhaustive range: the literal text rule's k* = D+2 against an
independent exact enumeration of all cyclic words with a given k-window inventory (depth-first
search over window counts, distinct words only, stopping at two). Requires k = D+2 to give exactly
one primitive necklace and k = D+1 (when D >= 0) to give at least two."""
import random
import sys
from collections import Counter
from smallcheck import bwt, text_rule_D, inventory

sys.setrecursionlimit(100000)


def canon(w):
    n = len(w)
    return min(w[i:] + w[:i] for i in range(n))


def primitive(w):
    n = len(w)
    return len({w[i:] + w[:i] for i in range(n)}) == n


def realizations(w, k, stop=2, budget=2_000_000):
    """Distinct primitive necklaces with w's cyclic k-window multiset (up to `stop`)."""
    n = len(w)
    inv = Counter(inventory(w, k))
    first = min(inv)
    out = set()
    steps = [0]
    by_prefix = {}
    for x in inv:
        by_prefix.setdefault(x[:-1], []).append(x)
    seq = list(first)          # the word is first window followed by one new letter per window
    inv[first] -= 1

    def rec(m):                # m windows placed
        steps[0] += 1
        if steps[0] > budget:
            raise TimeoutError
        if len(out) >= stop:
            return
        if m == n:
            word = tuple(seq[:n])
            # closure: the cyclic windows of word must equal the multiset (checked directly)
            if Counter(inventory(word, k)) == Counter(inventory(w, k)) and primitive(word):
                out.add(canon(word))
            return
        pre = tuple(seq[len(seq) - (k - 1):]) if k > 1 else ()
        for x in by_prefix.get(pre, []):
            if inv[x] > 0:
                inv[x] -= 1
                seq.append(x[-1])
                rec(m + 1)
                seq.pop()
                inv[x] += 1
    rec(1)
    return out


def main(seed, trials, s, lo, hi):
    rng = random.Random(seed)
    done = skipped = 0
    hist = Counter()
    while done + skipped < trials:
        n = rng.randint(lo, hi)
        w = tuple(rng.randrange(s) for _ in range(n))
        if not primitive(w):
            continue
        L, starts, h = bwt(w)
        D = text_rule_D(L, starts, h)
        k = 1 if D < 0 else D + 2
        try:
            if k >= 2:
                assert len(realizations(w, k)) == 1, ('not unique at D+2', w, k)
            if D >= 1:  # at D+1 >= 2 an alternative must exist
                assert len(realizations(w, k - 1)) >= 2, ('unique below D+2', w, k)
            done += 1
            hist[k] += 1
        except TimeoutError:
            skipped += 1
    print(f'seed {seed} alphabet {s} n {lo}..{hi}: checked {done}, budget-skipped {skipped}, k* histogram {dict(sorted(hist.items()))}', flush=True)


if __name__ == '__main__':
    for arg in sys.argv[1:]:
        seed, trials, s, lo, hi = map(int, arg.split(':'))
        main(seed, trials, s, lo, hi)


def motif_main(seed, trials, s, lo, hi):
    """Repetitive words: random concatenations of a few random motifs with point mutations, so
    long repeats force large k* as in text."""
    rng = random.Random(seed)
    done = skipped = 0
    hist = Counter()
    while done + skipped < trials:
        motifs = [tuple(rng.randrange(s) for _ in range(rng.randint(3, 9))) for _ in range(rng.randint(2, 4))]
        n = rng.randint(lo, hi)
        w = []
        while len(w) < n:
            w.extend(rng.choice(motifs))
        w = [x if rng.random() > 0.03 else rng.randrange(s) for x in w[:n]]
        w = tuple(w)
        if not primitive(w):
            continue
        L, starts, h = bwt(w)
        D = text_rule_D(L, starts, h)
        k = 1 if D < 0 else D + 2
        try:
            if k >= 2:
                assert len(realizations(w, k)) == 1, ('not unique at D+2', w, k)
            if D >= 1:
                assert len(realizations(w, k - 1)) >= 2, ('unique below D+2', w, k)
            done += 1
            hist[k] += 1
        except TimeoutError:
            skipped += 1
    print(f'motif seed {seed} alphabet {s} n {lo}..{hi}: checked {done}, budget-skipped {skipped}, k* histogram {dict(sorted(hist.items()))}', flush=True)
