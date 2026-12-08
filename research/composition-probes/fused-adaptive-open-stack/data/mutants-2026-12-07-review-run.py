import subprocess, sys, os, pathlib, time
# Independent B5 review, 7 Dec: slack mutants. Usage: run.py <probe-dir> <out.tsv> <test[,test]> BASE|k ...; slack S = 16 - k in both need and safe_m.
C = pathlib.Path(sys.argv[1]); OUT = pathlib.Path(sys.argv[2]); tests = sys.argv[3].split(',')
env = dict(os.environ,
    RUSTFLAGS='-Zsanitizer=address -C target-feature=+avx2,+bmi1,+bmi2,+lzcnt,+popcnt',
    CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS='true', CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS='true',
    CARGO_TARGET_DIR=str(C/'target/asan'), ASAN_OPTIONS='detect_leaks=0')
H = C/'src/huff_2l.rs'; old = 'let need = rem * 125 + 16;'
for k in sys.argv[4:]:
    src = H.read_text(); assert src.count(old) == 1
    if k != 'BASE':
        S = 16 - int(k)
        old2 = 'let safe_m = data_len.saturating_sub(self.r.pos.saturating_add(16)) / 125;'
        assert src.count(old2) == 1
        m = src.replace(old, f'let need = ((rem * 125) as isize + ({S})).max(0) as usize;')
        m = m.replace(old2, f'let safe_m = ((data_len as isize - self.r.pos as isize - ({S})).max(0) as usize) / 125;')
        H.write_text(m)
    t0 = time.time()
    try:
        for t in tests:
            r = subprocess.run(['cargo','+nightly','test','--release','--lib','--target','x86_64-unknown-linux-gnu','--','--exact',f'tests::{t}'],
                               cwd=C, env=env, capture_output=True, text=True, timeout=3600)
            txt = r.stdout + r.stderr
            asan = [l for l in txt.splitlines() if 'ERROR: AddressSanitizer' in l][:1]
            fails = [l for l in txt.splitlines() if l.startswith('test ') and l.endswith('FAILED')]
            line = f"slack_minus={k}\t{t}\t{'pass' if r.returncode==0 else 'KILLED'}\trc={r.returncode}\tasan={asan}\tfailed={fails}\t{time.time()-t0:.0f}s"
            print(line, flush=True); open(OUT,'a').write(line+'\n')
    finally:
        H.write_text(src)
