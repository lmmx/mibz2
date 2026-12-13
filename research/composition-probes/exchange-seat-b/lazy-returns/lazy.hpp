// Source run starts plus the two delimiter boundaries name every piece.
// The parent is computed when its translation is first requested.
struct LazyStats {
    int pieces, built=0, requests=0, ranks=0, segments=0, roots=0;
    int copied_prefix=0, pool_bytes=0;
};

static LazyStats lazy_returns(const Column& c, int sep, After& after,
                              vector<uint32_t>& edges, int& bits) {
    vector<Bucket> heads((c.n+63)/64);
    int first=0, count=0;
    auto flag = [&](int x) { heads[x/64].bits |= 1ull << (x%64); };
    for (const auto& run : c.runs) {
        flag(run.source);
        if (run.symbol < sep) first += run.len;
        if (run.symbol == sep) count += run.len;
    }
    if (!count) return {};
    const int last=first+count;
    vector<int> splits;
    for (int x : {first,last}) {
        if (x < c.n && !(heads[x/64].bits & (1ull << (x%64)))) {
            flag(x);
            splits.push_back(x);
        }
    }
    int pieces=0;
    for (auto& h : heads) {
        h.prefix=pieces;
        pieces+=__builtin_popcountll(h.bits);
    }
    LazyStats stats{pieces};
    auto rank = [&](int x) {
        ++stats.ranks;
        const auto& h=heads[x/64];
        return h.prefix+__builtin_popcountll(h.bits & (~0ull >> (63-x%64)))-1;
    };
    int split_id[2]={pieces,pieces};
    for (size_t i=0; i<splits.size(); ++i) split_id[i]=rank(splits[i]);

    vector<Jump> memo(pieces);
    string pool;
    auto resolve = [&](auto& self, int id) -> const Jump& {
        ++stats.requests;
        Jump& j=memo[id];
        if (j.bytes) return j;
        ++stats.built;
        int original=id-(id>=split_id[0])-(id>=split_id[1]);
        const Run r=c.runs[original];
        int x=r.source, end=x+r.len;
        for (size_t i=0; i<splits.size(); ++i) {
            if (id>=split_id[i]) x=max(x,splits[i]);
            else end=min(end,splits[i]);
        }
        int delta=r.dest-r.source, y=x+delta;
        j={end,delta,int(pool.size()),1,-1,-1,r.symbol==sep};
        if (!j.terminal) {
            int parent=rank(y);
            if (end==x+1 || rank(end-1+delta)==parent) {
                // LF maps the whole interval inside parent. A parent cycle
                // outside the marker contradicts primitivity of the input.
                const Jump& p=self(self,parent);
                j.delta+=p.delta;
                j.terminal=p.terminal;
                j.start=p.start;
                j.bytes+=p.bytes;
                if (p.start+p.bytes!=int(pool.size())) {
                    j.start=int(pool.size());
                    pool.append(pool,p.start,p.bytes);
                    stats.copied_prefix+=p.bytes;
                }
                if (y<=p.seam && p.seam<end+delta) {
                    j.seam=p.seam-delta;
                    j.back=p.back+1;
                }
            } else ++stats.roots;
        } else ++stats.roots;
        if (x<=c.primary && c.primary<end) {
            j.seam=c.primary;
            j.back=0;
        }
        pool.push_back(char(r.symbol));
        return j;
    };
    edges.assign(count,~0u);
    bits=1;
    while ((1<<bits)<count) ++bits;
    string stack(c.n,'\0');
    int mark=-1,back=-1;
    auto route = [&](auto& self,int x,int end,int root,int bytes)->void {
        int id=rank(x);
        while (x<end) {
            const Jump& j=resolve(resolve,id);
            ++stats.segments;
            int width=min(end,j.end)-x, y=x+j.delta;
            int len=bytes+j.bytes;
            char* p=stack.data()+c.n-len;
            memcpy(p,pool.data()+j.start,j.bytes);
            if (x<=j.seam && j.seam<x+width) {
                mark=root+j.seam-x;
                back=bytes+j.back;
            }
            if (j.terminal) {
                uint32_t code=after.table.size();
                after.make(p,len,y-first,root,width,mark,back);
                for (int i=0;i<width;++i)
                    edges[y-first+i]=(code<<bits)|(root+i);
            } else self(self,y,y+width,root,len);
            ++id;
            x+=width;
            root+=width;
        }
    };
    route(route,first,last,0,0);
    stats.pool_bytes=int(pool.size());
    return stats;
}
