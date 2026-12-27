"""Pads, turn by turn, until no jump of a main path touches the end of a window: align.py TURN..."""
import json, subprocess, sys, os, re
sys.argv, turns = sys.argv[:1], sys.argv[1:]
import importlib.util
spec = importlib.util.spec_from_file_location("gen", "gen.py"); 
src = open("gen.py").read().split("names = sys.argv")[0]; G = {}; exec(src, G)
pads = json.load(open("pads.json")) if os.path.exists("pads.json") else {}
def build():
    json.dump(pads, open("pads.json", "w"))
    subprocess.run(["python3", "gen.py"], check=True)
    r = subprocess.run("nice cargo build --release --offline -j 2 2>&1 | grep -E '^error' -A7", shell=True, capture_output=True, text=True, env={**os.environ, "CARGO_TARGET_DIR": os.getcwd() + "/t"}).stdout
    assert not r, r
for t in turns:
    word, items, a, l = G["TURNS"][t], [], 0, 0
    for c in word:
        if c == "a":
            items.append((f"a{a}", "add"));
            if a % 4 == 3: items.append((f"a{a}", "test"))
            a += 1
        else: items.append((f"l{l}", "add")); l += 1
    for _ in range(40):
        build()
        o = subprocess.run(["python3", "code.py", "t/release/cfe-loop", t, "x"], capture_output=True, text=True).stdout
        m = re.search(r"first (\d+) (\S+) (\d+) (\d+)", o)
        if not m: print(o); break
        k, need = int(m[1]), int(m[3])
        if k >= len(items): print("the loop's own jump", o); break
        p = pads.setdefault(t, {}); it = items[k][0]
        p[it] = p.get(it, 0) + need
        print(t, items[k], "+", need, "=", p[it])
