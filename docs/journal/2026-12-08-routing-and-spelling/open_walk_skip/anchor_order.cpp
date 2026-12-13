// Four lanes, no skips. Price a family of anchor-only schedules and bound
// the opportunity for any interleaving that preserves each segment's order.
#define main lane_reuse_reference_main
#include "lane_reuse.cpp"
#undef main

struct Schedules {
    const Graph& g;
    array<vector<int>,A> track; // edge lines, including the final tag check
    int lines;
    explicit Schedules(const Graph& graph) : g(graph), lines((g.m+15)/16) {
        int count=0;
        for (int a=0; a<A; ++a) {
            int x=g.anchor[a];
            do {
                track[a].push_back(x/16);
                ++count;
                x=g.f[x];
            } while (g.bar[x]<0);
            track[a].push_back(x/16);
        }
        assert(count==g.m);
    }
    // A global set trace contains every single-segment projection.
    // Deleting other demands cannot increase the offline minimum. Charge
    // untouched lines their compulsory fill in addition to this projection.
    int floor() const {
        array<int,1024> best{};
        vector<int> next(lines);
        for (auto& t : track) {
            int n=int(t.size())-1; // omit the landing check
            std::fill(next.begin(),next.end(),n);
            vector<int> future(n);
            for (int i=n-1; i>=0; --i) {
                future[i]=next[t[i]];
                next[t[i]]=i;
            }
            // Resident items are represented by next use. A slot with
            // next use n is empty or dead. Evict furthest on each miss.
            array<array<int,4>,1024> sets;
            for (auto& s : sets) s.fill(n);
            array<int,1024> extra{};
            for (int i=0; i<n; ++i) {
                int line=t[i], id=line%1024;
                auto& s=sets[id];
                auto slot=std::find(s.begin(),s.end(),i);
                if (slot==s.end()) {
                    extra[id]+=next[line]!=i;
                    slot=std::max_element(s.begin(),s.end());
                }
                *slot=future[i];
            }
            for (int i=0; i<1024; ++i) best[i]=std::max(best[i],extra[i]);
        }
        return std::accumulate(best.begin(),best.end(),lines);
    }
    // Immediate starts, issue all K edges, abort at any tag, scan for
    // refills, swap-remove. Columns are shifts and odd strides mod 16.
    int run(int shift, int stride) const {
        FourWay cache;
        struct Point { const int* row; const int* stop; };
        array<Point,K> lane;
        int next=0, remain=g.m;
        auto touch=[&](int line) { cache.edge+=cache.miss(line); };
        auto hit=[&](Point l) { touch(*l.row); return l.row==l.stop; };
        auto start=[&](Point& l) {
            while (next<A) {
                int a=stride ? (shift+stride*next)%A : next%4*4+next/4;
                ++next;
                auto& t=track[a];
                l={t.data(),&t.back()};
                touch(*l.row++);
                --remain;
                if (!hit(l)) return true;
            }
            return false;
        };
        for (int x : g.anchor) touch(x/16);
        int k=0;
        while (k<K && start(lane[k])) ++k;
        while (k) {
            bool stop=false;
            for (int i=0; i<k; ++i) {
                stop|=hit(lane[i]);
                if (remain<k && stop) break;
            }
            if (!stop) {
                assert(remain>=k);
                for (int i=0; i<k; ++i) ++lane[i].row;
                remain-=k;
            } else for (int i=0; i<k;) {
                if (hit(lane[i]) && !start(lane[i])) { lane[i]=lane[--k]; continue; }
                ++i;
            }
        }
        assert(!remain);
        for (int x : g.anchor) touch(x/16);
        return cache.edge;
    }
};

int main(int argc, char** argv) {
    if (argc<2) return 2;
    std::cout<<"block,crc,m,cold,floor,spread";
    for (int h=0; h<A; ++h)
        for (int z=1; z<A; z+=2) std::cout<<",h"<<h<<"s"<<z;
    std::cout<<'\n';
    int blocks=0;
    for (int i=1; i<argc; ++i) {
        std::ifstream src(argv[i],std::ios::binary);
        if (!src) throw std::runtime_error(argv[i]);
        vector<Byte> data((std::istreambuf_iterator<char>(src)),{});
        Reader in{data,0};
        std::uint64_t win=0;
        while (in.bit+48<data.size()*8) {
            win=((win<<1)|in.read(1))&0xffffffffffffULL;
            if (win!=0x314159265359ULL) continue;
            Column c;
            try { c=unpack(in); } catch (Incomplete&) { break; }
            win=0;
            if (c.n<65536) continue;
            checked_bytes(c);
            Graph g(c);
            ++blocks;
            Schedules s(g);
            int f=s.floor(), spread=s.run(0,0);
            assert(f<=spread);
            std::cout<<blocks<<','<<c.crc<<','<<g.m<<','<<s.lines<<','<<f<<','<<spread;
            for (int h=0; h<A; ++h) for (int z=1; z<A; z+=2) {
                int misses=s.run(h,z);
                assert(misses>=f);
                std::cout<<','<<misses;
            }
            std::cout<<'\n';
        }
    }
    return !blocks;
}
