import sys, re
from pathlib import Path
wt = Path(sys.argv[1])
here = Path(__file__).parent
(wt/'src/probe.rs').write_text((here/'probe.rs').read_text())
(wt/'examples/probe.rs').write_text((here/'probe_main.rs').read_text())
lib = wt/'src/lib.rs'; t = lib.read_text()
assert t.count('\npub mod ') >= 1
t = t.replace('\npub mod ', '\n#[doc(hidden)]\npub mod probe;\npub mod ', 1); lib.write_text(t)
f = wt/'src/open/endpoint/out_scratch_flat.rs'; s = f.read_text()
def once(old, new):
    global s
    assert s.count(old) == 1, (old, s.count(old))
    s = s.replace(old, new, 1)
# whole function + construction start: at `let mut e = FlatSliceElim::<L> {` (line ~431)
once('        let mut e = FlatSliceElim::<L> {', '        let __t_c0 = crate::probe::now();\n        let mut e = FlatSliceElim::<L> {')
once('''        stats.open_nodes = e.nodes as usize - 1;
        for side in 0..2 {
            e.close(side, terminals[side], order[side]);
        }
        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if spirals {''', '''        stats.open_nodes = e.nodes as usize - 1;
        for side in 0..2 {
            e.close(side, terminals[side], order[side]);
        }
        let __t_c1 = crate::probe::now();
        crate::probe::add(0, __t_c1 - __t_c0);
        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if spirals {''')
s2 = s
for old in ['            e.eliminate::<false>(&mut remaining, &mut steps);\n        }\n        stats.steps = steps;',
            '            e.eliminate_plain(&mut remaining, &mut steps);\n        }\n        stats.steps = steps;']:
    if s.count(old) == 1:
        s = s.replace(old, old.replace('        stats.steps = steps;', '        let __t_e1 = crate::probe::now();\n        crate::probe::add(1, __t_e1 - __t_c1);\n        crate::probe::add(2, steps as u64);\n        crate::probe::add(4, 1);\n        stats.steps = steps;'), 1)
assert s != s2
f.write_text(s)
print('patched', wt)
