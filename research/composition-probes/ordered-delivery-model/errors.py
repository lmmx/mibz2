"""Exercise failure exits separately. Compare error details and every prefix byte."""
import bz2
from pathlib import Path
import subprocess as sp

from collect import ARMS
from fixtures import sha


def main():
    builds = []
    for name in ("stock", "experiment"):
        deps = Path("work", name, "target/release/deps")
        exe = Path("work", "errors-" + name)
        cmd = ["rustc", "+1.99.1", "--edition=2021", "errors.rs", "-L", str(deps),
               "--extern", "mibz2="+str(deps / "libmibz2.rlib"), "-o", str(exe)]
        if name == "experiment":
            cmd += ["--cfg", "experiment"]
        sp.run(cmd, check=True)
        builds.append(exe)
    raw = bytes(range(251))*2300
    good = bz2.compress(raw, compresslevel=1)
    cases = {"valid":good,"empty":b"", "format":b"zip!", "short":good[:3],
             "truncated":good[:-10],"broken":good[:len(good)//2], "suffix":good+good[:16]}
    for i in (3,4,10,len(good)//2,len(good)-6):
        cases[f"flip{i}"] = good[:i]+bytes([good[i]^16])+good[i+1:]
    print("workers","case","prefix_bytes","sha256","result",sep="\t")
    for w in (2,4):
        for key,content in cases.items():
            p = Path("work/corrupt.bz2")
            p.write_bytes(content)
            def run(exe, arm):
                r = sp.run([exe,p,str(w),arm], capture_output=True, check=True,timeout=10)
                return r.stdout,r.stderr.decode().strip()
            expected = run(builds[0],"control")
            for a in ARMS:
                assert run(builds[1],a) == expected, (w,key,a)
            out,result = expected
            if key == "valid":
                assert out == raw and result == "EOF"
            print(w,key,len(out),sha(out),result,sep="\t")


if __name__ == "__main__":
    main()
