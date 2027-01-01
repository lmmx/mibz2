"""Observe the existing BM8 loop and seal. No candidate code or timing in this build."""
from pathlib import Path
p = Path("src/open/endpoint/out_scratch_flat.rs")
s = p.read_text()
def insert(scope, before, extra):
    global s
    i = s.index(before, s.index(scope))
    s = s[:i] + extra + "\n" + s[i:]
scope = "unsafe fn eliminate_narrow_bm8_avx2("
insert(scope, "while left != 0", """
        let mut hist = [0usize; 12]; // width class x empties
        let mut trans = [0usize; 12]; // previous width class x current
        let mut prev = 3;
        let mut tape_bytes = 0;
        let mut slow = 0;
        let mut terminal = 0;
        let mut self_close = 0;
        let mut adjacent = 0;
        let mut unchanged = 0;
        let mut both = 0;
""")
insert(scope, "if x == y {", """
            let cmp = (aw >= bw) as usize + (aw > bw) as usize;
            let empty = (wx == 0) as usize + 2 * (wy == 0) as usize;
            hist[4 * cmp + empty] += 1;
            trans[3 * prev + cmp] += 1;
            prev = cmp;
            self_close += (x == y) as usize;
            unchanged += (if aw > bw {wx == 0} else {wy == 0}) as usize;
            both += (wx == 0 && wy == 0) as usize;
            terminal += (empty != 0) as usize;
            if empty == 0 {
                slow += ((wx >> 19) > 32 || (wy >> 19) > 32) as usize;
                tape_bytes += (wx >> 19) + (wy >> 19);
            }
""")
# Observe adjacency via the existing next value instead of introducing raw accesses.
for test in ['ny', 'nx', 'ny0']:
    insert(scope, 'if '+test+' == 0 {', 'adjacent += (' + test + ' == 0) as usize;')
insert(scope, "a.set_prev(0, 0, x);", """
        eprintln!("E {:?} {:?} {:?}", hist, trans, [tape_bytes as usize,slow,terminal,self_close,adjacent,unchanged,both]);
""")
scope = "fn induced_out_scratch_flat_with<"
insert(scope, "Some(cursors)", """
        let mut count = [0usize; 10];
        let mut last = 0;
        for b in bands.iter() {
            let w = (b.end() - last) as usize;
            last = b.end();
            count[match w { 1 => 0, 2..=4 => 1, 5..=8 => 2, 9..=16 => 3, 17..=32 => 4,
             33..=64 => 5, 65..=128 => 6, _ => 7 }] += 1;
            count[8] += w;
            count[9] += (b.code() < 256) as usize;
        }
        eprintln!("S {:?} {:?}", [n as usize,ns,stats.open_nodes,removed_mass as usize,stats.steps,collect_meta as usize], count);
""")
p.write_text(s)
