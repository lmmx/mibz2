// Trusted native scanner records. Count cursor launches, never machine time.
#include <algorithm>
#include <array>
#include <cassert>
#include <cstdint>
#include <fstream>
#include <iostream>
#include <limits>
#include <memory>
#include <vector>
using namespace std;
using U=uint32_t;
using L=uint64_t;
constexpr U none=numeric_limits<U>::max();

struct Bits {
    vector<unsigned char> bytes;
    U bit(U pos) const { return (bytes.at(pos/8)>>(7-pos%8))&1; }
};

U le(istream& in,U n) {
    U x=0;
    for (U k=0;k<n;++k) {
        int b=in.get(); assert(b>=0); x|=U(b)<<(8*k);
    }
    return x;
}

struct Node {
    U child[2]={0,0},symbol=none,len=0,kind=none;
};

struct Book {
    vector<Node> tree{1};
    // A node can stop the first pass iff all its leaves have identical length
    // and identical width action (RUNA, RUNB, other, end).
    void prune(U id,U depth) {
        auto &t=tree[id];
        if (t.symbol!=none) { assert(t.len==depth); return; }
        assert(t.child[0] && t.child[1]); // complete used dictionaries on this pin
        for (U c:t.child) prune(c,depth+1);
        const auto &a=tree[t.child[0]], &b=tree[t.child[1]];
        if (a.len==b.len && a.kind==b.kind) { t.len=a.len; t.kind=a.kind; }
    }
    explicit Book(const vector<U>& lens) {
        if (lens[0]==0) { assert(!*max_element(lens.begin(),lens.end())); return; }
        U code=0, used=0;
        for (U len=1;len<=20;++len) {
            code*=2;
            for (U s=0;s<lens.size();++s) if (lens[s]==len) {
                assert(code<(1u<<len));
                U node=0;
                for (U k=len;k--;) {
                    U b=(code>>k)&1;
                    if (!tree[node].child[b]) {
                        tree[node].child[b]=U(tree.size()); tree.emplace_back();
                    }
                    node=tree[node].child[b];
                }
                auto &leaf=tree[node];
                assert(leaf.symbol==none);
                leaf.symbol=s; leaf.len=len;
                leaf.kind=s+1==lens.size()?3:min(s,2u);
                ++used; ++code;
            }
        }
        assert(used==lens.size());
        prune(0,0);
        assert(!tree[0].len);
    }
};

struct Tag {
    U pos,len,need,kind,node,book;
    bool change;
};

// This pass uses the header's coalesced selector schedule and only deciding
// prefixes. Neither EOB position nor the observed native symbols guide it.
vector<Tag> acquire(const Bits& input,U pos,const vector<Book>& books,
                    const vector<pair<U,U>>& runs) {
    vector<Tag> tags;
    for (auto [g,n]:runs) {
        const auto &tree=books.at(g).tree;
        for (U i=0;i<n;++i) {
            U node=0, need=0;
            while (!tree[node].len) {
                const U bit=input.bit(pos+need++);
                node=tree[node].child[bit]; assert(node);
            }
            const auto &t=tree[node];
            assert(need<=t.len && t.kind<=3);
            tags.push_back({pos,t.len,need,t.kind,node,g,i==0});
            pos+=t.len;
            if (t.kind==3) return tags;
        }
    }
    assert(false && "no end marker");
    return {};
}

struct Lines {
    L count=0;
    U last=none;
    void visit(U begin,U end) {
        assert(begin<end);
        for (U x=begin/512;x<=(end-1)/512;++x) {
            assert(last==none || last<=x);
            if (last!=x) { ++count; last=x; }
        }
    }
};

struct Price {
    U launches=0,overflow=0,hidden=0,pending=0;
    U exact=0,loose=0;
};

struct Grid {
    L launches=0,overflow=0,hidden=0,pending=0,exact=0,loose=0;
    Lines lines,initial;
    Price pay(const vector<Tag>& tags,U w) {
        Price cost;
        U target=0,full=0,relax=0;
        for (const auto &t:tags) {
            if (t.change) { target=t.pos; full=t.pos; }
            if (t.pos+t.len>full) { ++cost.exact; full=t.pos+w; }
            if (t.pos+t.need>relax) { ++cost.loose; relax=t.pos+w; }
            if (t.pos+t.need>target) {
                ++cost.launches;
                target=t.pos+w;
                if (t.need>w) { ++cost.overflow; target=t.pos+t.need; }
            }
            const U read=min(t.pos+t.len,target);
            initial.visit(t.pos,read);
            if (read<t.pos+t.len) {
                assert(t.kind==2);
                lines.visit(read,t.pos+t.len);
                cost.hidden+=t.pos+t.len-read;
                ++cost.pending;
            }
        }
        assert(cost.loose<=cost.launches && cost.launches<=cost.exact);
        launches+=cost.launches; overflow+=cost.overflow; pending+=cost.pending;
        exact+=cost.exact; loose+=cost.loose; hidden+=cost.hidden;
        return cost;
    }
};

// Independent backwards DP. For each start test every legal endpoint in
// the same coalesced run. No reliance on greedy optimality.
U opt(const vector<Tag>& t,U w,bool exact,bool cross) {
    vector<U> best(t.size()+1);
    for (U i=U(t.size());i--;) {
        best[i]=1+best[i+1]; // one-code overflow
        for (U j=i+1;j<t.size() && (cross || !t[j].change);++j) {
            if (t[j].pos+(exact?t[j].len:t[j].need)>t[i].pos+w) break;
            best[i]=min(best[i],1+best[j+1]);
        }
    }
    return best[0];
}

