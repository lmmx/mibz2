"""The Coffee/Comet Lake rows of uops.info's instructions.xml, one line a form.

usage: extract.py instructions.xml > cfl.tsv
form, fused slots, fused slots when indexed, ports, ports when indexed, latency between registers,
latency from the memory operand (after the load), fuses-with-branches
"""
import re
import sys
import xml.etree.ElementTree as ET

KEEP = {"BASE", "BMI1", "BMI2", "LZCNT", "AVX", "AVX2", "SSE", "SSE2", "SSE3", "SSSE3", "SSE4",
        "PCLMULQDQ", "MOVBE", "ADOX_ADCX", "LONGMODE", "PAUSE", "SSE42", "SSE4a", "POPCNT", "FMA", "X87"}
rows = {}
for _, e in ET.iterparse(sys.argv[1]):
    if e.tag != "instruction":
        continue
    if e.get("extension") in KEEP:
        for a in e.findall("architecture"):
            if a.get("name") != "CFL":
                continue
            for m in a.findall("measurement"):
                lat, mem = 0, 0
                for x in m.findall("latency"):
                    for k in ("cycles", "max_cycles"):
                        if x.get(k):
                            lat = max(lat, int(x.get(k)))
                    for k in ("cycles_mem", "max_cycles_mem"):
                        if x.get(k):
                            mem = max(mem, int(x.get(k)))
                slots = m.get("uops_retire_slots") or m.get("uops_retire_slots_same_reg") or "1"
                rows[e.get("string")] = (
                    slots, m.get("uops_retire_slots_indexed", slots), m.get("ports", ""),
                    m.get("ports_indexed", m.get("ports", "")), str(lat), str(mem),
                    "1" if m.get("macro_fusible") else "0")
    e.clear()
for k in sorted(rows):
    print("\t".join((k,) + rows[k]))
