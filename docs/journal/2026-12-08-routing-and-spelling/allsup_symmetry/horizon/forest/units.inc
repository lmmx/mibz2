    // Build two source-ordered streams directly. A unit outside the
    // marker image is always contained, even before the merge.
    constexpr uint32_t TAG=1u<<31, MASK=(1u<<20)-1;
    assert(c.n<int(MASK));
    vector<Piece> a;
    vector<uint64_t> units;
    array<int,257> cursor{};
    for(auto r:c.runs){
        int p=r.source,z=p+r.len;
        while(p<z){
            int q=min(z,p<first?first:p<last?last:c.n);
            int dest=r.dest+p-r.source;
            if(q==p+1 && r.symbol!=sep) {
                // Use the future child field for the byte until scatter.
                units.push_back(p|(uint64_t(dest)<<20)|(uint64_t(r.symbol)<<40));
            } else a.push_back({p,q,r.dest-r.source,r.symbol});
            ++cursor[r.symbol+1];p=q;
        }
    }
    int n=int(a.size()+units.size());
    partial_sum(cursor.begin(),cursor.end(),cursor.begin());
    vector<uint32_t> order(n);
    // Each scan is a two-way merge. No per-source remap.
    auto scan=[&](auto fn){
        uint32_t i=0,j=0;
        while(i<a.size() || j<units.size()){
            if(j<units.size() && (i==a.size() || int(units[j]&MASK)<a[i].src)) {
                auto u=units[j];
                int x=u&MASK;
                fn(TAG|j,x,x+1,int(u>>40));
                j++;
            } else {
                fn(i,a[i].src,a[i].end,a[i].symbol);
                i++;
            }
        }
    };
    scan([&](uint32_t k,int,int,int byte){
        order[cursor[byte]++]=k&TAG?k|(uint32_t(byte)<<20):k;
    });
    auto dest=[&](uint32_t k) {
        return k&TAG?int(units[k&MASK]>>20&MASK):a[k].src+a[k].delta;
    };
    int l=0,unary=0,ones=0,entries=0,singles=0;
    scan([&](uint32_t k,int x,int end,int){
        int begin=l,limit=l,cover=0;
        bool marker=x>=first && x<last;
        while(l<n && dest(order[l])<end) {
            auto h=order[l++];
            if(marker) {
                assert(!(h&TAG) && a[h].symbol==sep);
                continue;
            }
            assert(dest(h)>=x);
            if(h&TAG) {
                ++ones;++cover;
            } else {
                auto& b=a[h];
                assert(b.symbol!=sep && b.end-b.src>1);
                if(b.end+b.delta>end)break;
                b.child=true;cover+=b.end-b.src;
            }
            limit=l;++unary;
        }
        bool entry=cover<end-x;
        if(k&TAG) {
            assert((entry && limit==begin) || (!entry && limit==begin+1));
            auto& u=units[k&MASK];
            u=(u&((1ull<<40)-1))|(uint64_t(entry?MASK:begin)<<40);
            singles+=entry;
        } else {
            auto& v=a[k];
            v.entry=entry;v.begin=begin;v.limit=limit;
        }
        entries+=entry;
    });
    assert(l==n && ones==int(units.size()));
    auto piece=[&](uint32_t k)->Piece{
        if(!(k&TAG))return a[k];
        auto u=units[k&MASK];
        int x=u&MASK,t=u>>40;
        return {x,x+1,int(u>>20&MASK)-x,int((k>>20)&255),
                t,t+(t!=int(MASK)),true,t==int(MASK)};
    };
    vector<Bucket> heads((c.n+63)/64);
    auto flag=[&](int x){heads[x/64].bits|=1ull<<(x%64);};
    for(auto& v:a)if(v.entry)flag(v.src);
    for(auto u:units)if((u>>40)==MASK)flag(u&MASK);
