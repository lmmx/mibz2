# 0.5.19 candidate vs v0.5.18: the bench binary's machine code is identical except for one function

**Date:** 2026-11-28 · **Scope:** read-only explore, VM (4 vCPU, rustc 1.99.1), no timing.
**Commits:** base `v0.5.18` = `edf2ceafc292afba4312a8d38115b06cd676ba54`; candidate `00df0ba354785d6e98d492ccd14c95fe338588a6` (pinned by `release-0-5-19`).

## Why look

The §3.5 preflight (`bench/release_preflight.py`) fails the release if **any** of 16 primary cells (wikidata and text × 1/2/4/8/10/12/16/20T) has paired wall `lo95 > 1.0`. Twelve rounds on the i9 give tight intervals, so a ~1% shift fails the gate. The §3.2 CI bench (delta `2026-11-28-release-0-5-19-ci-bench`) flagged wikidata 1T at +1.8% (+0.3, +3.2). So the question is whether anything in `v0.5.18..00df0ba3` can reach the timed path at all. That path is `examples/ab`'s `mibz2` arm: `BzReader::new` at 1T and `BzReader::parallel` above it, both drained through `Read::read` with a 4 MiB buffer.

## Method

Build `ab` at both commits exactly as the preflight does (`cargo build --release --locked --example ab`, fat LTO, `codegen-units = 1`). Then:

1. `objdump -d --no-show-raw-insn`, per function, with immediates, addresses and symbolic targets normalised. Hash the instruction stream.
2. `nm -S`: each function's start-address shift between builds, mod 64.
3. `size -A`: section sizes.

## Result

- **1,614 functions in both binaries. 1,613 are instruction-identical. None was added or removed.** The one difference is `ReadSource<File>::view` (190 → 223 instructions). That is #1398's change: the first 4 MiB input chunk is now allocator-zeroed (`vec![0; CHUNK]`) instead of `resize`d. Nothing else from #1397/#1398 reaches this binary. `read_to_end`, `read_to_string`, the `fill_buf` fast path and the Python module are not called by `ab`, so they are not linked.
- **Every shared function moved by a multiple of 64 bytes** (0 or 128, all 1,600 symbols with sizes). Every hot loop keeps its cache-line, 32-byte (JCC erratum) and DSB-window alignment.
- `.text` grew 128 bytes. `.rodata` is identical in size and address. `.data*`/`.bss` moved by one 4 KiB page.

## What it predicts for the i9 preflight

The decode itself is byte-for-byte unchanged and alignment-identical on every primary cell. The only behavioural change saves one 4 MiB memset per run (~0.1–0.3 ms), plus page faults moving from the memset into `read_full`. That cannot be resolved on any wikidata or text cell. **Prediction: all 16 primary cells null.**

**If the bundle shows `lo95 > 1.0` on a primary cell, read it as machine state** (thermal, frequency, background load, run order), not as a regression in the code. Check the run's `env`/`facts` and the sibling cells before diagnosing the code. The release must not be rerun to "get a pass" (C2). The registered response to a failed gate stands, and this note is evidence for that response. It is not a waiver.

The CI +1.8% at wikidata 1T is therefore not a code effect. It is consistent with the delta's own reading: about one flag in five of its 21 cells is chance.

## Reuse

A cheap pre-screen for any i9 A/B whose arms differ only in non-hot code: if the harness binary is instruction-identical apart from named functions, and alignment-preserving, the expected effect is bounded by those functions alone. The script used (`python3 fnhash.py BASE_BIN CAND_BIN`):

```python
import sys,subprocess,re,hashlib,collections
def fns(path):
    out=subprocess.run(["objdump","-d","--no-show-raw-insn","-M","intel",path],capture_output=True,text=True).stdout
    cur=None; body=collections.defaultdict(list)
    for line in out.splitlines():
        m=re.match(r'^[0-9a-f]+ <(.+)>:$',line)
        if m: cur=m.group(1); continue
        if cur and '\t' in line:
            ins=line.split('\t',1)[1]
            ins=re.sub(r'0x[0-9a-f]+','X',ins); ins=re.sub(r'\b[0-9a-f]{5,}\b','A',ins); ins=re.sub(r'<[^>]*>','<>',ins)
            body[cur].append(ins)
    return {k:(len(v),hashlib.sha1("\n".join(v).encode()).hexdigest()[:12]) for k,v in body.items()}
a=fns(sys.argv[1]); b=fns(sys.argv[2])
same=[k for k in a if k in b and a[k]==b[k]]
diff=[k for k in a if k in b and a[k]!=b[k]]
print("common",len(set(a)&set(b)),"same",len(same),"diff",len(diff),"only_base",len(set(a)-set(b)),"only_cand",len(set(b)-set(a)))
for k in sorted(diff,key=lambda k:-a[k][0])[:60]:
    print(a[k][0],b[k][0],k[:150])
```
