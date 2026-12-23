"""Prepare the pinned benchmark windows in a disposable research checkout."""
import argparse
import hashlib
import shutil
import subprocess

from stage import BASE, ROOT, extract

WINDOWS = "a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a"
LOCATION = "windows/wikidata-20261019"
F = ROOT / "target/framed"
C = ROOT / "corpora"


def frames():
    work = ROOT / "target/fixtures"
    extract(WINDOWS, work, LOCATION)
    extract(BASE, work, "src", "Cargo.toml", "Cargo.lock", "examples",
            "benches", "tests", "README.md", "rust-toolchain.toml")
    source = work / "examples/windows.rs"
    if shutil.which("lbzip2") is None:
        print("lbzip2 missing, keeping libbzip2 and all Rust checks")
        text = source.read_text()
        i = text.index('        let lb = Command::new("lbzip2")')
        j = text.index("        for c in candidates()", i)
        source.write_text(text[:i] + text[j:])
    parts = sorted((work / LOCATION).glob("w??.bin"))
    assert len(parts) == 12
    subprocess.run(["cargo", "run", "--offline", "--locked", "--release", "-j1",
                    "--example", "windows", "--", F, *parts], cwd=work, check=True)


def pin(path):
    h = hashlib.sha256()
    with open(path, "rb") as file:
        for block in iter(lambda: file.read(1 << 20), b""):
            h.update(block)
    print(path.name, path.stat().st_size, h.hexdigest(), sep="\t")
    return h.hexdigest()


def collect():
    parts = [F / f"w{i:02}.blocks.bz2" for i in range(12)]
    C.mkdir(exist_ok=True)
    for name, selected in [("train", parts[:2]), ("wikidata", parts),
                           ("hold", parts[2:]), ("x4", parts * 4)]:
        target = C / f"{name}.bz2"
        encoded = b"".join(p.read_bytes() for p in selected)
        if target.exists():
            assert target.read_bytes() == encoded
        else:
            target.write_bytes(encoded)
        digest = pin(target)
        if name == "wikidata":
            assert digest == "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
        if name == "x4":
            continue
        expected = C / f"{name}.raw"
        if not expected.exists():
            with open(expected, "xb") as file:
                subprocess.run(["bzip2", "-dc", target], check=True, stdout=file)
        digest = pin(expected)
        if name == "wikidata":
            assert digest == "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf"


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--existing-frames", action="store_true")
    if not ap.parse_args().existing_frames:
        frames()
    collect()
