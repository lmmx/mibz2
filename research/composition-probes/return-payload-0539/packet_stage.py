pkt=src/'open/out_tail_tour/packets.rs'
append(src/'open/out_tail_tour.rs','mod packets;')
pkt.write_text((d/'packets.rs').read_text())
if mode=='probe':
    append(pkt,(d/'packet_bench.rs').read_text())
    before(tour,'self.record(&mut o.edges[..m]', '''if ORDERED {
        super::packets::price(o,m,root,bits,stop,pages,end);
    }''')
