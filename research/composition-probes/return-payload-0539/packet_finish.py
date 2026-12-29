append(pkt,(d/'packet_emit.rs').read_text())
change(pkt,'fn chase<const PACK: bool>(', 'pub(super) fn chase<const PACK: bool>(')
before(tour,'    pub(crate) rank_end: usize,','    compact:bool,')
change(tour,'self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;','''self.compact=ORDERED && matches!(bits,17|18) && o.lens.len()<=4096
            && o.edges.len()>=(1<<bits) && scratch.len()>=pages*384;
        if self.compact {
            self.rank_end=pages*384;
            self.segments.clear();
            let (path,_,head,tail,used)=super::packets::chase::<true>(
                m,&mut o.edges[..1<<bits],root,bits,stop,pages,scratch,&mut self.arena)?;
            self.segments.extend(path.map(|s|(head[s],tail[s],used[s])));
        } else {
            self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;
        }''')
s=tour.read_text()
i=s.index("                let start = page_start(scratch.len(), p, U16_PAGE_BYTES);")
j=s.index("                if d - at >= TILE",i)
t='''                if self.compact {
                    let start=page_start(scratch.len(),p,384);
                    d+=super::packets::spell(scratch.get(start..start+384)?,words,dst.get_mut(d..)?,
                                                &self.slots,&self.widths,&self.long)?;
                } else {
'''+s[i:j]+'''
                }
'''
tour.write_text(s[:i]+t+s[j:])
if mode=='export':
    change(tour,'''                let start = page_start(scratch.len(), p, U16_PAGE_BYTES);
                b.extend_from_slice(&scratch[start..start + count * 2]);''','''                if self.compact {
                    let start=page_start(scratch.len(),p,384);
                    for j in 0..count {
                        let base=start+j/32*48;
                        b.push(scratch[base+j%32]);
                        b.push((scratch[base+32+j%32/2]>>(4*(j%2)))&15);
                    }
                } else {
                    let start=page_start(scratch.len(),p,U16_PAGE_BYTES);
                    b.extend_from_slice(&scratch[start..start+count*2]);
                }''')
