"""Matched live-link diagnostics. No shadow instrumentation enters the paid comparison."""
import argparse
import hashlib
import os
import random
import subprocess
import sys

from stage import OUT, P, ROOT, replace, stage

FOLDER = OUT / "shadow"
ARMS = ["stock", "pq", "nib", "pairs"]
BIN = FOLDER / "target/release/shadow"
TIMER = """
struct Tick(std::time::Duration);
impl Tick {
    fn now() -> Self {
        let t = rustix::time::clock_gettime(rustix::time::ClockId::ThreadCPUTime);
        Self(std::time::Duration::new(t.tv_sec as u64, t.tv_nsec as u32))
    }
    fn elapsed(&self) -> std::time::Duration {
        Tick::now().0 - self.0
    }
}
"""


def build():
    stage("shadow", "stock", "direct", "route")
    source = FOLDER / "src"
    op = source / "open.rs"
    code = op.read_text()
    dispatch = ""
    for arm in ARMS:
        clone = stage("template-" + arm, arm, "direct", "meter")
        page = "packed_quantum_v4" if arm == "pq" else "out_tail_tour"
        raw = (clone / f"src/open/{page}.rs").read_text()
        raw = replace(raw, "std::time::Instant::now()", "super::Tick::now()")
        raw = replace(raw, 'eprintln!("meter', f'eprintln!("stage\\t{arm}')
        (source / f"open/check_{arm}.rs").write_text(raw)
        code += f"\nmod check_{arm};\n"
        which = "PackedQuantumV4Arena" if arm == "pq" else "Arena"
        generics = "::<true, true>" if arm == "pq" else ""
        dispatch += f'''
                "{arm}" => check_{arm}::{which}::default().try_walk{generics}(
                    &mut links, eligible, mark, bits, &self.inline16, &self.lens,
                    &self.spelling, n, &mut result,
                ),'''
    code += TIMER
    code = replace(code, "        if self.tour.try_walk(", """
        let mut replays = Vec::new();
        let eligible = self.predecessor.is_none() && self.extra.is_empty();
        for arm in std::env::var("ORDER").unwrap().split(',') {
            let mut links = self.edges[..m].to_vec();
            let mut result = vec![0u8; n + 32];
            let took = match arm {""" + dispatch + """
                _ => unreachable!(),
            };
            assert!(took, "declined {arm} {m}");
            replays.push(result);
        }
        if self.tour.try_walk(""")
    code = replace(code, '            eprintln!("tour',
                   '            for prior in replays {assert!(prior == *out);}\n'
                   '            eprintln!("tour')
    op.write_text(code)
    entry = (P / "decode.rs").read_text()
    entry = replace(entry, "fn main()", "pub(super) fn run()").replace("mibz2::", "crate::")
    (source / "entry.rs").write_text(entry)
    lib = source / "lib.rs"
    (source / "main.rs").write_text(lib.read_text() + "\nmod entry;\nfn main() { entry::run(); }\n")
    (FOLDER / "Cargo.toml").write_text("""
[package]
name = "shadow"
version = "0.1.0"
edition = "2021"
autolib = false

[features]
default = ["out-scratch-flat"]
out-scratch-flat = []

[dependencies]
rustix = { version = "=1.1.6", features = ["time"] }

[profile.release]
opt-level = 3
codegen-units = 1
lto = "fat"
debug = "line-tables-only"
""")
    subprocess.run(["cargo", "build", "-j1", "--release", "--offline"], cwd=FOLDER,
                   env={**os.environ, "RUSTFLAGS": "-Aunused -Aunexpected_cfgs"}, check=True)
    print(hashlib.sha256(BIN.read_bytes()).hexdigest())


def run():
    print("rep\tblock\torder\tarm\tsteps\tpages\ttape\tphase1\tphase2")
    order = ARMS[:]
    rng = random.Random(4443)
    for rep in range(1, 9):
        if rep & 1:
            rng.shuffle(order)
        else:
            order.reverse()
        result = subprocess.run([BIN, ROOT / "corpora/train.bz2", "1", ROOT / "corpora/train.raw"],
                                env={**os.environ, "ORDER": ",".join(order)}, capture_output=True,
                                encoding="utf8")
        if result.returncode:
            print(result.stderr[-512:], file=sys.stderr)
            result.check_returncode()
        assert result.stdout.startswith("ok\t")
        b = 0
        pos = 0
        placed = False
        for line in result.stderr.splitlines():
            f = line.split("\t")
            if f[0] == "stage":
                assert f[1] == order[pos]
                pos += 1
                print(rep, b, pos, *f[1:], sep="\t")
            elif f[0] == "tour":
                assert pos == len(order)
                b += 1
                pos = 0
            elif f[0] == "placed":
                placed = f[1:] == ["1", "33300030"]
            else:
                raise ValueError(line)
        assert b == 37 and placed
        print(f"matched rep {rep}", file=sys.stderr)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--run", action="store_true")
    args = parser.parse_args()
    if args.run:
        run()
    else:
        build()
