import sys, model
from step import *
def make(w, name, **k):
    s, r = chain(w, 655_370, [7, 8], 20)
    return lay(w, name, sorted(r, reverse=True), [("c", 7), ("c", 8)], s, **k)
if __name__ == "__main__":
    w = int(sys.argv[1]); f = make(w, f"s{w}")
    print([f"{x[0]:+.2f} {x[1]} {x[2]}" for x in model.ratio(f, w, range(1, 7), .1)])
