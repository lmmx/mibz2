#!/usr/bin/env python3
"""Instrument the frozen source without changing its skip decisions."""
import argparse
import hashlib
from pathlib import Path
import subprocess

PIN = "4bdc83fcd77be130e06ac7697fcd1c28f59d10ee"
SOURCE = "docs/journal/2026-12-08-routing-and-spelling/open_walk_skip/retained_skip_gap.cpp"
INCLUDE = "docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar"


def build(root, out):
    raw = subprocess.check_output(["git", "show", f"{PIN}:{SOURCE}"], cwd=root)
    src = raw.decode()
    marker = "long long jumpHist[6]={0}; long long gapHist[6]={0};"
    assert src.count(marker) == 1
    src = src.replace(marker, marker + "\n  long long individual[6]={0}, disagree=0, crossings=0, audited=0;\n")
    marker = "x=(int)v[2]; haveRun=false;"
    assert src.count(marker) == 1
    src = src.replace(marker, r"""
          { int u=x; long long first=vt[x-1];
            for(long long j=0;j<v[3];++j){
              if(u<=0 || vt[u-1]<0 || vt[u-1]!=first+j){
                fprintf(stderr,"source-clock identity failed\n"); return 2;
              }
              long long g=tick-vt[u-1], old=tick-first;
              if(g>old || g<=0){ fprintf(stderr,"age bound failed\n"); return 3; }
              int b=g<256?0:g<4096?1:g<16384?2:g<65536?3:g<262144?4:5;
              individual[b]++; audited++; disagree+=(g!=old);
              crossings+=(old>=4096 && g<4096); u=succ[u];
            }
          }
          """ + marker)
    marker = '  const char* nm[]='
    assert src.count(marker) == 1
    src = src.replace(marker, r"""
  printf("AUDIT anchors=%d audited=%lld different_age=%lld far_to_near=%lld\n", ANCH,audited,disagree,crossings);
  printf("ORIGINAL_COUNTS"); for(int i=0;i<6;i++) printf(" %lld",gapHist[i]); printf("\n");
  printf("INDIVIDUAL_COUNTS"); for(int i=0;i<6;i++) printf(" %lld",individual[i]); printf("\n");
""" + marker)
    out.mkdir(parents=True, exist_ok=True)
    generated = out / "instrumented.cpp"
    generated.write_text(src)
    exe = out / "audit"
    subprocess.run(["g++", "-O2", "-std=c++17", "-I" + str(root / INCLUDE), str(generated), "-o", str(exe)], check=True)
    print("source_sha256", hashlib.sha256(raw).hexdigest(), flush=True)
    return exe


def witnesses():
    # At jump time 4096, the first source's age is far, the next is near.
    assert [4096 - t for t in [0, 1]] == [4096, 4095]
    # A 64B-aligned u32 table: adjacent rows 15 and 16 span different lines.
    assert (4 * 15) // 64 != (4 * 16) // 64
    # Repeated visits do not introduce new distinct lines.
    stream = [rank // 16 for rank in range(5000)]
    assert len(stream) >= 4096 and len(set(stream)) == 313
    # A new physical core has no private-cache history from another core.
    histories = {0: {7}, 1: set()}
    assert 7 in histories[0] and 7 not in histories[1]
    print("WITNESSES source-age-threshold packed-boundary repeated-line private-core PASS", flush=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("windows", nargs="*", type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[3]
    witnesses()
    if args.windows:
        exe = build(root, root / "target/open-skip-gap-audit")
        for anchors in [1, 16]:
            subprocess.run([str(exe), "16", str(anchors), *map(str, args.windows)], check=True)


if __name__ == "__main__":
    main()
