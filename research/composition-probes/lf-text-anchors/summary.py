"""Compare matched structural counts. Durations are unpaired diagnostics."""
import sys
from price import read
for name in sys.argv[1:]:
    a,b=read(name),read("b-"+name)
    build=a[1]["base_ns"]+a[2]["layer_ns"]
    print(name,"T K/n distinct/n seeds/n A_build B_build B_indices B_emit B_RLE B_CRC B_total")
    for t,v in sorted(b.items()):
        assert all(a[t][key]==v[key] for key in ("n","m","labelled","bytes"))
        build+=a[t]["layer_ns"]
        n=v["n"]
        paid=[v["base_ns"]+v["layer_ns"],v["query_ns"],v["emit_ns"],v["settle_ns"],v["crc_ns"]]
        print(t,*(f"{x/n:.4f}" for x in (v["labelled"],v["used"],v["seeds"],build+a[t]["dir_ns"],*paid,sum(paid))))
