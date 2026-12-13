"""Local route audit. Only changes a checked private copy of each decoder."""

import bz2
import collections
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

base = Path(__file__).resolve().parent
root = Path(sys.argv[1]).resolve()
for arm, pin in zip(("take", "wake"), sys.argv[2:], strict=True):
    with tempfile.TemporaryDirectory(dir=root) as name:
        d = Path(name)
        archive = subprocess.check_output(["git", "archive", pin, "src"])
        subprocess.run(["tar", "xf", "-", "-C", d], input=archive, check=True)
        src = d / "src/parallel.rs"
        text = src.read_text()
        begin = text.index("fn scanner(")
        end = text.index("fn replay_scanner(", begin)
        head, body, tail = text[:begin], text[begin:end], text[end:]
        wait = "                st.scanner_waiting = true;"
        issue = "                let place = st.issued;"
        assert body.count(wait) == body.count(issue) == 1
        body = body.replace(wait, '                eprintln!("wait");\n' + wait)
        body = body.replace(issue, issue + """
                assert!(shared.permission_trial());
                let h = st.issued - st.taken;
                let ready = st.ready.len as u64;
                let large = (st.ready.bytes / 897_025) as u64;
                assert!(large <= ready && ready <= h && h < 16 && h-ready+large < 8);
                eprintln!("issue {place} {h} {ready} {large}");""")
        notify = "            self.scan_cv.notify_one();"
        assert head.count(notify) == int(arm == "wake")
        head = head.replace(notify, notify + '\n            eprintln!("signal");')
        src.write_text(head + body + tail)
        lib = d / "libparallel.rlib"
        subprocess.run(["rustc", "--edition=2021", "-O", "--crate-type=rlib",
                        "--crate-name=mibz2", d / "src/lib.rs", "-o", lib], check=True)
        subprocess.run(["rustc", "--edition=2021", "-O", "--extern", f"mibz2={lib}",
                        base / "reader.rs", "-o", d / "read"], check=True)
        trace = subprocess.run([d / "read", root / "wiki"], capture_output=True,
                               check=True, timeout=90)
        data = bz2.decompress(Path("corpora/wikidata.bz2").read_bytes())
        result = f"Ok({len(data)})".encode()
        assert trace.stdout == (struct.pack("<Q", len(result)) + result
                                + struct.pack("<Q", len(data)) + data)
        rows = [s.split() for s in trace.stderr.decode().splitlines()]
        events = collections.Counter(r[0] for r in rows)
        issues = [list(map(int, r[1:])) for r in rows if r[0] == "issue"]
        assert [i for i, *_ in issues] == list(range(431))
        assert events["wait"] and bool(events["signal"]) == (arm == "wake")
        print(arm, "issues", len(issues), "waits", events["wait"], "signals", events["signal"],
              "at least eight ahead before issue", sum(h >= 8 for _, h, *_ in issues),
              "max before", max(h for _, h, *_ in issues))
