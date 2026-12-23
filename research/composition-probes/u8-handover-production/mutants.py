import subprocess, sys, json, os
R="/home/user/mibz2"
# (id, file, function anchor, old, new, why)
M=[
("front8-andnot","src/runs.rs","unsafe fn front_avx2_u8(","let r0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, x0), v0)) as u32;","let r0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_and_si256(v1, x0), v0)) as u32;","Pass 1 run test on the first 32 lanes"),
("front8-hi-lanes","src/runs.rs","unsafe fn front_avx2_u8(","let a1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x1, v0)) as u32;","let a1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x0, v0)) as u32;","Pass 1 one-bits of the upper 32 lanes"),
("front8-eob-bit","src/runs.rs","unsafe fn front_avx2_u8(","o64 |= 1u64 << rem;","o64 |= 0u64 << rem;","implicit end-of-block bit"),
("front8-tail-lit","src/runs.rs","unsafe fn front_avx2_u8(","l64 |= ((s > 1) as u64) << t;","l64 |= ((s > 2) as u64) << t;","tail literal test"),
("front8-second","src/runs.rs","unsafe fn front_avx2_u8(","let v = second(tail, s - 33, f1, idx);","let v = second(tail, s - 32, f1, idx);","second-row index"),
("front8-slack","src/runs.rs","unsafe fn front_avx2_u8(","*lit_base.add(wi + 1) = 0;","*lit_base.add(wi + 1) = u64::MAX;","zero slack word"),
("front8-gate","src/runs.rs","fn front_compact_with_syms(","if front_fast(k) && pos256.is_empty() {","if front_fast(k) {","the AVX2 front on a block with symbol 256"),
("mtf8-second256","src/mtf.rs","unsafe fn mtf_avx2_compact(","let v = second(tail, 223, f1, idx);","let v = second(tail, 222, f1, idx);","symbol 256's list index"),
("mtf8-second","src/mtf.rs","unsafe fn mtf_avx2_compact(","let v = second(tail, nn - 32, f1, idx);","let v = second(tail, nn - 31, f1, idx);","second-row index"),
("mtf8-steps","src/mtf.rs","unsafe fn mtf_avx2_compact(","if nn < 32 {","if nn < 31 {","STEPS/second boundary"),
("mtf8-order","src/mtf.rs","unsafe fn mtf_avx2_compact(","if pi >= bytes.len() || pi < cur {","if pi > bytes.len() || pi < cur {","pos256 range check"),
("mtf8-runwide","src/mtf.rs","unsafe fn mtf_avx2_compact(","if run <= 64 && n + 64 <= max {\n                    let v","if run <= 65 && n + 64 <= max {\n                    let v","wide run store guard"),
("mtf8-tooLong","src/mtf.rs","unsafe fn mtf_avx2_compact(","if n + run as usize > max {\n                    ll.set_len(n);","if n + run as usize > max + 1 {\n                    ll.set_len(n);","run length bound"),
("sink-pos","src/block.rs","impl SymSink for SymBuf","let at = base + p as usize;","let at = base + p as usize + 1;","scanner's 256 placement"),
("fold8-tail","src/runs/fold.rs","unsafe fn build_bitmaps_avx2_u8(","o64 |= 1u64 << rem;","o64 |= 0u64 << rem;","fold implicit end bit"),
("fold8-scalar256","src/runs/fold.rs","fn front_scalar_compact_u8","255\n        } else {","254\n        } else {","fold scalar symbol 256"),
]
def run(cmd):
    return subprocess.run(cmd,cwd=R,shell=True,capture_output=True,text=True)
res=[]
only=sys.argv[1:]
for mid,f,anchor,old,new,why in M:
    if only and mid not in only: continue
    p=os.path.join(R,f); s=open(p).read()
    a=s.index(anchor); i=s.index(old,a)
    m=s[:i]+new+s[i+len(old):]
    open(p,"w").write(m)
    try:
        feats="--features mtf-fold " if f.endswith("fold.rs") else ""
        r=run(f"timeout 900 cargo test --release {feats}--lib -- compact runs:: mtf:: block:: fold 2>&1 | tail -40")
        out=r.stdout
        caught = ("FAILED" in out) or ("panicked" in out) or ("error[" in out)
        res.append((mid,why,"caught" if caught else "SURVIVED"))
        print(mid, "caught" if caught else "SURVIVED", flush=True)
    finally:
        open(p,"w").write(s)
json.dump(res,open("/tmp/claude-0/s/982369227452/scratchpad/mut/results.json","w"),indent=1)
