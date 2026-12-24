"""Cut CORPUS at the decoded block sizes in SIZES, each piece its own bzip2 -9 stream. usage: make_lbzcut.py CORPUS SIZES OUT"""

import subprocess, sys

data = open(sys.argv[1], "rb").read()
i = 0
with open(sys.argv[3], "wb") as o:
    for l in open(sys.argv[2]):
        n = int(l)
        o.write(
            subprocess.run(
                ["bzip2", "-9c"], input=data[i : i + n], capture_output=True, check=True
            ).stdout
        )
        i += n
assert i == len(data)
