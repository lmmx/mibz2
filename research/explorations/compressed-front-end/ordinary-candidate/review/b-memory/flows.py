import json, sys
from flow import *
def lay(w, name, big, C, g, wait):
    f = flow(w, big, C, g, wait); json.dump({"setup": 4 * w, "blocks": f}, open(f"lay/{name}.json", "w")); return f
if __name__ == "__main__":
  for w in (2, 4, 8):
    C = [("c", 7)] * w + [("c", 8)] * w
    g = [(655370, w)] + [(679000 + 5 * i, 1) for i in range(w)] + [(776000 + 5 * i, 1) for i in range(w)] + [(870000 + 5 * i, 1) for i in range(w)]
    lay(w, f"f{w}", 890_000, C, g, 100)
