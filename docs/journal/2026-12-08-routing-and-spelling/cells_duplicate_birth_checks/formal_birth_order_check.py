"""Self-contained exhaustive checks for birth order of right-end Rauzy words.
Run: python formal_birth_order_check.py. Input blocks are primitive cyclic texts.
"""

from itertools import groupby, product


def check(text):
    n = len(text)
    order = sorted(range(n), key=lambda i: text[i:] + text[:i])
    column = tuple(text[i - 1] for i in order)
    groups = [(a, len(list(v))) for a, v in groupby(column)]
    byte = {i: (a,) for i, (a, w) in enumerate(groups)}
    width = {i: w for i, (a, w) in enumerate(groups)}
    formal = {i: (i,) for i in byte}
    history = set(formal.values())
    top = list(byte)
    bottom = sorted(top, key=byte.__getitem__)
    steps = twins = 0
    while top[-1] != bottom[-1]:
        a, b = top[-1], bottom[-1]
        w = byte[a] + byte[b]
        f = formal[a] + formal[b]
        assert f not in history
        history.add(f)
        if width[a] > width[b]:
            width[a] -= width[b]
            bottom.pop()
            bottom.insert(bottom.index(a) + 1, b)
            x = b
        elif width[a] < width[b]:
            width[b] -= width[a]
            top.pop()
            top.insert(top.index(b) + 1, a)
            x = a
        else:
            top.pop()
            bottom.pop()
            bottom[bottom.index(a)] = b
            x = b
        byte[x], formal[x] = w, f
        # Stable sort, shorter word before any extension.
        assert sorted(top, key=byte.__getitem__) == bottom
        left = bottom.index(x)
        assert not any(byte[y] == w for y in bottom[:left])
        if any(byte[y] == w for y in bottom[left + 1 :]):
            assert byte[bottom[left + 1]] == w
            twins += 1
        assert all(byte[x] != byte[y] for x, y in zip(top, top[1:]))
        steps += 1
    return steps, twins


if __name__ == "__main__":
    cases = steps = twins = 0
    for q, nmax in ((2, 11), (3, 8)):
        for n in range(1, nmax + 1):
            for word in product(range(q), repeat=n):
                if any(word[i:] + word[:i] == word for i in range(1, n)):
                    continue
                s, t = check(word)
                cases += 1
                steps += s
                twins += t
    print(f"{cases} primitive words, {steps} births, {twins} live duplicates")
