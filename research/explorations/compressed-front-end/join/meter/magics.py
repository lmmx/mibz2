"""The bit of every block magic of a small file. usage: magics.py FILE"""
import re
import sys

bits = "".join(f"{b:08b}" for b in open(sys.argv[1], "rb").read())
for m in re.finditer(f"(?={0x314159265359:048b})", bits):
    print(m.start())
