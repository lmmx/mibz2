"""Event prices fitted on some i9 rows and tested on others. python3 -I model/price.py data/i9-observations.json

    wall = (user + kernel) / workers + gap
    kernel = faults * F + K0          user = U0 + refetch * R          gap = serial frees + the rest

Everything fitted is v0.5.35 on the i9. What is assumed for v0.5.38 is said where it is used.
"""
import json, sys

o = json.load(open(sys.argv[1]))
G = lambda b, c: o[b][c]
W = 10
OUT = 838_800_784 / 4096  # output pages, x4

base = G("decode-into", "wikidata-x4|0.5.35|w10|later")
into = G("decode-into", "wikidata-x4|into|w10|later")
F = (base["sys_ms"] - into["sys_ms"]) / (base["minflt"] - into["minflt"]) * 1e3  # us a fault, rusage
print(f"fit   F = {F:.3f} us of kernel time a fault (kept output, scratch and threads against none kept)")
ft = o["first_touch"]
k = ft["insitu-10"]
print(f"check F = {k['cycles:k'] / k['minor-faults']:.0f} kernel cycles a fault in the call by perf, "
      f"{k['cycles:k'] / k['minor-faults'] / (k['cycles'] / k['task-clock'] / 1e3):.3f} us at its own clock")
R = (into["user_ms"] - base["user_ms"]) / OUT * 1e3
print(f"fit   R = {R:.3f} us of user time to overwrite a populated page rather than one just zeroed ({R / 64 * 1e3:.1f} ns a line)")
pop, fr = ft["micro-w10-shared-populated-p4500"], ft["micro-w10-shared-fresh-p4500"]
c = (pop["cycles:u"] - fr["cycles:u"]) / 204777
print(f"check R = {c:.0f} cycles a page, {c / 64:.0f} a line, in the paced ten-worker micro-benchmark")

print("\nheld-out arms, x4, later calls: predicted from the row that keeps nothing")
z = G("output-reuse", "wikidata-x4|0|w10|later")
gap0 = z["call_ms"] - (z["user_ms"] + z["sys_ms"]) / W
FREE = 2.3  # serial frees, ms: the mean first-call contrast in data/serial-gap.txt (2.04, 1.91, 2.40), rounded up
for arm, keeps_out, keeps_scratch in (("B", 1, 0), ("S", 0, 1), ("BSW", 1, 1)):
    a = G("output-reuse", f"wikidata-x4|{arm}|w10|later")
    kern = z["sys_ms"] - (z["minflt"] - a["minflt"]) * F / 1e3
    user = z["user_ms"] + keeps_out * OUT * R / 1e3
    wall = (kern + user) / W + gap0 - keeps_scratch * FREE
    print(f"  {arm:4} predicted {wall:6.1f} ms, measured {a['call_ms']:6.1f} ({wall - a['call_ms']:+.1f});"
          f" kernel {kern:5.1f}/{a['sys_ms']:5.1f}, user {user:6.1f}/{a['user_ms']:6.1f}")

print("\nv0.5.38, x4, fresh, ten workers: 125.77 ms measured. Below, inferred, not measured on the i9:")
n = 220_700  # faults, this source, ten workers, counted on a VM
print(f"  faults {n}: kernel {n * F / 1e3:.0f} core-ms = {n * F / 1e4:.1f} ms of wall; output pages alone {OUT * F / 1e4:.1f}")
sc = 15_000
print(f"  scratch pages {sc}: first touch {sc * F / 1e4:.2f} ms of wall, and their serial free, 0.15 us a page, {sc * 0.15 / 1e3:.2f} ms")
