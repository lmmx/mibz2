"""Aggregate gdb memset breakpoint logs (SIZE line + backtrace) by first src/ frame."""
import sys, re, collections
t = collections.Counter(); n = collections.Counter(); size = None; done = True
for line in open(sys.argv[1]):
    if line.startswith("SIZE"):
        size = int(line.split()[1]); done = False
    elif line.startswith("#") and not done:
        m = re.search(r"(\S+) \(.*\) at (src/\S+)", line)
        if m:
            k = m.group(2); t[k] += size; n[k] += 1; done = True
for k, v in t.most_common():
    print(f"{n[k]}\t{v}\t{k}")
