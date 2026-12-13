"""One clairvoyant-optimal query order for each tile word given the parent offers Smart LTR leaves
(same model as certificate.py), printed beside Smart LTR's own order, sites relative to the word."""
from pathlib import Path
from runpy import run_path

HERE = Path(__file__).resolve().parent
C = run_path(str(HERE / "certificate.py"))
TILES = C["TILES"]


def best_path(word, parent, parent_paid):
    width = len(word)
    o = lambda j: int(word[j % width])
    is_target = lambda j: int(parent[(j // 2) % len(parent)]) == j % 2
    cut = next(j for j in range(width) if o(j - 1) == 0 and o(j) == 1 and not is_target(j))
    end = cut + width
    base = {j for j in range(cut, end + 1) if is_target(j) and (j // 2) % len(parent) in parent_paid} | {cut}
    full = (1 << width) - 1
    moves = {}
    for j in range(cut, end):
        nb = j + (1 if o(j) else -1)
        if cut <= nb < end:
            rec = {j} | ({nb} if o(nb) != o(j) else set())
            moves[j] = (sum(1 << (r - cut) for r in rec), (1 << (j - cut)) | (1 << (nb - cut)), max(rec) + 1)
    start = (0, 0, frozenset())
    prev = {start: None}
    layer = [start]
    while True:
        done = [s for s in layer if s[0] == full]
        if done:
            s, path = done[0], []
            while prev[s] is not None:
                s, j = prev[s]
                path.append((j - cut) % width)
            return path[::-1]
        nxt = []
        for s in layer:
            d, p, succ = s
            for j in base | succ:
                if j not in moves or p & moves[j][0]:
                    continue
                r, dm, sc = moves[j]
                t = (d | dm, p | r, succ | {sc})
                if t not in prev:
                    prev[t] = (s, j)
                    nxt.append(t)
        layer = nxt


parent, paid = TILES["PREFIX"], set(range(4))
for word in TILES["WORDS"]:
    cut, smart, nxt = TILES["price_word"](word, parent, paid)
    best = best_path(word, parent, paid)
    print(f"word {word}")
    print(f"  Smart LTR ({len(smart)}): {[(q - cut) % len(word) for q in smart]}")
    print(f"  clairvoyant ({len(best)}): {best}")
    parent, paid = word, nxt