int main(int argc,char **argv) {
    assert(argc==4);
    ifstream source(argv[1],ios::binary), in(argv[2],ios::binary);
    ofstream grid(argv[3]);
    assert(in && source && grid);
    Bits bits;
    for (int c;(c=source.get())>=0;) bits.bytes.push_back((unsigned char)c);
    assert(bits.bytes.size()==11854933);
    const auto copy=bits.bytes;
    for (U n=1;n<4;++n) bits.bytes.insert(bits.bytes.end(),copy.begin(),copy.end());
    array<Grid,25> sweep{};
    Lines payload;
    L nsyms=0, tagbits=0, totalbits=0, raw=0, strips=0;
    cout<<"i\tstart\tend\tsymbols\tretry\tspecial\tsingle\tpair\ttriple\tstrips\traw\ttagbits";
    for (U w=10;w<=24;++w) cout<<"\tw"<<w;
    cout<<'\n';
    for (U i=0;i<1724;++i) {
        const U start=le(in,4),end=le(in,4),alpha=le(in,4),ng=le(in,4),
            nr=le(in,4),ns=le(in,4),retry=le(in,4),special=le(in,4),single=le(in,4),
            pairs=le(in,4),triples=le(in,4);
        assert(ng<=6 && alpha<=258 && ns<=900001 && end>start);
        assert(ns==special+single+2*pairs+3*triples);
        vector<Book> books;
        for (U g=0;g<ng;++g) {
            vector<U> lens(alpha);
            for (auto &l:lens) l=le(in,1);
            books.emplace_back(lens);
        }
        vector<pair<U,U>> runs;
        for (U k=0;k<nr;++k) {
            const U g=le(in,1), n=le(in,2);
            assert(g<ng && n && (!k || runs.back().first!=g));
            runs.emplace_back(g,50*n);
        }
        const auto tags=acquire(bits,start,books,runs);
        assert(tags.size()==ns && tags.back().pos+tags.back().len==end);
        U prefixes=0,place=1;
        vector<U> widths;
        for (const auto &t:tags) {
            prefixes+=t.need;
            if (t.kind<2) {
                if (widths.empty()) widths.push_back(0);
                widths.back()+=place*(1+t.kind); place*=2;
            } else if (t.kind==2) { widths.push_back(1); place=1; }
        }
        // Complete all symbols independently of discovery. Reconstruct the
        // widths again from the native reference, including a possible run at 0.
        U sum=0,unit=1;
        vector<U> reference;
        for (const auto &t:tags) {
            const auto &tree=books.at(t.book).tree;
            U node=t.node;
            for (U b=t.need;b<t.len;++b) {
                node=tree[node].child[bits.bit(t.pos+b)]; assert(node);
            }
            const U s=le(in,2); assert(s==tree[node].symbol);
            if (s<2) {
                if (reference.empty()) reference.push_back(0);
                reference.back()+=unit*(1+s); unit*=2;
            } else if (s+1<alpha) { unit=1; reference.push_back(1); }
        }
        assert(reference==widths);
        for (auto v:widths) sum+=v;
        assert(sum<=900000);
        raw+=sum; strips+=widths.size(); nsyms+=ns; tagbits+=prefixes;
        totalbits+=end-start; payload.visit(start,end);
        cout<<i<<'\t'<<start<<'\t'<<end<<'\t'<<ns<<'\t'<<retry<<'\t'<<special
            <<'\t'<<single<<'\t'<<pairs<<'\t'<<triples<<'\t'<<widths.size()
            <<'\t'<<sum<<'\t'<<prefixes;
        for (U w=10;w<=24;++w) {
            auto c=sweep[w].pay(tags,w);
            if (i<431) {
                assert(c.launches==opt(tags,w,false,false));
                assert(c.exact==opt(tags,w,true,false));
                assert(c.loose==opt(tags,w,false,true));
            }
            cout<<'\t'<<c.launches;
        }
        cout<<'\n';
    }
    assert(in.peek()==EOF);
    assert(raw==4*209706557ULL && strips==4*15148086ULL && nsyms==4*24979299ULL);
    assert(totalbits==4*93636008ULL && tagbits==4*73083048ULL);
    auto &z=sweep[10];
    assert(z.launches==4*10077487ULL && z.exact==4*11347986ULL);
    assert(z.overflow==4*43011ULL && z.pending==4*2170964ULL);
    assert(totalbits-z.hidden==4*90028093ULL);
    grid<<"w\tgeometry\tcross\twhole\toverflow\tpending\tdeferred_bits\tpayload_lines\tinitial_lines\tdeferred_lines\n";
    for (U w=10;w<=24;++w) {
        auto &g=sweep[w];
        grid<<w<<'\t'<<g.launches<<'\t'<<g.loose<<'\t'<<g.exact<<'\t'<<g.overflow
            <<'\t'<<g.pending<<'\t'<<g.hidden<<'\t'<<payload.count
            <<'\t'<<g.initial.count<<'\t'<<g.lines.count<<'\n';
    }
    grid.close(); assert(grid && cout);
}
