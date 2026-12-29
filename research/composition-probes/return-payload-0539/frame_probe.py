"""Serial measurement has one Buffer, returns every loan as in the pool."""
driver=(d/'serial.rs').read_text().replace('let mut ctx = Decode::new(data, &bits, 1)', '''let mut slab = frames::Slab::new(frames_for(1,bits.len()));
    let mut ctx = Decode::new(data, &bits, 1,slab.frames())''').replace('&mut buf, ctx.k)', '&mut buf, ctx.k,&ctx.shelf)').replace('assert_eq!(sum,', 'ctx.shelf.frames.dead(&mut buf.tape);\n        assert_eq!(sum,')
append(cont,driver)
append(lib,'use placed::contiguous::serial;')
before(op,'shelf.build(&mut self.open.edges);', 'crate::stamp(1);')
before(op,"// (the strips are read where the front left them)",'''crate::stamp(6);
        crate::put(9, &[n,stats.retained,stats.thick,stats.open_nodes,stats.steps,stats.bands,self.open.lens.len(),self.open.spelling.len(),bits as usize]);''')
before(op,'kernel_hit!(RankBuilt);\n        stats.bands = self.bands.len();','crate::stamp(5);')
before(flat,'let (mut remaining, mut steps) = (n - removed_mass, 0);','crate::stamp(2);')
before(flat,'let live_nodes_words = L::STRIDE * e.nodes as usize;\n        let tape = e.tape;\n        // `hdr`','crate::stamp(4); crate::put(18,&[e.tape.stop,removed_mass as usize]);')
before(tour,'record(self, &mut o.edges[..m]', 'crate::stamp(7);')
after(tour,'self.len = end;', '''crate::stamp(8);
    crate::put(20,&[self.slots.len(),self.long.len(),self.arena.next_page.len() * if self.framed {2*FRAME_CODES} else {U16_PAGE_BYTES}]);
    if crate::census() {
        let mut f=[0usize;9];
        for &edge in &o.edges[..m] {
            let c=(edge>>bits) as usize;
            let l=if self.widths[c]==super::super::LONG {super::super::long_word(&self.slots[c],&self.long).len()}else{self.widths[c] as usize};
            f[match l {0=>0,1=>1,2..=4=>2,5..=8=>3,9..=16=>4,17..=32=>5,33..=64=>6,65..=128=>7,_=>8}]+=1;
        }
        crate::put(23,&f);
    }''')
append(lib,(d/'probe.rs').read_text())
if mode=='export':
    before(op,"// (the strips are read where the front left them)", 'dump_fixture(&self.open, ranks, &lent.used[..], bits);')
    append(op,(d/'dump.rs').read_text().replace('fn dump_fixture(', 'fn dump_fixture<Q: outq::Chunks+?Sized>(').replace('out: &[u8]', 'out: &Q').replace('<CHUNK, STRIDE>', '<CHUNK, STRIDE, _>'))
    change(tour,'''p.record(links, root, bits, stop, n, pages, scratch)
        })''','''p.record(links, root, bits, stop, n, pages, scratch)
        })?;
        self.witness(&o.edges[..m], scratch, &[],root,bits);
        Some(end)''')
    change(tour,'''p.follow(links, root, bits, stop, pages, &mut { frames })
        })''','''p.follow(links, root, bits, stop, pages, &mut { &mut *frames })
        })?;
        self.witness(&o.edges[..m], &[], frames,root,bits);
        Some(end)''')
    append(tour,(d/'review_export.rs').read_text()
        .replace('scratch: &[u8],', 'scratch: &[u8], frames:&[&mut Frame],')
        .replace('else { PAGE_CODES };', 'else if self.framed {FRAME_CODES} else {PAGE_CODES};')
        .replace('w!(self.segments.len());','w!(self.segments.len() | ((self.framed as usize)<<30));')
        .replace('let start = page_start', '''if self.framed {
                    b.extend_from_slice(&frames[p as usize][..count*2]);
                } else {
                let start = page_start''')
        .replace('total += count;', '} total += count;'))
