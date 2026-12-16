// Inserted at the ordinary walk entry in the geometry build only.
// Each band contributes one physical copy, even if stock deduplicated it.
if n >= 65_536 {
    let mut previous = 0usize;
    let mut literal = 0usize;
    let mut wide = 0usize;
    let mut large = 0usize;
    let mut bytes = 0usize;
    let mut longest = 0usize;
    let mut aligned = [0usize; 4];
    let mut records = 0;
    for b in &self.bands {
        let c = b.code() as usize;
        let count = b.end() as usize - previous;
        previous = b.end() as usize;
        let l = if self.lens[c] == LONG {
            long_word(&self.inline16[c], &self.spelling).len()
        } else {
            usize::from(self.lens[c])
        };
        bytes += l * count;
        if c < 256 {
            assert_eq!(l, 1);
            literal += count;
        } else {
            records += 1;
            wide += count;
            large += usize::from(l > 64) * count;
            longest = longest.max(l);
            for (i, p) in aligned.iter_mut().enumerate() {
                let grain = 1 << i;
                *p += (2 + l).div_ceil(grain) * grain;
            }
        }
    }
    let stock = self.lens.len() * 17 + self.spelling.len();
    assert_eq!(literal + wide, m);
    eprintln!("geo\t{n}\t{m}\t{bits}\t{literal}\t{wide}\t{large}\t{bytes}\t{stock}\t{records}\t{longest}\t{}\t{}\t{}\t{}",
              aligned[0], aligned[1], aligned[2], aligned[3]);
}
