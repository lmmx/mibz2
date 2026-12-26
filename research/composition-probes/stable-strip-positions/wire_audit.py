"""Read existing worker calls and complete-binary disassembly, outside any timer."""
from pathlib import Path
from profile import LABEL, arcs, save, sha
import re
import sys

work, out = map(Path, sys.argv[1:])
LABEL.clear()
LABEL["AA"] = "::wire_fwd_edges_aa::<1008, 1024>"
LABEL["AVX2"] = "::wire_fwd_edges_plain_avx2::<1008, 1024>"
LABEL["plain"] = "::wire_fwd_edges_plain::<1008, 1024>"
observations, listings = [], []
for arm in ("stock", "w1"):
    for layout in "DJ":
        name = f"{arm}-worker-{layout}"
        for dataset, n, old in (("train",117,0), ("held",116,1), ("distinct",136,0)):
            _, count = arcs(work / f"{name}-{dataset}.cg")
            calls = [count[k][0] for k in LABEL]
            assert calls == ([n,0,0] if arm == "stock" else [old,n-old,0])
            observations.append([name, dataset, *calls])
        for mode in ("whole","worker"):
            image = f"{arm}-{mode}-{layout}"
            asm = (work / (image + ".asm")).read_text()
            funcs = re.split(r"\n(?=[0-9a-f]{16} <)", asm)
            for key in ("AA","AVX2"):
                s, = [fn for fn in funcs if fn.partition("\n")[0].endswith(LABEL[key]+">:")]
                assert ("%xmm" if key=="AA" else "%ymm") in s
                listings.append([image,key,len(s.splitlines())-1,s.count("%xmm"),
                                 s.count("%ymm"),sha(s.encode())])
save(out/"worker_calls.tsv", ["image","slice",*LABEL], observations)
save(out/"wire_listing.tsv", ["image","kind","lines","xmm","ymm","objdump_sha256"], listings)
