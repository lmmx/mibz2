"""Borrow the dead rule domain to bound packed induction, without any arena growth."""
from pathlib import Path

here = Path(__file__).resolve().parent


def patch(ep, arm, swap):
    if arm == "cutprice":
        s=ep.read_text()
        i=s.index("        let spirals = widest > CERTIFIED_WIDTH;",s.index("    fn induced_out_scratch_flat_with"))
        ep.write_text(s[:i]+"        let t = std::time::Instant::now();\n"+s[i:])
        swap(ep, "        if e.tape.failed {", """        eprintln!("cuts {ns} {} {} {} {} {steps} {} {}", e.nodes, most, e.a.len(), e.tape.v.len(), spirals, t.elapsed().as_nanos());
        if e.tape.failed {""")
        return
    raise ValueError(arm)
