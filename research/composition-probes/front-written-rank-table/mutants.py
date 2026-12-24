import subprocess,sys,shutil,os
src='/tmp/w/mutrepo'
M=[('src/runs.rs','rank + total as u32;','rank + total as u32 + 1;'),
('src/runs.rs','if lits < need {','if lits <= need {'),
('src/runs.rs','pos as u64 + total > b.max_len as u64)','false)'),
('src/runs.rs','if TABLE && pos > b.max_len {','if TABLE && pos > b.max_len + 1 {'),
('src/runs.rs','            while w < total {','            while w + 8 < total {'),
('src/runs.rs','_mm256_storeu_si256(table.add(pos + 8) as *mut __m256i, v);','if total > 17 { _mm256_storeu_si256(table.add(pos + 8) as *mut __m256i, v); }'),
('src/bwt.rs','(q >> 8) + base[(q & 255) as usize]','(q >> 8) + base[(q & 127) as usize]'),
('src/bwt.rs','        *b = sum;\n        sum += c;','        sum += c;\n        *b = sum;'),
('src/open.rs','b.syms.bytes.len() < need','b.syms.bytes.len() > need'),
('src/bwt.rs','if (b.orig_ptr as usize) < n {','if (b.orig_ptr as usize) <= n {'),
('src/runs.rs','if TABLE && pos > b.max_len {','if TABLE && pos == usize::MAX {'),
('src/bwt.rs','let need = need.max(MIN_SEGMENTED);','let need = need.min(MIN_SEGMENTED);')]
env=dict(os.environ,CARGO_TARGET_DIR='/tmp/w/tmut',CARGO_PROFILE_RELEASE_LTO='off',CARGO_PROFILE_RELEASE_CODEGEN_UNITS='16',CARGO_PROFILE_RELEASE_DEBUG='0')
def go(name):
    b=subprocess.run(['cargo','test','--release','--lib','--no-run'],cwd=src,env=env,capture_output=True,text=True)
    if b.returncode: return 'BUILD FAILED '+b.stderr[-300:]
    t=[l.split('(')[1].rstrip(')') for l in b.stderr.splitlines() if 'Executable' in l][0]
    for f in ['miri_runs_front','dense_blocks','miri_runs_synthetic']:
        try: r=subprocess.run([t if t[0]=='/' else src+'/'+t,f],cwd=src,capture_output=True,text=True,timeout=150)
        except subprocess.TimeoutExpired: return 'killed by timeout in '+f
        if r.returncode: return 'killed by '+f+(' (signal)' if r.returncode<0 else '')
    return 'SURVIVED'
print('unmutated',go('')) if sys.argv[1]=='0' else None
for i in map(int,sys.argv[1:]):
    f,a,b=M[i]; p=src+'/'+f; s=open(p).read()
    if s.count(a)!=1: print(i,'TARGET x',s.count(a),a); continue
    open(p,'w').write(s.replace(a,b)); print(i,repr(a[:60]),'->',repr(b[:50]),go(i),flush=True); open(p,'w').write(s)
