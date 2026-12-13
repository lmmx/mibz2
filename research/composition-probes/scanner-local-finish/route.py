"""Check who actually decodes each block on private, instrumented builds only."""

import bz2
from collections import Counter
import os
from pathlib import Path
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory

p = Path(__file__).resolve().parent
root = Path(sys.argv[1]).resolve()


def change(text, needle, new):
    assert text.count(needle) == 1
    return text.replace(needle, new)


def instrument(path):
    s = path.read_text()
    site = """                    && shared.full(&st);
                drop(st);"""
    log = """                    && shared.full(&st);
                assert!(shared.permission_trial());
                let h = st.issued - st.taken;
                let charge = h - st.ready.len as u64 + (st.ready.bytes / 897_025) as u64;
                assert!(h <= 16);
                let cap = shared.cap.unwrap();
                let bound = h >= 16 || charge >= 8
                    || (st.ready.bytes >= cap.bytes && h >= cap.floor);
                assert_eq!(bound, shared.full(&st));
                let n = symbols.syms.len();
                eprintln!("issue {place} {n} {h} {charge} {bound} {here}");
                if place == 7 {
                    EIGHT.store(true, Ordering::Release);
                }
                drop(st);"""
    s = change(s, site, log)
    s = change(s, "fn finish_job<I:", """static EIGHT: AtomicBool = AtomicBool::new(false);
fn finish_job<I:""")
    # Synthetic cases only. The first seven workers' jobs cannot start
    # decoding before reservation eight. No wait under either state lock.
    s = change(s, "    mark!(JobGot, place);\n    if shared.stopped", """    if place < 7 && std::env::var_os("DELAY_FIRST_SEVEN").is_some() {
        while !EIGHT.load(Ordering::Acquire) {
            std::thread::yield_now();
        }
    }
    mark!(JobGot, place);
    if shared.stopped""")
    needle = "    let wake = shared.insert_locked(&mut st, place, res);"
    begin = s.index("fn finish_job<I:")
    end = s.index("fn panic_message(", begin)
    body = change(s[begin:end], needle, """    let name = std::thread::current();
    eprintln!("result {place} {} {} {}", name.name().unwrap(), res.is_ok(), Ready::size(&res));
""" + needle)
    s = s[:begin] + body + s[end:]
    path.write_text(s)


def prepare(tmp, pin):
    d = Path(tmp)
    archive = subprocess.check_output(["git", "archive", pin, "src"])
    subprocess.run(["tar", "xf", "-", "-C", d], input=archive, check=True)
    instrument(d / "src/parallel.rs")
    lib = d / "libparallel.rlib"
    subprocess.run(["rustc", "--edition=2021", "-O", "--crate-type=rlib",
                    "--crate-name=mibz2", d / "src/lib.rs", "-o", lib], check=True)
    subprocess.run(["rustc", "--edition=2021", "-O", "--extern", f"mibz2={lib}",
                    p / "reader.rs", "-o", d / "read"], check=True)
    return d / "read"


def run(exe, path, n, delayed):
    env = os.environ.copy()
    env.pop("DELAY_FIRST_SEVEN", None)
    if delayed:
        env["DELAY_FIRST_SEVEN"] = "1"
    return subprocess.run([exe, path, str(n)], env=env, capture_output=True, check=True, timeout=90)


def audit(data, arm, role):
    issued, ready = {}, {}
    for line in data.decode().splitlines():
        k, place, *rest = line.split()
        i = int(place)
        if k == "issue":
            ns, h, charge = map(int, rest[:3])
            blocked, local = (x == "true" for x in rest[3:])
            assert i == len(issued) and 1 <= h <= 16
            assert local == (arm == "here" and blocked and ns <= 1024)
            if role == "wiki":
                assert charge <= 8 and blocked == (h == 16 or charge == 8)
            issued[i] = local
        else:
            assert k == "result" and i not in ready
            thread, success, n = rest
            assert (thread == "mibz2-scan") == issued[i]
            ready[i] = success == "true", int(n)
    assert set(ready) == set(issued)
    if role == "wiki":
        assert len(ready) == 431 and all(x[0] for x in ready.values())
        assert sum(x[1] for x in ready.values()) == 209700196
        assert bool(sum(issued.values())) == (arm == "here")
        assert all(ready[i][1] <= 1183 for i in issued if issued[i])
    else:
        assert issued[7] == (arm == "here")
        assert ready[7] == ((True, 14 << 20) if role == "expanded" else (False, 0))
    return Counter(issued.values())[True]


data = bz2.decompress(Path("corpora/wikidata.bz2").read_bytes())
result = f"Ok({len(data)})".encode()
wiki = struct.pack("<Q", len(result)) + result + struct.pack("<Q", len(data)) + data
del data
for invalid in (False, True):
    eighth = bytearray(bz2.compress(b"x" * (14 << 20)))
    if invalid:
        eighth[10] ^= 1  # the block's stored CRC
    stream = bz2.compress(b"first") * 7 + eighth
    (root / ("damaged" if invalid else "expanded")).write_bytes(struct.pack("<I", len(stream)) + stream)
for arm, pin in zip(("send", "here"), sys.argv[2:], strict=True):
    with TemporaryDirectory(dir=root) as name:
        decoder = prepare(name, pin)
        for n in (6, 7, 8):
            for case in ("wiki", "expanded", "damaged"):
                path = root / case
                expected = wiki if case == "wiki" else run(root / "read-stock", path, n, False).stdout
                if case == "damaged":
                    assert expected[8:12] == b"Err(" and expected.endswith(b"first" * 7)
                if case == "expanded":
                    assert expected[8:11] == b"Ok(" and expected.endswith(b"first" * 7 + b"x" * (14 << 20))
                check = run(decoder, path, n, case != "wiki")
                assert check.stdout == expected
                count = audit(check.stderr, arm, case)
                print(arm, n, case, "local", count, flush=True)
                del check
