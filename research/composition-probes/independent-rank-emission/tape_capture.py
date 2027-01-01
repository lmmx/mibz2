"""Save inputs and postconditions around the stock narrow rank kernel, never timed."""
import json
import os
from pathlib import Path
import subprocess
import tarfile

P = Path(__file__).resolve().parent
S = Path(os.environ["S"])
out = S / "capture"
out.mkdir(exist_ok=True)
base = "139e39d32f452fc86df4fcc0b93f2b9b2301da32"
archive = subprocess.Popen(["git", "archive", base, "src", "rust-toolchain.toml"], stdout=subprocess.PIPE)
with tarfile.open(mode="r|",fileobj=archive.stdout) as tar:
    tar.extractall(out,filter="data")
assert archive.wait() == 0
target = out / "src/open/endpoint/out_scratch_flat.rs"
src = target.read_text()
def inject(before, code):
    global src
    start = src.index("fn induced_out_scratch_flat_with<")
    i = src.index(before, start)
    src = src[:i] + code + "\n" + src[i:]
inject("        stats.spirals = spirals;", """
        let before = (!spirals && L::STRIDE == 4 && L::BOTTOM == 1)
            .then(|| (remaining, e.tape.stop, e.a[..4 * e.nodes as usize].to_vec()));
""")
inject("        let live_nodes_words = L::STRIDE * e.nodes as usize;", """
        if let Some((mass, initial, start)) = before {
            use std::sync::atomic::{AtomicUsize, Ordering};
            static ID: AtomicUsize = AtomicUsize::new(0);
            assert_eq!(remaining, 0);
            let path = std::path::PathBuf::from(std::env::var_os("CAPTURE").unwrap())
                .join(ID.fetch_add(1, Ordering::Relaxed).to_string());
            let header = [n, mass, stats.retained as u32, e.nodes as u32, initial as u32,
                          e.tape.stop as u32, e.tape.limit as u32, steps as u32];
            let mut data: Vec<u8> = header.iter().chain(&start).chain(&e.a[..start.len()])
                .flat_map(|x| x.to_le_bytes()).collect();
            data.extend_from_slice(&e.tape.v[..e.tape.stop]);
            std::fs::write(path, data).unwrap();
        }
""")
target.write_text(src)
with (out/"src/lib.rs").open("a") as f:
    f.write("""
fn main() {
    use parallel::{with_general_from, with_machine, Machine};
    let args: Vec<_> = std::env::args().collect();
    let input = std::fs::read(&args[1]).unwrap();
    let decoded = with_machine(Machine::of(4, 2, 20 << 20), || {
        with_general_from(1, || decode_parallel(&input, 4))
    }).unwrap();
    assert_eq!(decoded, std::fs::read(&args[2]).unwrap());
}
""")
cfg = json.loads((P/"evidence/base-code.json").read_text())["D"]
args = ["rustc","--edition=2021","--crate-type=bin","--crate-name=mibz2",
        "-C","opt-level=1","-C","debug-assertions=no","-A","dead_code"]
for feat in cfg["features"]:
    args.extend(["--cfg",'feature="'+feat+'"'])
subprocess.run([*args,"src/lib.rs","-o","capture"], cwd=out,
               env=dict(os.environ,CARGO_MANIFEST_DIR=str(out)),check=True)
for name in ["wiki","h06"]:
    folder = S/("tape-"+name)
    folder.mkdir()
    subprocess.run(["taskset","-c","0-3", out/"capture", S/"data"/(name+".bz2"),
                    S/"data"/(name+".raw")],env=dict(os.environ,CAPTURE=str(folder)),check=True)
    print(name, len(list(folder.iterdir())), "snapshots, exact output")
