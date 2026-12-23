// Coordinate repair, no timer. Invoke with the same .git/input as probe.cpp.
#include "split.hpp"
#include <fstream>
#include <iostream>
#include <tuple>

#ifdef TERMINAL
#include "terminal.hpp"
#else
struct Lift {
    struct Hit { R row, offset; B letter; };
    std::vector<Hit> hits;
    R hops=0, maxhop=0, probes=0;

    bool run(Index<true> &ix) {
        auto &s=ix.s;
        if (ix.edits.size()>=4096) return false;
        auto initial=ix.stats.probes;
        for (Event e:ix.edits) {
            R x=e.row, d=0;
            for (;;) {
                R i=ix.lower(s.strips.size(),[&](R j){return s.strips[j].x<=x;});
                if (!i || x>=s.strips[i-1].x+s.strips[i-1].width) {
                    R gone=i ? ix.removed[i-1]+s.strips[i-1].width : 0;
                    hits.push_back({x-gone,d,e.from});
                    maxhop=std::max(maxhop,d);
                    break;
                }
                if (d>=4096 || hops>=65536) return false;
                auto v=s.strips[i-1];
                const auto &b=ix.by[v.a];
                R pos=ix.lower(b.size(),[&](R j){return b[j].id<i-1;});
                assert(pos<b.size() && b[pos].id==i-1);
                x=s.c[v.a]+v.thin_a+b[pos].before+(x-v.x);
                ++d;
                ++hops;
            }
        }
        probes=ix.stats.probes-initial;
        std::sort(hits.begin(),hits.end(),[](Hit a,Hit b){
            return std::tie(a.row,a.offset)<std::tie(b.row,b.offset);
        });
        return true;
    }
};

#endif
// A separate linear oracle (dense counts, coordinates and words).
void replay(R id,const Bytes &l,R p) {
    Split s(l,p);
    Index<true> ix(s);
    assert(ix.construct());
    Lift lift;
#ifdef TERMINAL
    bool success=lift.run(ix,oracle(l,s));
    std::cout<<lift.searches<<' '<<lift.band_probes<<' ';
#else
    bool success=lift.run(ix);
#endif
    std::cout<<id<<' '<<success<<' '<<lift.hops<<' '<<lift.maxhop<<' '<<lift.probes;
    if (!success) { std::cout<<'\n'; return; }

    std::vector<R> psi(l.size()), retained;
    std::vector<int> marks(l.size(),-1);
    Bytes keep(l.size(),1);
    auto c=s.c;
    for (R i=0;i<l.size();++i) psi[c[l[i]]++]=i;
    for (auto v:s.strips) std::fill_n(keep.begin()+v.x,v.width,0);
    for (R i=0;i<l.size();++i) if (keep[i]) retained.push_back(i);
    for (Event e:ix.edits) marks[e.row]=e.from;
    R head=0, x=p;
    for (int i=0;i<4;++i) {head+=marks[x]!=-1; x=psi[x];}
    R words=0, old_size=0, new_size=0, empty=0, seen=0, long_words=0;
    for (R i=0;i<lift.hits.size();) {
        R r=lift.hits[i].row;
        assert(r<retained.size());
        x=retained[r];
        Bytes ref, raw, out;
        do {
            B a=l[psi[x]];
            raw.push_back(a);
            if (marks[x]<0) ref.push_back(a);
            else {
                ref.insert(ref.end(),a,B(marks[x]));
                ++seen;
            }
            x=psi[x];
        } while (!keep[x]);
        R last=0;
        do {
            auto h=lift.hits[i++];
            assert(last<=h.offset && h.offset<raw.size());
            out.insert(out.end(),raw.begin()+last,raw.begin()+h.offset);
            out.insert(out.end(),raw[h.offset],h.letter);
            last=h.offset+1;
        } while(i<lift.hits.size() && lift.hits[i].row==r);
        out.insert(out.end(),raw.begin()+last,raw.end());
        assert(ref==out);
        old_size+=raw.size();
        new_size+=out.size();
        ++words;
        empty+=out.empty();
        long_words+=out.size()>16;
    }
    assert(seen==ix.edits.size());
    // Check every coordinate individually, including edits whose count is zero.
    for (auto h:lift.hits) {
        R y=retained[h.row];
        for (R t=0;t<h.offset;++t) { y=psi[y]; assert(!keep[y]); }
        assert(marks[y]==h.letter);
    }
    std::cout<<' '<<head<<' '<<words<<' '<<old_size<<' '<<new_size<<' '<<empty
             <<' '<<long_words<<'\n';
}

int main(int argc,char **argv) {
    assert(argc==2);
    std::ifstream input(argv[1],std::ios::binary);
    assert(input);
#ifdef TERMINAL
    std::cout<<"searches band_probes ";
#endif
    std::cout<<"block success hops maxhop probes head words old new empty long\n";
    R h[6],i=0;
    while (input.read(reinterpret_cast<char*>(h),sizeof h)) {
        assert(h[0]==i++ && h[2]<=900000);
        Bytes l(h[2]);
        input.read(reinterpret_cast<char*>(l.data()),l.size());
        assert(input);
        if (h[4]) replay(h[0],l,h[1]);
    }
    assert(i==431);
}
