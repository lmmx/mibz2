"""Exact threshold-copy coverage from the first seams of a run-length grammar.

Run with Python 3. A copy must have an entirely earlier, disjoint source.
The checker extracts small windows from the grammar and jumps over clean gaps.
Only the independent comparison algorithm expands the text. The range extractor
favours readability over the optimal per-rule construction of boundary contexts.
"""
from random import Random


class Grammar:
    """Each rule is ('lit', character), ('cat', left, right), or ('pow', child, exponent)."""

    def __init__(self, rules):
        self.rules = rules
        self.lengths = []
        for op, *args in rules:
            if op == "lit":
                size = 1
            elif op == "cat":
                size = sum(self.lengths[v] for v in args)
            else:
                v, exponent = args
                assert op == "pow" and exponent >= 2
                size = self.lengths[v] * exponent
            self.lengths.append(size)

    def first_seams(self):
        seen = set()
        seams = []

        def visit(v, start):
            if v in seen:
                return
            seen.add(v)
            op, *args = self.rules[v]
            if op != "lit":
                child = args[0]
                visit(child, start)
                seam = start + self.lengths[child]
                seams.append(seam)
                if op == "cat":
                    visit(args[1], seam)

        visit(len(self.rules) - 1, 0)
        return seams

    def expand_for_oracle(self):
        words = []
        for op, *args in self.rules:
            if op == "lit":
                words.append(args[0])
            elif op == "cat":
                words.append(words[args[0]] + words[args[1]])
            else:
                words.append(words[args[0]] * args[1])
        return words[-1]

    def extract(self, lo, hi):
        result = []

        def visit(v, a, b):
            if a >= b:
                return
            op, *args = self.rules[v]
            if op == "lit":
                result.append(args[0])
                return
            child = args[0]
            width = self.lengths[child]
            if op == "cat":
                visit(child, a, min(b, width))
                visit(args[1], max(0, a - width), b - width)
            else:
                for k in range(a // width, (b - 1) // width + 1):
                    visit(child, max(0, a - k * width), min(width, b - k * width))

        visit(len(self.rules) - 1, lo, hi)
        return "".join(result)


def compressed_spells(grammar, minimum):
    """Return the minimum number of spelled bytes and the number of skipped DP steps."""
    n = grammar.lengths[-1]
    k = 2 * minimum - 1
    windows = {}
    clean = []
    covered_to = 0
    for center in grammar.first_seams() + [n]:
        lo, hi = max(0, center - k), min(n, center + k + 1)
        if covered_to < lo:
            clean.append((covered_to, lo))
        # Store up to k following symbols for each exceptional start.
        new_lo = max(lo, covered_to)
        if new_lo < hi:
            fragment = grammar.extract(new_lo, min(n, hi + k - 1))
            for p in range(new_lo, hi):
                offset = p - new_lo
                windows[p] = fragment[offset:offset + k]
        covered_to = max(covered_to, hi)

    earliest = {}
    for p, window in windows.items():
        for size in range(minimum, len(window) + 1):
            word = window[:size]
            earliest[word] = min(p, earliest.get(word, p))

    # dp[t] is minimum spelled bytes in the first t positions.
    ring = [0] * (k + 1)
    position = 0

    def advance(end):
        nonlocal position
        for t in range(position + 1, end + 1):
            best = ring[(t - 1) % len(ring)] + 1
            for size in range(minimum, min(k, t) + 1):
                p = t - size
                window = windows.get(p)
                if window is None or earliest[window[:size]] <= p - size:
                    best = min(best, ring[p % len(ring)])
            ring[t % len(ring)] = best
        position = end

    skipped = 0
    for a, b in clean:
        middle = a + k - 1
        if b - k < middle + minimum:
            continue
        advance(middle)
        plateau = min(ring[t % len(ring)] for t in range(a, middle + 1))
        ring[:] = [plateau] * len(ring)
        skipped += b - middle
        position = b
    advance(n)
    return ring[n % len(ring)], skipped


def all_nonoverlap_matches(text):
    """All-pairs oracle for the longest legal copy starting at each position."""
    n = len(text)
    longest = [0] * n
    next_lcp = [0] * (n + 1)
    for p in reversed(range(n)):
        lcp = [0] * (n + 1)
        for q in range(p):
            if text[p] == text[q]:
                lcp[q] = 1 + next_lcp[q + 1]
                longest[p] = max(longest[p], min(lcp[q], p - q))
        next_lcp = lcp
    return longest


def direct_spells(longest, minimum):
    n = len(longest)
    dp = [n] * (n + 1)
    dp[0] = 0
    for p, limit in enumerate(longest):
        dp[p + 1] = min(dp[p + 1], dp[p] + 1)
        for size in range(minimum, limit + 1):
            dp[p + size] = min(dp[p + size], dp[p])
    return dp[n]


def random_grammar(rng):
    rules = [("lit", c) for c in "abc"]
    sizes = [1, 1, 1]
    for _ in range(rng.randint(5, 35)):
        i, j = rng.choices(range(len(rules)), k=2)
        if rng.randrange(4) == 0:
            exponent = rng.randrange(2, 6)
            rule, size = ("pow", i, exponent), sizes[i] * exponent
        else:
            rule, size = ("cat", i, j), sizes[i] + sizes[j]
        if size <= 250:
            rules.append(rule)
            sizes.append(size)
    return Grammar(rules)


def main():
    rng = Random(713)
    grammars = [random_grammar(rng) for _ in range(1000)]
    grammars.extend(Grammar([("lit", "a"), ("lit", "b"), ("cat", 0, 1),
                             ("pow", 2, e), ("cat", 3, 2)])
                    for e in (20, 40, 80, 160))
    cases = jumped_cases = skipped_total = 0
    for grammar in grammars:
        text = grammar.expand_for_oracle()
        assert text == grammar.extract(0, grammar.lengths[-1])
        seams = grammar.first_seams()
        assert seams == sorted(seams)
        longest = all_nonoverlap_matches(text)
        for minimum in range(1, min(11, len(text) + 2)):
            actual, skipped = compressed_spells(grammar, minimum)
            expected = direct_spells(longest, minimum)
            assert actual == expected, (text, minimum, expected, actual, grammar.rules)
            cases += 1
            jumped_cases += skipped > 0
            skipped_total += skipped
    print(f"{len(grammars)} grammars, {cases} threshold cases, no mismatches")
    print(f"{jumped_cases} cases jumped over clean gaps, {skipped_total} DP steps skipped")


if __name__ == "__main__":
    main()
