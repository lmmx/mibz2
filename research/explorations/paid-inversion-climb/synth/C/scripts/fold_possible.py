"""Exhaustive information check for the exact-chain strip fold (FoldedStrips), build-free.

Run from anywhere:  python3 research/explorations/paid-inversion-climb/synth/C/scripts/fold_possible.py
Checks on the 4,476 exhaustive small blocks of synth/tools.py (T.possible):
  FoldedStrips -> Bands, FoldedStrips -> Induced           (expected True: the fold keeps what bands need)
  lossy control: word replaced by its length -> Bands       (expected False: the check has teeth)
  lossy control: absorbed strips dropped, head word kept as head byte only -> Bands (expected False)
DSL strip tuple (pos, thin_before, byte, w) from bulk-operation-synthesis/dsl.py:133; img = C[c] + thin_before + thick_before[c]
is the LF image of pos (full L coordinates); y -> x is an exact chain link when img(y) == pos(x) and w(y) == w(x).
"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2]))
import tools as T  # noqa: E402


def chains(env):
    strips, thin, mark, n = env["Strips"]
    tot = [0] * 256
    for c, w in thin:
        tot[c] += w
    for _pos, _tb, c, w in strips:
        tot[c] += w
    C, acc = [0] * 256, 0
    for c in range(256):
        C[c], acc = acc, acc + tot[c]
    thick_before, img = [0] * 256, []
    for pos, tb, c, w in strips:
        img.append(C[c] + tb + thick_before[c])
        thick_before[c] += w
    at = {s[0]: i for i, s in enumerate(strips)}
    succ = [at.get(img[i], -1) for i in range(len(strips))]
    succ = [j if j >= 0 and strips[j][3] == strips[i][3] else -1 for i, j in enumerate(succ)]
    has_pred = [False] * len(strips)
    for j in succ:
        if j >= 0:
            has_pred[j] = True
    out, seen = [], [False] * len(strips)
    for h in range(len(strips)):
        if has_pred[h]:
            continue
        ch = [h]
        seen[h] = True
        while succ[ch[-1]] >= 0:
            ch.append(succ[ch[-1]])
            seen[ch[-1]] = True
        out.append(ch)
    cyc = [i for i in range(len(strips)) if not seen[i]]   # closed exact cycles stay raw
    return strips, thin, mark, n, out, cyc


def folded(env, b, mode="full"):
    strips, thin, mark, n, chs, cyc = chains(env)
    heads = []
    for ch in chs:
        pos, tb, _c, w = strips[ch[0]]
        word = tuple(strips[i][2] for i in ch)
        if mode == "len":
            word = len(word)
        elif mode == "headbyte":
            word = word[:1]
        heads.append((pos, tb, w, word))
    return (tuple(heads), tuple(strips[i] for i in cyc), thin, mark, n)


def stats():
    ns = ab = cy = longest = blocks = 0
    for env, b in T._small():
        strips, thin, mark, n, chs, cyc = chains(env)
        blocks += 1
        ns += len(strips)
        ab += sum(len(ch) - 1 for ch in chs)
        cy += len(cyc)
        longest = max([longest] + [len(ch) for ch in chs])
    return dict(blocks=blocks, strips=ns, absorbed=ab, cycle_strips=cy, longest_chain=longest)


if __name__ == "__main__":
    print("suite", stats())
    ext = {"FoldedStrips": folded}
    print("FoldedStrips -> Bands  ", T.possible(["FoldedStrips"], ["Bands"], extra=ext))
    print("FoldedStrips -> Induced", T.possible(["FoldedStrips"], ["Induced"], extra=ext))
    print("lossy(word->len) -> Bands     ", T.possible(["FoldedStrips"], ["Bands"],
          extra={"FoldedStrips": lambda e, b: folded(e, b, "len")}))
    print("lossy(word->head byte) -> Bands", T.possible(["FoldedStrips"], ["Bands"],
          extra={"FoldedStrips": lambda e, b: folded(e, b, "headbyte")}))
