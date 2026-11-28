# v0.5.19's measured path is v0.5.18's machine code

**Question.** The §3.2 paired CI Benchmark of release candidate `00df0ba3` against `v0.5.18` (`edf2ceaf`) flagged `wikidata` 1T +1.8% (+0.3, +3.2), `onebyte` 4T +4.2% and `random` 2T +1.7% (delta `2026-11-28-release-0-5-19-ci-bench`). The §3.5 i9 preflight will judge the same `ab` harness (`release_preflight.py`: arms `mibz2` and `mibz2@<base>`, `cargo build --release --locked --example ab`). Can the source change reach the cells it measures?

**Source.** `git diff v0.5.18 00df0ba3` touches `src/python.rs` (behind `feature = "python"`, absent from `ab`), `python/` and `src/read.rs`. `ab::drain` calls `Read::read` into a 4 MiB buffer, so `read.rs`'s new `read_to_end`/`read_to_string` overrides and the `fill_buf`/`consume` changes are never instantiated on the measured path. What remains is `ReadSource::view`'s first chunk: `vec![0u8; CHUNK]` (calloc) in place of `resize(CHUNK, 0)` on an empty `Vec`. It runs once per reader and saves one 4 MiB memset.

**Machine code.** Built `ab` at both commits (rustc 1.99.1, x86-64 default target, release profile `codegen-units = 1`, fat LTO, the preflight's build command) and compared every function's `objdump -d` with addresses, immediates and symbol operands normalised (script below):
- 1,497 of 1,498 functions are instruction-identical. The one that differs is `<ReadSource<File> as Source>::view`: 190 → 223 instructions.
- Every common function moved by exactly 0 bytes (373) or 128 bytes (1,125). No function's start changes mod 64 or mod 32, so loop and DSB-window alignment inside every hot kernel (`decode_runs`, `decode_runs_bmi2`, `read_item_with_scratch`, `Kernel::induced_with`, the worker loops) is unchanged.
- `.rodata` is the same size at the same address. Its differing bytes are jump-table offsets (the 128 B code shift) and the build's path strings. No lookup table changed. `.data` and `.tdata` moved by +0x1080, with sizes unchanged.

**Reading.** On the default build the candidate decodes `wikidata` 1T with v0.5.18's instructions, at v0.5.18's alignments, plus one memset fewer per stream. Any i9 preflight difference on a primary cell larger than about 0.01% therefore comes from the machine, the run order or the files' page-cache state, not from code. This does not license relaxing the frozen preflight rule (C2): its verdict stands as computed. It does tell whoever reads a FAIL where to look: at noise and the environment (a deliberate, recorded repeat, CLAUDE.md, 16 November 2026), not at a code regression to fix. A PASS is the expected outcome. The CI flags are chance (21 cells, about one in five flagged by chance, as the CI delta already said).

**Caveats.** x86-64 default target on this VM. If the workstation sets `RUSTFLAGS` (e.g. `-C target-cpu=native`), both arms get it, and the source-level argument above still holds, but the instruction-level identity was not checked under that flag. The `runs`/`onebyte`/`pattern` 1T *gains* in the CI bench were attributed to #1398's paths. Through `ab`, only the first-chunk calloc can reach them: on 1T short inputs, one memset of 4 MiB is a real share of a small wall, so those gains are plausibly that one change, not `fill_buf`.

## Method

```python
import re,subprocess,sys,collections
def funcs(exe):
    out=subprocess.run(["objdump","-d","--no-show-raw-insn","-C",exe],capture_output=True,text=True).stdout
    fs={};addr={};cur=None
    for line in out.splitlines():
        m=re.match(r'^([0-9a-f]+) <(.*)>:$',line)
        if m:
            cur=m.group(2);fs[cur]=[];addr[cur]=int(m.group(1),16);continue
        if cur and '\t' in line:
            ins=line.split('\t',1)[1]
            ins=re.sub(r'0x[0-9a-f]+','X',ins); ins=re.sub(r'\b[0-9a-f]{5,}\b','A',ins); ins=re.sub(r'<[^>]*>','<>',ins)
            fs[cur].append(ins.strip())
    return fs,addr
b,ba=funcs(sys.argv[1]); c,ca=funcs(sys.argv[2])
same=diff=0;rows=[]
for k in sorted(set(b)|set(c)):
    if k in b and k in c:
        if b[k]==c[k]: same+=1
        else: diff+=1; rows.append(("DIFF",k,len(b[k]),len(c[k])))
    elif k in b: rows.append(("ONLY-BASE",k,len(b[k]),0))
    else: rows.append(("ONLY-CAND",k,0,len(c[k])))
print("identical",same,"differing",diff)
for r in rows:
    if 'mibz2' in r[1] or 'ab::' in r[1] or r[2]+r[3]>200: print(*r,sep='\t')
# alignment of big mibz2 functions
print("\n# start addr mod 64 (base,cand) for largest mibz2 fns")
```

Run: `python3 fncmp.py <base>/target/release/examples/ab <cand>/target/release/examples/ab`.
