// Same per-block aligned mixed cache as the wide replay; include all
// auxiliary reads, writes and final clearing in the compact table's region.
struct SmallTraffic { W f=0,q=0,r=0,out=0,extra_f_reads=0,extra_r_reads=0,clears=0; };
static void compact_trace(const Graph& g,const vector<Span>& spans,const vector<U>& queue,SmallTraffic& t) {
    FourWay cache;
    vector<Cell> H(coord_limit);
    U used=g.m,at=0;
    for (auto s:spans) {
        if (s.len) for (U x=s.x;x<s.x+s.count;++x) {
            t.q+=cache.miss(65536+at/16);
            U y=queue[at++],here=x;
            W cursor=(W(s.len)<<cbits)+y;
            t.f+=cache.miss(y/16);
            while (H[y]>0) {
                cursor+=U(H[y]); y=U(cursor)&target_mask;
                t.f+=cache.miss(y/16);
                t.extra_f_reads+=y>=U(g.m);
            }
            U d=cursor>>cbits;
            while (d>part) {
                assert(used<coord_limit);
                H[here]=Cell((part<<cbits)+used-here);
                t.f+=cache.miss(here/16);
                here=used++; d-=part;
            }
            H[here]=Cell((d<<cbits)+y-here);
            t.f+=cache.miss(here/16);
        } else at+=s.count;
    }
    H[g.mark]=~Cell(g.text.size());
    t.r+=cache.miss(g.mark/16);
    for (auto i=spans.rbegin();i!=spans.rend();++i) {
        auto s=*i;
        for (U j=s.count;j;) {
            U x=s.x+--j,pos=0;
            if (s.len) {
                t.r+=cache.miss(x/16);
                W cursor=U(H[x])+W(x);
                U y=U(cursor)&target_mask;
                t.r+=cache.miss(y/16);
                while (H[y]>0) {
                    ++t.extra_r_reads;
                    cursor+=U(H[y]); y=U(cursor)&target_mask;
                    t.r+=cache.miss(y/16);
                }
                pos=U(~H[y])-U(cursor>>cbits);
                H[x]=~Cell(pos);
                t.r+=cache.miss(x/16);
            }
            assert(int(pos)==g.pos[x]);
            for (int l=pos/64;l<=int(pos+g.len[x]-1)/64;++l)
                t.out+=cache.miss(131072+l);
        }
    }
    for (U x=g.m;x<used;++x) t.clears+=cache.miss(x/16);
}

static void five_trace(const Graph& g,const vector<Span>& spans,const vector<U>& queue,SmallTraffic& t) {
    FourWay cache;
    vector<W> H(g.m);
    U at=0;
    auto touch=[&](U x,U bytes,W& count) {
        for (U l=x*5/64;l<=(x*5+bytes-1)/64;++l) count+=cache.miss(l);
    };
    for (auto s:spans) {
        if (s.len) for (U x=s.x;x<s.x+s.count;++x) {
            t.q+=cache.miss(65536+at/16);
            U y=queue[at++];
            W lens=W(s.len)<<20;
            touch(y,8,t.f);
            while (H[y]>row_mask) {
                lens+=H[y]&~row_mask;
                y=U(H[y]&row_mask);
                touch(y,8,t.f);
            }
            H[x]=lens+y;
            touch(x,5,t.f);
        } else at+=s.count;
    }
    H[g.mark]=g.text.size();
    touch(g.mark,5,t.r);
    for (auto i=spans.rbegin();i!=spans.rend();++i) {
        auto s=*i;
        for (U j=s.count;j;) {
            U x=s.x+--j,pos=0;
            if (s.len) {
                touch(x,8,t.r);
                W stop=H[x];
                touch(U(stop&row_mask),4,t.r);
                H[x]=pos=U(H[stop&row_mask])-U(stop>>20);
                touch(x,5,t.r);
            }
            assert(int(pos)==g.pos[x]);
            for (int l=pos/64;l<=int(pos+g.len[x]-1)/64;++l)
                t.out+=cache.miss(131072+l);
        }
    }
}
