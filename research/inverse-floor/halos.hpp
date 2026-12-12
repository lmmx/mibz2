#pragma once
#include "burst.hpp"
namespace burst {
// Four sparse kinds of possible edit cut, indexed at a row boundary.
// No dense order, packed suffix list, transfer from the decoded output,
// or actual edit classification is available to build().
struct Halos {
    std::array<V<u>,4> cut;
    struct Diagonal {u x,y,w;}; // L_a intersecting F_a, and its image
    struct Edge {u prefix=0,suffix=0;};
    struct Index {u from,to;};
    V<Diagonal> d;
    V<Index> ranges;
    V<u> queries;
    u crossing=0,cyclic=0,lastcut=0,mass=0;
    static constexpr u shift=8;
    void build(const Input&s,bool finite){
        for(auto&v:cut)v.clear();
        d.clear();ranges.clear();queries.clear();
        mass=crossing=cyclic=lastcut=0;
        std::array<u,256> base{},freq{},next{};
        for(u v:s.r)freq[v&255]+=v>>8;
        std::exclusive_scan(freq.begin(),freq.end(),base.begin(),0u);
        next=base;u x=0;
        for(u v:s.r){
            u a=v&255,w=v>>8;
            u l=std::max(x,base[a]),r=std::min(x+w,base[a]+freq[a]);
            if(l<r){
                d.push_back({l,next[a]+(l-x),r-l});
                mass+=r-l;
            }
            next[a]+=w;x+=w;
        }
        assert(x==s.n);
        // For each a both coordinates are strictly increasing. All
        // diagonals for a precede those for a larger letter.
        std::array<u,256> q{},stop{};
        u i=0;
        for(u a=0;a<256;a++){
            u begin=i,hi=base[a]+freq[a];
            while(i<d.size()&&d[i].x<hi)i++;
            q[a]=stop[a]=queries.size();
            if(i==begin)continue;
            auto f=d[begin],t=d[i-1];
            u l=f.y,r=t.y+t.w; // a^2
            for(u k=2;k<4&&l<r;k++){
                // rank_a on a coordinate inside F_a. The image of a
                // whole L interval restricted to a is contiguous.
                auto rank=[&](u at){
                    auto h=std::lower_bound(d.begin()+begin,d.begin()+i,at,
                       [](Diagonal z,u v){return z.x+z.w<=v;});
                    return h==d.begin()+i?t.y+t.w:h->y+(at>h->x?at-h->x:0);
                };
                l=rank(l);r=rank(r);
            }
            std::array<u,3> seek{begin,begin,begin};
            for(u j=l;j<r;j++){
                u at=j;cyclic++;
                std::array<u,3> first{};
                bool wraps=finite&&s.n<4;
                for(u k=0;k<3;k++){
                    u&h=seek[k];
                    while(h<i&&d[h].y+d[h].w<=at)h++;
                    assert(h<i&&d[h].y<=at);
                    at=d[h].x+(at-d[h].y);
                    first[k]=at;
                    wraps|=finite&&at==s.p;
                }
                if(wraps){crossing++;continue;}
                for(u k=0;k<3;k++)cut[k].push_back(first[k]);
                queries.push_back(at);
            }
            stop[a]=queries.size();
        }
        assert(i==d.size());
        // Merge the last selects in a single, forward, L-ordered sweep.
        if(!queries.empty()){
            x=0;
            next=base;
            for(u v:s.r){
                u a=v&255,w=v>>8;
                while(q[a]<stop[a]&&queries[q[a]]<next[a]+w){
                    u at=queries[q[a]++];assert(at>=next[a]);
                    u y=x+(at-next[a]);
                    if(finite&&y==s.p)lastcut++;
                    else cut[3].push_back(y);
                }
                next[a]+=w;x+=w;
            }
            assert(q==stop);
        }
        // At most four bits at one rank. Store a tiny union directory.
        // For a nonempty page use a rank search in the four sparse lists.
        ranges.resize((s.n+(1u<<shift)-1)>>shift,Index{inf,0});
        for(const auto&v:cut)for(u z:v){
            auto&c=ranges[z>>shift];
            c.from=std::min(c.from,z);c.to=std::max(c.to,z+1);
        }
    }
    bool hits(u x,u w,u j)const{
        auto p=std::lower_bound(cut[j].begin(),cut[j].end(),x);
        return p!=cut[j].end()&&*p<x+w;
    }
    bool possible(u x,u w)const{
        if(!cyclic)return false;
        auto a=x>>shift,last=(x+w-1)>>shift;
        if(a!=last)return true;
        auto r=ranges[a];
        return x<r.to&&r.from<x+w;
    }
    Edge edge(u x,u y,u w,u len)const{
        Edge z{};
        if(possible(x,w))for(u j=4;j;j--)if(hits(x,w,j-1)){
            z.suffix=std::min(j,len);break;
        }
        if(possible(y,w))for(u j=1;j<=4;j++)if(hits(y,w,j-1)){
            z.prefix=std::min(5-j,len);break;
        }
        return z;
    }
};
}
