import subprocess, sys, os, pathlib, time
W = pathlib.Path(sys.argv[1]); C = W/'research/composition-probes/fused-adaptive-open-stack'
OUT = pathlib.Path(sys.argv[2])
env = dict(os.environ,
    RUSTFLAGS='-Zsanitizer=address -C target-feature=+avx2,+bmi1,+bmi2,+lzcnt,+popcnt',
    CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS='true', CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS='true',
    CARGO_TARGET_DIR=str(C/'target/asan'), ASAN_OPTIONS='detect_leaks=0')
D, H = 'src/direct_mtf.rs', 'src/huff_2l.rs'
MUTS = [
 ('BASE', None, None, None),
 ('D1 capacity guard rem+w2<=c_bytes -> true', D, 'if rem + w2 <= c_bytes && w32 < fast_rem {', 'if true && w32 < fast_rem {'),
 ('D2 epoch/orig_ptr guard w32<fast_rem -> true', D, 'if rem + w2 <= c_bytes && w32 < fast_rem {', 'if rem + w2 <= c_bytes {'),
 ('D3 thin limit total<=limit -> true', D, '''                runs_emitted += 1;
                if total <= limit as u64 {''', '''                runs_emitted += 1;
                if true {'''),
 ('D4 run span bound span>MAX_RUN_SYMS+1 -> false', D, '''                        if span > MAX_RUN_SYMS + 1 {
                            pass.direct_commit(pos, m, runs_emitted);''', '''                        if false {
                            pass.direct_commit(pos, m, runs_emitted);'''),
 ('D5 lead run bound total_lead_syms>MAX_RUN_SYMS -> false', D, '''        let total_lead_syms = dm.mtf.carry_syms + q_lead;
        if total_lead_syms > MAX_RUN_SYMS {''', '''        let total_lead_syms = dm.mtf.carry_syms + q_lead;
        if false {'''),
 ('H1 input slack need=rem*125+16 -> rem*125', H, 'let need = rem * 125 + 16;', 'let need = rem * 125;'),
 ('H2 near-EOF exit check_overran -> ignored', H, '''        if a.check_overran || b.check_overran {
            break;
        }''', '''        if false {
            break;
        }'''),
 ('H3 drain gate avail<BATCH_SYMS -> false', H, 'if avail_a < BATCH_SYMS || avail_b < BATCH_SYMS {', 'if false {'),
 ('H4 oversubscribed-code decline removed', H, '        if kraft > 1 << 20 {\n            return Err(ErrorKind::BadHuffmanCode);', '        if false {\n            return Err(ErrorKind::BadHuffmanCode);'),
]
only = sys.argv[3:] 
for name, f, old, new in MUTS:
    if only and name.split()[0] not in only: continue
    src = (C/f).read_text() if f else None
    if f:
        assert src.count(old) == 1, (name, src.count(old))
        (C/f).write_text(src.replace(old, new))
    t0 = time.time()
    r = subprocess.run(['cargo','+nightly','test','--release','--lib','--target','x86_64-unknown-linux-gnu','--',
                        '--test-threads=4','tests::'], cwd=C, env=env, capture_output=True, text=True, timeout=5400)
    if f: (C/f).write_text(src)
    txt = r.stdout + r.stderr
    asan = 'AddressSanitizer' in txt
    fails = [l for l in txt.splitlines() if l.endswith('FAILED') and l.startswith('test ')]
    panics = sorted({l.split("panicked at ")[1][:60] for l in txt.splitlines() if 'panicked at' in l})[:3]
    asan_l = [l for l in txt.splitlines() if 'ERROR: AddressSanitizer' in l][:1]
    verdict = 'pass' if r.returncode == 0 else 'KILLED'
    line = f"{name}\t{verdict}\trc={r.returncode}\tasan={asan_l}\tfailed={fails}\tpanics={panics}\t{time.time()-t0:.0f}s"
    print(line, flush=True)
    with open(OUT,'a') as fh: fh.write(line+'\n')
    if verdict=='KILLED' and not f:
        (OUT.parent/'base_fail.txt').write_text(txt[-8000:]); break
