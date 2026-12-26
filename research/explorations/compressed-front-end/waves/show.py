"""python3 show.py inv LENS | check K | a1 | cal : read a wave's record"""
import json, sys
r = json.load(open("wave1.json"))
k = sys.argv[1]
if k == "inv":
    for i in r["inventions"]:
        if i["lens"] == sys.argv[2]:
            for c in i["candidates"]:
                for a, b in c.items(): print(f"[{a}] {b}\n")
                print("=" * 60)
            print("REJECTED"); [print("-", x) for x in i["rejected"]]
elif k == "check":
    c = r["checks"][int(sys.argv[2])]
    for v in c["verdicts"]:
        for a, b in v.items(): print(f"[{a}] {b}\n")
        print("=" * 60)
    print("RANKING", c["ranking"])
else:
    d = r["a1" if k == "a1" else "calibration"]
    for a, b in d.items(): print(f"[{a}] {b if isinstance(b,(str,int,float,bool)) else json.dumps(b,indent=1,ensure_ascii=False)}\n")
