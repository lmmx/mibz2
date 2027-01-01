"""Check D and J component binaries, including monomorphised symbols."""
from pathlib import Path
import sys
import json
import re
from audit import jc, P, S, HEAD


def audit(arm, names):
    audit = {}
    for layout in "DJ":
        folder = S/(arm+"-"+layout)
        entry = audit[layout] = jc.inspect_binary(folder/"clock")
        summary = {}
        active = []
        for line in (folder/"dis").read_text().splitlines():
            if fm:=HEAD.match(line):
                active=[n for n in names if n in fm[2]]
                for n in active:
                    summary.setdefault(n,[0,0,0,0,0,0])
                continue
            if not active:
                continue
            jm=jc.JCC_RE.match(line)
            for n in active:
                row=summary[n]
                row[0]+=1
                row[1]+=line.count("xmm")
                row[2]+=line.count("ymm")
                row[3]+=line.count("pclmul")
                if jm and re.match(r"\s+[0-9a-f]+\b",line[jm.end():]):
                    row[4]+=1
                    row[5]+=int((int(jm[1],16)%32)+len(jm[2].split())>=32)
        assert all(k in summary for k in names), (summary,names)
        assert (entry["mibz2_unfused_32b_crossings"]==0)==(layout=="J"), entry
        if layout=="J":
            assert not any(row[-1] for row in summary.values())
        entry["lines_xmm_ymm_pclmul_direct_br_cross"]=summary
        print(layout, entry["sha256"][:10], entry["text_bytes"],entry["mibz2_unfused_32b_crossings"],summary)
    assert audit["J"]["sha256"]!=audit["D"]["sha256"]
    (P/"evidence"/(arm+"-code.json")).write_text(json.dumps(audit,indent=2,sort_keys=True)+"\n")


if __name__ == "__main__":
    audit(sys.argv[1],sys.argv[2:])
