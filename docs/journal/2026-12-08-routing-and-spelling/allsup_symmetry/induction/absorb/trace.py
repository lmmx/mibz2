"""Observe the shipped release joins and dictionary inputs in an isolated copy."""

from hashlib import sha256
from pathlib import Path
import os, shutil, subprocess as sp, sys

here = Path(__file__).resolve().parent
sys.path.insert(0, str(here.parents[2] / "open_walk_skip/rust_lanes"))
import pinned_screen as pin


def edit(s, a, b):
    assert s.count(a) == 1, a
    return s.replace(a, b)


def observe(src, out, windows, driver):
    assert sp.check_output(["rustc", "-V"], cwd=src, text=True).strip() == pin.version
    assert (
        sha256(driver.read_bytes()).hexdigest()
        == "21219a3aa7c63e5ccfe6e199ba14ebf10122ff785525f92b28ae0046ad3df2a2"
    )
    files = pin.windows(windows)
    w = out / "build"
    w.mkdir(parents=True)
    for d in ("src", "examples", "tests", "benches"):
        shutil.copytree(src / d, w / d)
    for f in ("Cargo.lock", "Cargo.toml", "rust-toolchain.toml", "README.md"):
        shutil.copy2(src / f, w / f)
    ep = w / "src/open/endpoint.rs"
    assert (
        sha256(ep.read_bytes()).hexdigest()
        == "af11a800214aedc95892e0c90e84cdcd156dbfd1b3f3312bd31015125206bdfc"
    )
    s, tail = ep.read_text().split('#[cfg(feature = "a6b-endpoint-redesign")]\nmod redesign', 1)
    s += """
std::thread_local! { static EVENTS: std::cell::RefCell<Vec<u32>> = const { std::cell::RefCell::new(Vec::new()) }; }
fn note(v: &[u32]) { EVENTS.with(|a| a.borrow_mut().extend_from_slice(v)); }
fn finish_observation() {
    use std::io::Write;
    let mut stdout=std::io::BufWriter::new(std::io::stdout().lock());
    EVENTS.with(|a| {
        for word in a.borrow_mut().drain(..) {
            stdout.write_all(&word.to_le_bytes()).unwrap();
        }
    });
}
"""
    s = edit(
        s,
        "        stats.spirals = spirals;",
        """        stats.spirals = spirals;
        assert!(!spirals && L::STRIDE==4);
        note(&[0xfeed0071,n,stats.retained as u32,e.nodes]);""",
    )
    birth = "            let word = self.join(self.word(x), self.word(y));"
    s = edit(
        s,
        birth,
        """            let before = self.top;
            let (l,r)=(self.word(x),self.word(y));
"""
        + birth
        + """
            note(&[x,y,aw,bw,l,r,word]);
            if self.top != before {
                assert_eq!(self.top,before+RULE);
                note(&self.a[before..self.top]);
            }""",
    )
    s = edit(
        s,
        "        stats.steps = steps;",
        """        note(&[0,steps as u32]);
        stats.steps = steps;""",
    )
    root = "                let code = dictionary.code(&mut e, node_word, a as u8);"
    s = edit(
        s,
        root,
        root
        + """
                note(&[id,node_word,a as u32,width,code]);""",
    )
    s = edit(
        s,
        "        assert_eq!(id, 0);\n        cursors",
        """        assert_eq!(id, 0);
        note(&[0]);
        finish_observation();
        cursors""",
    )
    ep.write_text(s + '#[cfg(feature = "a6b-endpoint-redesign")]\nmod redesign' + tail)
    d = edit(
        driver.read_text(),
        "    let t = std::time::Instant::now();",
        """    use std::io::Write;
    let mut file=std::io::BufWriter::new(std::fs::File::create("decoded.bin").unwrap());
    let t = std::time::Instant::now();""",
    )
    d = edit(
        d,
        "            bytes += out.len();",
        """            assert_eq!(crc,b.crc);
            file.write_all(&(out.len() as u64).to_le_bytes()).unwrap();
            file.write_all(&crc.to_le_bytes()).unwrap();
            file.write_all(&out).unwrap();
            bytes += out.len();""",
    )
    (w / "examples/absorb.rs").write_text(d)
    sp.run(["cargo", "build", "--release", "--locked", "--example", "absorb"], cwd=w, check=True)
    with (out / "events.bin").open("wb") as f:
        r = sp.run(
            [w / "target/release/examples/absorb", "1", *files],
            cwd=out,
            stdout=f,
            stderr=sp.PIPE,
            check=True,
        )
    assert ("blocks 431 bytes 209700196 fold " + pin.fold) in r.stderr.decode()
    assert (
        sha256((out / "decoded.bin").read_bytes()).hexdigest()
        == "60db0e4a26c0b08973c2b9b6db38f41a274bb873c5b420564842d4844e1da075"
    )
    print(
        "Output hash and CRCs verified. Event SHA256",
        sha256((out / "events.bin").read_bytes()).hexdigest(),
    )


if __name__ == "__main__":
    assert __debug__
    for key in ("RUSTFLAGS", "CARGO_TARGET_DIR", "CARGO_ENCODED_RUSTFLAGS", "FORCED"):
        os.environ.pop(key, None)
    src, out, windows = (Path(p).resolve() for p in sys.argv[1:4])
    observe(src, out, windows, Path(sys.argv[4]).resolve() if len(sys.argv) > 4 else pin.driver)
