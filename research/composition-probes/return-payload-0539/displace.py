"""Build the matched third variant from the initial frozen replay."""
from pathlib import Path
import sys
d=Path(__file__).parent
w=Path(sys.argv[1])
s=(d/'incoming.rs').read_text()
def change(before,after):
    global s
    assert s.count(before)==1,before
    s=s.replace(before,after)
change('if x + w > self.end[a] {','if x + w > self.end[a] || (G==3 && i>x+32768) {')
change('x = self.fresh::<G>(a, i, base);','''x = self.fresh::<G>(a, i, base);
                // A slot starts no further behind i than zero (capacity).
                // The positive displacement can only decrease inside it.
                if G==3 && x>=i+32768 { self.m=0;return; }''')
change('if G == 1 {\n                let values:', '''if G==3 {
                self.lo[i..i+16].copy_from_slice(&[x.wrapping_sub(i) as u16;16]);
            } else if G == 1 {
                let values:''')
change('if G == 1 {\n            self.wide[i]', '''if G==3 {
            i.wrapping_add_signed(self.lo[i] as i16 as isize)
        } else if G == 1 {
            self.wide[i]''')
change('} else if G == 1 {\n                        for (d, &v)', '''} else if G==3 {
                        let delta=tag+(at as u32);
                        for (j,(d,&v)) in self.links[x..x+n].iter_mut().zip(&self.lo[at..at+n]).enumerate() {
                            *d=(delta+j as u32).wrapping_add_signed(v as i16 as i32);
                        }
                    } else if G == 1 {
                        for (d, &v)''')
change('kernel!(front1, link1, 1);\nkernel!(front2, link2, 2);','kernel!(front3, link3, 3);')
change('for j in 0..3 {\n                let k = (j + i + r) % 3;\n                let g = if r % 2 == 0 { k } else { 2 - k };','for j in 0..2 {\n                let g=3*((j+i+r)%2);')
change('1 => (front1, link1),\n                    _ => (front2, link2),','_ => (front3, link3),')
change('let u = Instant::now();','''let refused=pool.m==0;
                if refused {front0(&mut pool,&ev);}
                let u = Instant::now();''')
change('let key = link(black_box(&mut pool), black_box(b));','let key = (if refused {link0} else {link})(black_box(&mut pool),black_box(b));')
change('match g {\n                    0 => pool.verify','match if refused {0} else {g} {\n                    0 => pool.verify')
change('1 => pool.verify::<1>(b, key),\n                    _ => pool.verify::<2>(b, key),','_ => pool.verify::<3>(b,key),')
change('pool.cut.len() - 1,','if refused {0} else {pool.cut.len()-1},')
(w/'displace.rs').write_text(s.replace('"fixture.rs"','"'+str((d/'fixture.rs').resolve())+'"'))
