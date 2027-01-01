"""Build scratch copies of the two-tag release. Leave the checkout alone."""
from pathlib import Path
import os, subprocess as sp, sys, shutil
here = Path(__file__).resolve().parent
base = '139e39d32f452fc86df4fcc0b93f2b9b2301da32'
jcc = '-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp'
def replace(s,a,b):
    assert s.count(a)==1, a
    return s.replace(a,b)
def build(root,arm,layout):
    work=root/(arm+layout)
    work.mkdir(exist_ok=True,parents=True)
    tar=sp.check_output(['git','archive',base,'src','Cargo.toml','Cargo.lock','examples','benches','tests','rust-toolchain.toml'],cwd=here.parents[2])
    sp.run(['tar','xf','-'],input=tar,cwd=work,check=True)
    lib=work/'src/lib.rs'
    code=lib.read_text()
    env=dict(os.environ,RUSTFLAGS=jcc if layout=='J' else '', RUSTUP_TOOLCHAIN='1.99.1')
    env.pop('CARGO_ENCODED_RUSTFLAGS',None)
    env.pop('CARGO_TARGET_DIR',None)
    if arm=='meter':
        # Instrumentation only. nix exposes safe thread rusage. Lock its extra
        # dependencies separately. No change to the timed builds' manifests.
        toml=work/'Cargo.toml'
        toml.write_text(toml.read_text().replace('["cdylib", "rlib"]','["rlib"]').replace('[dependencies]', '[dependencies]\nnix = { version = "=0.30.1", features = ["resource"] }'))
        code=replace(code,'    let start = out.len();\n    if let Err(kind) = rle::unrle(inverted, out, k) {','    let start = out.len();\n    if let Err(kind) = meter::expand(inverted, out, k) {')
        code=replace(code,'    let computed = crc::crc32(&out[start..], k);','    let computed = meter::check(&out[start..], k);')
        code=replace(code,'pub fn decode(data: &[u8]) -> Result<Vec<u8>, Error> {\n    let k = Kernels::detect();\n    let mut sc = stream::Scanner::new(stream::SliceSource(data));\n    let mut out = Vec::new();','''pub fn decode(data: &[u8]) -> Result<Vec<u8>, Error> { instrument(data,Vec::new()) }
pub mod meter;
pub fn instrument(data: &[u8], mut out: Vec<u8>) -> Result<Vec<u8>, Error> {
    let k = Kernels::detect();
    let mut sc = stream::Scanner::new(stream::SliceSource(data));''')
        lib.write_text(code)
        shutil.copy(here/'meter.rs',work/'src/meter.rs')
        if (here/'meter.lock').exists(): shutil.copy(here/'meter.lock',work/'Cargo.lock')
        else: sp.run(['cargo','metadata','--offline','--format-version','1'],env=env,cwd=work,stdout=sp.DEVNULL,check=True)
    elif arm!='base':
        assert arm in ('reuse','R')
        sp.run(['git','apply',here/'reuse.patch'],cwd=work,check=True)
        if arm=='R':
            sp.run(['git','apply',here/'R.patch'],cwd=work,check=True)
    shutil.copy(here/('diagnose.rs' if arm=='meter' else 'run.rs'),work/'examples/measure.rs')
    if arm in ('reuse','R'):
        driver=work/'examples/measure.rs'
        driver.write_text(replace(driver.read_text(),'// RESEARCH','"S" | "F" => mibz2::decode_recycling(src, workers, old, mode == "F"),'))
    sp.run(['cargo','build','--release','--locked','--example','measure'],cwd=work,env=env,check=True)
    shutil.copy(work/'target/release/examples/measure',root/(arm+layout+'.bin'))
if __name__=='__main__':
    build(Path(sys.argv[1]).resolve(),*sys.argv[2:])
