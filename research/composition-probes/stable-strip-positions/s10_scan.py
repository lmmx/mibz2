"""Read the two inlined long-word reductions from the original S10 profiles."""
from collections import Counter
import csv
from pathlib import Path
import sys
import p14
from profile import save,sha,LABEL
from score import EVENTS


def main(work,out):
    with (out/"inputs.tsv").open() as f:
        hashes={r["layout"]:r for r in csv.DictReader(f,delimiter="\t")}
    subs=[]
    for l in "DJ":
        name=f"s10-sim-{l}"
        path=work/(name+"-wiki-217.cg")
        assert sha(path.read_bytes())==hashes[l]["simulation_sha256"]
        assert sha((work/"bin"/name).read_bytes())==hashes[l]["binary_sha256"]
        code=p14.asm(work/(name+".asm"),LABEL["reduce"])
        events,calls,_=p14.read(path,LABEL["reduce"])
        start,end,tail=((0x43590,0x437ce,0x439dd) if l=="D" else (0x44400,0x4463e,0x4484d))
        assert code[start][0]==code[end][0]=="movdqu" and code[tail][0]=="jmp"
        for which,lo,hi in [("head",start,end),("last",end,tail+1)]:
            count=Counter()
            opcodes=Counter()
            for pc,(op,args) in code.items():
                if lo<=pc<hi and events[pc]["Ir"]:
                    assert pc not in calls
                    count.update(events[pc])
                    opcodes[op]+=1
            visits=events[lo]["Ir"]
            instr=count["Ir"]/visits
            subs.append([l,which,hex(lo),hex(hi-1),visits,sum(opcodes.values()),
                         opcodes["pcmpeqb"],opcodes["sbb"],opcodes["pmovmskb"],
                         f"{instr:.4f}",f"{p14.units(count):.2f}",*[count[k] for k in EVENTS]])
            print(*subs[-1][:12])
    save(out/"scan.tsv",
         "layout region first upper_inclusive visits sites pcmpeqb sbb pmovmskb Ir_each U".split()+EVENTS,
         subs)


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
