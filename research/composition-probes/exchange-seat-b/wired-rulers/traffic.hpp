// Cold per-block 256 KiB, four-way, 64 B LRU. Charge only H, the flat
// queue and exact output ranges. Regions have separate tags and aligned bases.
struct Traffic { W forward_h=0,forward_q=0,reverse_h=0,reverse_out=0,out_alone=0,compulsory=0; };
static void trace(const Graph& g,const vector<Span>& single,const vector<U>& queue,Traffic& t) {
    FourWay mixed,output_only;
    vector<W> state(g.m);
    U at=0;
    auto hline=[](U x){return int(x/8);};
    constexpr int qbase=65536,obase=131072;
    for (auto s:single) {
        if (s.len) for (U x=s.x;x<s.x+s.count;++x) {
            t.forward_q+=mixed.miss(qbase+at/16);
            U y=queue[at++];
            W cursor=(W(s.len)<<32)+y;
            t.forward_h+=mixed.miss(hline(y));
            while (state[y]) {
                cursor+=state[y]; y=U(cursor);
                t.forward_h+=mixed.miss(hline(y));
            }
            state[x]=cursor-x;
            t.forward_h+=mixed.miss(hline(x));
        } else at+=s.count;
    }
    assert(at==queue.size());
    state[g.mark]=g.text.size();
    t.reverse_h+=mixed.miss(hline(g.mark));
    for (auto i=single.rbegin();i!=single.rend();++i) {
        auto s=*i;
        for (U j=s.count;j;) {
            U x=s.x+--j,offset=0;
            if (s.len) {
                t.reverse_h+=mixed.miss(hline(x));
                W stop=state[x]+x;
                t.reverse_h+=mixed.miss(hline(U(stop)));
                offset=U(state[U(stop)])-U(stop>>32);
                t.reverse_h+=mixed.miss(hline(x));
                state[x]=offset;
            }
            assert(int(offset)==g.pos[x]);
            for (int l=offset/64;l<=int(offset+g.len[x]-1)/64;++l) {
                t.reverse_out+=mixed.miss(obase+l);
                t.out_alone+=output_only.miss(l);
            }
        }
    }
    t.compulsory+=(g.text.size()+63)/64;
}
