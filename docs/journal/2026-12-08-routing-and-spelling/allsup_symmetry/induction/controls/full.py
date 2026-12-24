"""Build unmodified and experimental endpoint versions, compare the same driver."""

from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import os, sys, re, shutil, subprocess as sp
from variants import changes

root = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(root.parent / "open_walk_skip/rust_lanes"))
import pinned_screen as pin


def collect(src, work, windows, driver):
    assert sp.check_output(["rustc", "-V"], cwd=src, text=True).strip() == pin.version
    assert (
        sha256(driver.read_bytes()).hexdigest()
        == "21219a3aa7c63e5ccfe6e199ba14ebf10122ff785525f92b28ae0046ad3df2a2"
    )
    files = pin.windows(windows)
    w = work / "build"
    w.mkdir(parents=True)
    for item in ("src", "examples", "tests", "benches"):
        shutil.copytree(src / item, w / item)
    for file in ("Cargo.lock", "Cargo.toml", "README.md", "rust-toolchain.toml"):
        shutil.copy2(src / file, w / file)
    shutil.copyfile(driver, w / "examples/tie_driver.rs")
    audit = (
        driver.read_text()
        .replace(
            "    let t = std::time::Instant::now();",
            """    use std::io::Write;
    let mut stdout = std::io::BufWriter::new(std::io::stdout().lock());"""
            + "\n    let t = std::time::Instant::now();",
        )
        .replace(
            "            bytes += out.len();",
            """            assert_eq!(crc,b.crc);
            stdout.write_all(&(out.len() as u64).to_le_bytes()).unwrap();
            stdout.write_all(&crc.to_le_bytes()).unwrap();
            stdout.write_all(&out).unwrap();
            bytes += out.len();""",
        )
    )
    (w / "examples/audit.rs").write_text(audit)
    ep = w / "src/open/endpoint.rs"

    def one(name, exe):
        out = work / (name + ".cg")
        args = [
            "valgrind",
            "--tool=callgrind",
            "--cache-sim=yes",
            "--D1=32768,8,64",
            "--LL=262144,4,64",
            "--dump-instr=yes",
            "--collect-jumps=yes",
            "--compress-strings=no",
            "--compress-pos=no",
            "--toggle-collect=*induced_with*",
            "--callgrind-out-file=" + str(out),
        ]
        with out.with_suffix(".log").open("w") as log:
            sp.run([*args, exe, "1", *files], stdout=log, stderr=sp.STDOUT, check=True)
        assert f"blocks 431 bytes 209700196 fold {pin.fold}" in out.with_suffix(".log").read_text()
        text = out.read_text()
        assert re.search(r"^cfn=.*induced_with.*\ncalls=233 ", text, re.M)
        print(name, re.search(r"^totals: (.*)", text, re.M)[1], flush=True)

    jobs = []
    with ThreadPoolExecutor(max_workers=2) as pool:
        for name, s in changes(ep.read_text()).items():
            if os.environ.get("ONE_ARM", name) != name:
                continue
            ep.write_text(s)
            sp.run(
                [
                    "cargo",
                    "build",
                    "--release",
                    "--locked",
                    "--example",
                    "tie_driver",
                    "--example",
                    "audit",
                ],
                cwd=w,
                check=True,
            )
            exe = work / (name + "0" * (8 - len(name)))
            shutil.copy2(w / "target/release/examples/tie_driver", exe)
            jobs.append(pool.submit(one, name, exe))
            # Verify all decoded blocks, including the 198 tiny ones, in a separate binary.
            with (work / "bytes.bin").open("wb") as f:
                sp.run([w / "target/release/examples/audit", "1", *files], stdout=f, check=True)
            assert (
                sha256((work / "bytes.bin").read_bytes()).hexdigest()
                == "60db0e4a26c0b08973c2b9b6db38f41a274bb873c5b420564842d4844e1da075"
            )
        for job in jobs:
            job.result()


if __name__ == "__main__":
    for key in ("RUSTFLAGS", "CARGO_TARGET_DIR", "CARGO_ENCODED_RUSTFLAGS", "FORCED"):
        os.environ.pop(key, None)
    src, work, windows = map(lambda arg: Path(arg).resolve(), sys.argv[1:4])
    driver = Path(sys.argv[4]).resolve() if len(sys.argv) > 4 else pin.driver
    collect(src, work, windows, driver)
