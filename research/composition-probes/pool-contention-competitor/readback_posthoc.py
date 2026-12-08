"""Post-hoc reading of the pool-contention-competitor score.json (leads, not verdicts).

Usage: python3 -I readback_posthoc.py RUN_DIR/score.json
Core-ms are cycles at 4.905 GHz, the counters run's uncounted effective clock.
"""
import json,sys
s=json.load(open(sys.argv[1]))["summary"]
G=4.905e9
c=s["cells"]; m=s["medians"]
arms=["PW9Ca0nL","PW9Ca0nL+cap","PW9Ca0nL+read","PW9Ca0nL+write","PCa0nL"]
for a in arms:
    h=c[a+":H1"]; w=h["median_wall_s"]; r=h["median_imc_read_bytes"]; wr=h["median_imc_write_bytes"]
    print(a, f"wall {w*1e3:.1f} ms; imc r {r/1e9:.3f} w {wr/1e9:.3f} GB; rate r {r/w/1e9:.1f} w {wr/w/1e9:.1f} tot {(r+wr)/w/1e9:.1f} GB/s; dram-stall {m[a]['invert_dram_stall_cycles']/G*1e3:.1f} core-ms; active {m[a]['active_decoders']:.2f}")
E=s["default_excess"]["diff"]; print("E core-ms", [round(x/G*1e3,1) for x in E])
dm=s["default_mechanism"]; base=dm["offcore_l3_miss_demand_rd"][1]
print("default demand miss KB/block +%.1f, stall per extra KB %.2f M"%( (dm['offcore_l3_miss_demand_rd'][0]-base)/1e3, E[0]/1e6/((dm['offcore_l3_miss_demand_rd'][0]-base)/1e3)))
for k,v in s["classes"].items():
    d=(v["invert_offcore_l3_miss_demand_rd_per_block"][0]-base)/1e3
    print(k, "core-ms",[round(x/G*1e3,1) for x in v["dram_stall_diff"]], "share %.3f"%v["share_of_default"], "demand +%.1f KB/block"%d, "stall/KB %.2f M"%(v["dram_stall_diff"][0]/1e6/d), "pf", [round(x,3) for x in v["invert_l2_pf_miss_per_block"][2]])
bw=c["PW9Ca0nL:H1"]["median_imc_write_bytes"]; dw=c["PCa0nL:H1"]["median_imc_write_bytes"]
for a in arms[1:4]:
    print(a,"write excess share of default's %.2f"%((c[a+":H1"]["median_imc_write_bytes"]-bw)/(dw-bw)))
