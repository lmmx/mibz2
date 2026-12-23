import sys, re, collections
# sum call costs (Ir) into a target function, by calling function, from a callgrind out file
path, target = sys.argv[1], sys.argv[2]
names = {}
def name(kind, s):
    m = re.match(r'\((\d+)\)(?: (.*))?', s)
    if not m: return s
    i, n = m.group(1), m.group(2)
    if n: names[(kind, i)] = n
    return names.get((kind, i), i)
fn = cfn = None; incall = False
agg = collections.Counter(); calls = collections.Counter()
for line in open(path, errors='replace'):
    line = line.rstrip('\n')
    if line.startswith('fn='): fn = name('fn', line[3:]); continue
    if line.startswith('cfn='): cfn = name('fn', line[4:]); continue
    if line.startswith('calls='):
        incall = True; ncalls = int(line[6:].split()[0]); continue
    if incall:
        incall = False
        parts = line.split()
        if cfn and target in cfn and len(parts) >= 2:
            agg[fn] += int(parts[1]); calls[fn] += ncalls
for f, c in agg.most_common(15):
    print(f"{c:>14,} {calls[f]:>7} {f[:150]}")
