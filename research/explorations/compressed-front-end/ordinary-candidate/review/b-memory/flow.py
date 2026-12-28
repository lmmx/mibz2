"""flow.py: list blocks without pads behind one long wait"""
import model, itertools
def flow(w, big, setup, groups, wait):
    f = [("b", big, wait)] + [("b", big, 0)] * (w - 1) + setup
    for n, c in groups: f += [("l", n, 0)] * c
    return f
def show(w, f, jit=0.1):
    r = model.ratio(f, w, range(1, 7), jit); return " ".join(f"{x[0]:+.2f}" for x in r), int(sum(x[1] for x in r) / 6), int(sum(x[2] for x in r) / 6)
if __name__ == "__main__":
    for w in (2, 4, 8):
        C = [("c", 7)] * w + [("c", 8)] * w
        for g in ([(655370, w), (679000, w), (776000, w), (860000, w)], [(655370, w), (679000, 2 * w), (776000, 2 * w), (860000, 2 * w)], [(655370, w)] + [(679000 + i, 1) for i in range(w)] + [(776000 + i, 1) for i in range(w)] + [(870000 + i, 1) for i in range(w)]):
            print(w, show(w, flow(w, 890_000, C, g, 60)))
