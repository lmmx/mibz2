pkt=src/'open/out_tail_tour/packets.rs'
append(src/'open/out_tail_tour.rs','mod packets;')
pkt.write_text((d/'packets.rs').read_text())
if mode=='probe' and arm!='e2s':
    append(pkt,(d/'packet_bench.rs').read_text())
    before(tour,'self.record(&mut o.edges[..m]', '''if ORDERED {
        super::packets::price(o,m,root,bits,stop,pages,end);
    }''')
if arm in ('e2','e3','e2s'):
    exec((d/'overlay.py').read_text())
    exec((d/'unite.py').read_text())
    change(pkt,'fn lanes<const B: u32, const L: usize, const PACK: bool>(\n    links: &[u32],','fn lanes<const B: u32, const L: usize, const PACK: bool, const CAP: usize>(\n    m:usize, links: &[u32;CAP],')
    change(pkt,'    let m = links.len();','',2)
    change(pkt,'fn chase<const PACK: bool>(','fn chase<const PACK: bool>(m:usize,')
    change(pkt,'lanes::<$b, $l, PACK>(links, original','lanes::<$b, $l, PACK,{1<<$b}>(m, (&*links).try_into().unwrap(), original')
    if mode=='probe' and arm!='e2s':
        change(pkt,'let links = black_box(&mut o.edges[..m]);','let links=black_box(&mut o.edges[..1<<bits]);')
        change(pkt,'b.chase_pages(links, root,','b.chase_pages(&mut links[..m], root,')
        change(pkt,'::<false>(links, root,','::<false>(m,links, root,')
        change(pkt,'::<true>(links, root,','::<true>(m,links, root,')
        change(pkt,'assert_eq!(&original[..], links);','assert_eq!(&original[..], &links[..m]);')
if arm=='e2s':exec((d/'packet_finish.py').read_text())
