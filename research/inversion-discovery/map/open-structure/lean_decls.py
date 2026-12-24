"""List Lean declarations with file:line, kind, name, signature head and first docstring line."""
import re, sys, pathlib
root = pathlib.Path('/home/user/mibz2/research/lean-bwt/LeanBwt')
files = sys.argv[1:] or sorted(p.name for p in root.glob('*.lean'))
pat = re.compile(r'^(?:@\[[^\]]*\]\s*)?(?:private |protected |noncomputable |nonrec )*(theorem|lemma|def|structure|abbrev|inductive|instance)\s+([^\s:({\[]+)')
for fn in files:
    p = root / fn
    lines = p.read_text().splitlines()
    ns = []
    for i, ln in enumerate(lines):
        s = ln.strip()
        m0 = re.match(r'^namespace\s+(\S+)', s)
        if m0: ns.append(m0.group(1)); continue
        m1 = re.match(r'^end\s+(\S+)', s)
        if m1 and ns and ns[-1] == m1.group(1): ns.pop(); continue
        m = pat.match(s)
        if not m or ln.startswith(' '):
            continue
        # docstring: look back for /-- ... -/
        doc = ''
        j = i - 1
        while j >= 0 and (lines[j].strip().startswith('@[') ):
            j -= 1
        if j >= 0 and lines[j].rstrip().endswith('-/'):
            k = j
            while k >= 0 and '/--' not in lines[k]:
                k -= 1
            if k >= 0:
                doc = ' '.join(l.strip() for l in lines[k:j+1])
                doc = doc.replace('/--', '').replace('-/', '').strip()
        sig = s[:160]
        print(f"{fn}:{i+1}\t{m.group(1)}\t{'.'.join(ns)}.{m.group(2)}\t{doc[:300]}\t|| {sig}")
