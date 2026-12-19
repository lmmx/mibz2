"""Per-instruction Ir from a Callgrind `--dump-instr=yes` profile.

usage: cgparse.py PROFILE FUNCTION_REGEX
"""

import collections
import re
import sys


def parse(path, pat):
    """Ir per instruction address, summed over the functions whose name matches `pat`."""
    skipnext = False
    cnt = collections.Counter()
    cur = None
    last = 0
    names = {}
    for line in open(path):
        line = line.rstrip("\n")
        if line.startswith("fn="):
            m = re.match(r"fn=\((\d+)\)(?: (.*))?", line)
            if m:
                if m.group(2):
                    names[m.group(1)] = m.group(2)
                cur = names.get(m.group(1), "")
            else:
                cur = line[3:]
            continue
        if skipnext:
            skipnext = False
            # the call's own position still advances 'last'
            tok = line.split()[0]
            if tok.startswith("0x"):
                last = int(tok, 16)
            elif tok.startswith("+"):
                last += int(tok[1:])
            elif tok.startswith("-"):
                last -= int(tok[1:])
            continue
        if line.startswith("cfn="):
            m = re.match(r"cfn=\((\d+)\)(?: (.*))?", line)
            if m and m.group(2):
                names[m.group(1)] = m.group(2)
            continue
        if line.startswith(("cfi=", "cob=", "calls=", "fl=", "fi=", "fe=", "ob=")):
            if line.startswith("calls="):
                skipnext = True
            continue
        if not line or not (line[0] in "0123456789+-*x"):
            continue
        parts = line.split()
        tok = parts[0]
        if tok.startswith("0x"):
            a = int(tok, 16)
        elif tok.startswith("+"):
            a = last + int(tok[1:], 16) if tok[1:].startswith("0x") else last + int(tok[1:])
        elif tok.startswith("-"):
            a = last - int(tok[1:])
        elif tok == "*":
            a = last
        else:
            try:
                a = int(tok)
            except ValueError:
                continue
        last = a
        if cur and re.search(pat, cur) and len(parts) > 1:
            cnt[a] += int(parts[-1])
    return cnt


if __name__ == "__main__":
    c = parse(sys.argv[1], sys.argv[2])
    for a, v in sorted(c.items()):
        print(hex(a), v)
