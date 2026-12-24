// Group by the same thin queue key that drives Open wiring.
// This oracle may coarsen bands as we only need (dst,length) here.
struct Band { R end, dst, length; };
using Bands = std::vector<Band>;

Bands oracle(const Bytes &l,const Split &s) {
    Bytes keep(l.size(),1);
    for (auto v:s.strips) std::fill_n(keep.begin()+v.x,v.width,0);
    std::vector<R> rank(l.size()),lf(l.size());
    auto c=s.c;
    R m=0;
    Table<std::vector<std::pair<R,R>>> keys;
    for (R i=0;i<l.size();++i) {
        rank[i]=m;
        m+=keep[i];
        lf[i]=c[l[i]]++;
    }
    for (R y=0;y<l.size();++y) if (keep[y]) {
        R x=lf[y], d=1;
        while (!keep[x]) {x=lf[x]; ++d;}
        keys[l[y]].push_back({rank[x],d});
    }
    Bands result;
    R end=0;
    for (auto &group:keys) {
        R prev=end;
        for (auto [dst,width]:group) {
            if (end==prev || result.back().length!=width ||
                result.back().dst+end-prev!=dst) {
                prev=end;
                result.push_back({end,dst,width});
            }
            result.back().end=++end;
        }
    }
    assert(end==s.m);
    return result;
}

struct Lift {
    struct Hit { R row, offset; B letter; };
    std::vector<Hit> hits;
    R hops=0, maxhop=0, probes=0, band_probes=0, searches=0;

    bool run(Index<true> &ix,const Bands &bands) {
        auto &s=ix.s;
        if (ix.edits.size()>=4096) return false;
        auto initial=ix.stats.probes;
        Table<R> prefix{};
        for (R a=1;a<256;++a) prefix[a]=prefix[a-1]+s.thin[a-1];
        for (Event e:ix.edits) {
            R x=e.row;
            R i=ix.lower(s.strips.size(),[&](R j){return s.strips[j].x<=x;});
            if (!i || x>=s.strips[i-1].x+s.strips[i-1].width) {
                R gone=i ? ix.removed[i-1]+s.strips[i-1].width : 0;
                hits.push_back({x-gone,0,e.from});
                continue;
            }
            R a=e.count;
            for (R d=1;;++d) {
                if (d>4096 || hops>=65536) {
                    probes=ix.stats.probes-initial-band_probes;
                    return false;
                }
                ++hops;
                maxhop=std::max(maxhop,d);
                R k=x-s.c[a];
                const auto &b=ix.by[a];
                R t=ix.lower(b.size(),[&](R j){
                    auto u=b[j];
                    return s.strips[u.id].thin_a+u.before<=k;
                });
                if (t) {
                    auto v=b[t-1];
                    auto w=s.strips[v.id];
                    k-=v.before;
                    if (k<w.thin_a+w.width) {
                        x=w.x+k-w.thin_a;
                        a=ix.bucket(x);
                        continue;
                    }
                    k-=w.width;
                }
                R key=prefix[a]+k;
                auto pre=ix.stats.probes;
                R j=ix.lower(bands.size(),[&](R u){return bands[u].end<=key;});
                band_probes+=ix.stats.probes-pre;
                ++searches;
                assert(j<bands.size() && bands[j].length>=d);
                R dst=bands[j].dst+key-(j?bands[j-1].end:0);
                hits.push_back({dst,bands[j].length-d,e.from});
                break;
            }
        }
        probes=ix.stats.probes-initial-band_probes;
        std::sort(hits.begin(),hits.end(),[](Hit a,Hit b){
            return std::tie(a.row,a.offset)<std::tie(b.row,b.offset);
        });
        return true;
    }
};
