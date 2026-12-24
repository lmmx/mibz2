import re, sys, textwrap
src, dst, width = sys.argv[1], sys.argv[2], int(sys.argv[3])
out = []
for line in open(src).read().split('\n'):
    if line.startswith('#'):
        out.append(line); continue
    if not line.strip():
        if out and out[-1].startswith('#'):
            continue
        out.append(line); continue
    m = re.match(r'^(\s*)(- |\d+\. )?', line)
    lead = m.group(1) + (m.group(2) or '')
    ind = ' ' * len(lead)
    body = line[len(lead):]
    out += textwrap.wrap(body, width=width, initial_indent=lead, subsequent_indent=ind,
                         break_long_words=False, break_on_hyphens=False)
open(dst, 'w').write('\n'.join(out).rstrip('\n') + '\n')
print(len(out))
