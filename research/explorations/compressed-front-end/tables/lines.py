"""usage: lines.py TRACE : code bytes and 64-byte lines a trace's distinct instructions touch (the model does not price
instruction fetch, and a builder runs once a block with cold code)"""
import re
import subprocess
import sys

sim = __file__.rsplit("/", 1)[0] + "/../../../../target/cfe-sim/release/sim"
out = subprocess.run([sim, sys.argv[1], "annotate=1"], capture_output=True, text=True, check=True).stdout
at = [int(x, 16) for x in re.findall(r"^ *([0-9a-f]+) +\d+ +[\d.]+ +\d+ [| ]  ", out, re.M)]
print(len(at), "instructions,", len({a >> 6 for a in at}), "lines of 64 bytes")
