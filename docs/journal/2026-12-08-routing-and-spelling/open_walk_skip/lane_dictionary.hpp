// Scalar address oracle for src/open/endpoint.rs (default, non-spiral,
// both direct-mapped caches available). No production code or timing.
// Reproduce rule numbers, band order, cache collisions and LONG offsets.
// Compare every code's expansion and destination with the independent Psi graph.
#include <list>

struct Dictionary {
    struct Entry { int off=-1; vector<Byte> bytes; };
    struct Rule { int x, y, len; bool seen=false; };
    struct Node { int w, id, src, dst; };
    vector<Entry> entries;
    vector<int> code;
    int spelling=0, rules=0, bands=0;

    static int hash(const vector<Byte>& w) {
        using U=std::uint64_t;
        auto get=[&](int i) {
            U v=0;
            for (int k=0; k<8 && i+k<int(w.size()); ++k) v|=U(w[i+k])<<(8*k);
            return v;
        };
        bool big=w.size()>16;
        U hi=get(big ? int(w.size())-8 : 8), mid=big ? get(int(w.size()/2)-4) : 0;
        U h=get(0)*0xBF58476D1CE4E5B9ULL ^ ((hi<<29)|(hi>>35))*0x94D049BB133111EBULL
            ^ mid*0xD6E8FEB86659FD93ULL ^ w.size()*0x9E3779B97F4A7C15ULL;
        return int((h^(h>>30))&4095);
    }

    void build(const Column& c, const vector<Byte>& L, const vector<int>& rank,
               const vector<int>& f, const vector<Byte>& text,
               const vector<int>& pos, const vector<int>& len) {
        vector<Node> nodes;
        for (auto r : c.runs) if (r.len>16) {
            auto strip=[&](int start, int n) {
                if (n) nodes.push_back({n,r.symbol+1,r.source+start,r.dest+start});
            };
            int p=c.primary-r.source;
            if (p<0 || p>=r.len) strip(0,r.len);
            else { strip(0,p); strip(p+1,r.len-p-1); }
        }
        int ns=int(nodes.size());
        assert(3*ns+3<=65536); // Narrow
        std::list<int> sides[2], gaps[2];
        vector<int> order(ns);
        std::iota(order.begin(),order.end(),0);
        for (int s : {0,1}) {
            if (s) std::sort(order.begin(),order.end(),[&](int x,int y){
                return nodes[x].dst<nodes[y].dst;
            });
            int at=0;
            auto gap=[&](int stop) {
                if (stop>at) {
                    sides[s].push_back(int(nodes.size()));
                    gaps[1-s].push_back(int(nodes.size()));
                    nodes.push_back({stop-at,0,0,0});
                }
            };
            for (int i : order) {
                int begin=s ? nodes[i].dst : nodes[i].src;
                gap(begin);
                sides[s].push_back(i);
                at=begin+nodes[i].w;
            }
            gap(c.n);
        }
        vector<array<std::list<int>::iterator,2>> it(nodes.size());
        for (int s : {0,1}) {
            auto& v=sides[s];
            v.splice(v.begin(),gaps[s]);
            for (auto i=v.begin(); i!=v.end(); ++i) {
                it[*i][s]=i;
                assert(nodes[*i].w<=32768);
            }
        }
        vector<Rule> r(257,Rule{0,0,1});
        auto join=[&](int x,int y) {
            if (!x || !y) return x+y;
            r.push_back({x,y,r[x].len+r[y].len});
            return int(r.size())-1;
        };
        for (int rem=c.n; rem;) {
            int x=sides[0].back(), y=sides[1].back();
            auto &a=nodes[x], &b=nodes[y];
            rem-=std::min(a.w,b.w);
            assert(rem>=0 && x!=y); // single primitive cycle with a retained primary
            int s=a.w<=b.w ? 0:1, loser=s ? y:x, winner=s ? x:y;
            nodes[loser].id=join(a.id,b.id);
            auto& side=sides[s];
            side.splice(std::next(it[winner][s]),side,it[loser][s]);
            nodes[winner].w-=nodes[loser].w;
            if (!nodes[winner].w)
                for (int z : {0,1}) sides[z].erase(it[winner][z]);
        }
        rules=int(r.size())-257;
        int m=int(f.size()), bottom=0;
        // The two direct-mapped tables fit the prefix or the unused arena tail.
        int used=4*ns+4*(int(nodes.size())+1+rules);
        assert(4*ns>=6144 || m-used>=6144);
        for (int i : sides[1]) {
            nodes[i].dst=bottom;
            bottom+=nodes[i].w;
        }
        assert(bottom==m);
        array<vector<int>,256> queue;
        for (int row=0; row<c.n; ++row)
            if (rank[row]>=0) queue[L[row]].push_back(rank[row]);
        for (int a=0; a<256; ++a) entries.push_back({-1,{Byte(a)}});
        array<std::pair<unsigned,int>,1024> pairs{};
        array<int,4096> contents{};
        auto intern=[&](int id,int symbol) {
            if (!id) return symbol;
            unsigned key=(unsigned(id)<<8)|symbol;
            auto& slot=pairs[(key*0x9e3779b9U)>>22];
            if (slot.first==key) return slot.second;
            bool seen=r[id].seen;
            vector<Byte> word;
            vector<int> stack{id};
            while (!stack.empty()) {
                int j=stack.back();
                stack.pop_back();
                if (j<=256) word.push_back(Byte(j-1));
                else {
                    if (r[j].len>=16) r[j].seen=true;
                    stack.push_back(r[j].y);
                    stack.push_back(r[j].x);
                }
            }
            word.push_back(Byte(symbol));
            bool big=word.size()>16;
            auto& old=contents[hash(word)];
            if (!old || entries[old].bytes!=word) {
                old=int(entries.size());
                entries.push_back({big ? spelling : -1, word});
                if (big) spelling+=int(word.size());
            } else if (big && !seen) spelling+=int(word.size())-1;
            slot={key,old};
            return old;
        };
        code.assign(m,-1);
        auto i=sides[0].begin();
        int off=0;
        for (int a=0; a<256; ++a) {
            int k=0, end=int(queue[a].size());
            while (k<end) {
                assert(i!=sides[0].end());
                auto v=nodes[*i];
                int h=intern(v.id,a), width=std::min(end-k,v.w-off);
                ++bands;
                for (int j=0; j<width; ++j) {
                    int x=v.dst+off++;
                    assert(code[x]<0 && f[x]==queue[a][k]);
                    ++k;
                    auto& w=entries[h].bytes;
                    assert(len[x]==int(w.size()) && !std::memcmp(&text[pos[x]],w.data(),w.size()));
                    code[x]=h;
                }
                if (off==v.w) { ++i; off=0; }
            }
        }
        assert(i==sides[0].end() && !off);
    }
};
