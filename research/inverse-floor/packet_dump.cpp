#include "reset.hpp"
#include <fstream>
#include <chrono>
using namespace std;
using namespace reset;
static u read32(istream&f){
    u q;f.read((char*)&q,4);assert(f);return q;
}
static void dump(ostream&out,u v){out.write((char*)&v,4);}
static void text(ostream&out,Read w){
    dump(out,u(w.size()));out.write((const char*)w.data(),w.size());
}
static void make(ostream&out,const Builder&b,const Options&o,Rule r,u mark){
    dump(out,b.n);
    Position q{mark,0};
    for(u k=0;k<b.k;k++)q=b.move_mark(k,q);
    auto&g=b.g;
    u root=none,vertex=none;
    for(u i=0;i<g.node.size();i++){
        auto&v=g.node[i];
        if(v.lo<=q.row&&q.row<v.hi){
            root=q.row-v.lo+v.base;vertex=i;break;
        }
    }
    if(root==none){
        for(auto&c:b.circuits)if(c.root<=q.row&&q.row<c.root+c.width){
            // Full pinned circuits only in this timed prototype.
            assert(c.period==b.n);
            Bytes w;
            for(auto id:c.words)b.emit_lf(id,w);
            reverse(w.begin(),w.end());
            dump(out,0);dump(out,q.shift%b.n);text(out,w);return;
        }
        assert(false);
    }
    assert(g.mass<=65535&&g.arc.size()<65535&&b.circuits.empty());
    assert(o.supported(r));
    auto d=o.pick(r);assert(o.feasible(d));
    dump(out,g.mass);dump(out,root);
    auto shift=int32_t(q.shift%b.n)-int32_t(o.list[vertex].d[d[vertex]]);
    dump(out,u(shift));
    dump(out,g.arc.size());
    for(u j=0;j<g.arc.size();++j){
        auto &e=g.arc[j];
        dump(out,e.slot|(e.width<<16));text(out,o.spelling(j,d));
    }
    array<u,256> id{};
    dump(out,b.stats.back().runs);
    for(auto&v:g.node){
        for(u i=v.begin;i<v.end;i++)id[g.arc[i].a]=i;
        for(u i=v.left;i<=v.right;i++){
            auto [l,h,a]=b.l[i];
            auto z=id[a];assert(z>=v.begin&&z<v.end);
            u width=min(h,v.hi)-max(l,v.lo);
            dump(out,z|(width<<16));
        }
    }
    assert(out.good());
}
int main(int argc,char**argv){
    assert(argc==4);
    ifstream in(argv[1],ios::binary),marks(argv[2],ios::binary);
    ofstream out(argv[3],ios::binary);
    assert(in&&marks&&out);
    u block=0;
    array<int64_t,4> times{};
    while(in.peek()!=EOF){
        ++block;u r=read32(in);V<u> input(r);
        in.read((char*)input.data(),4*r);assert(in);
        u mark=read32(marks);
        auto since=chrono::steady_clock::now();
        auto record=[&](int i){
            auto now=chrono::steady_clock::now();
            times[i]+=chrono::duration_cast<chrono::nanoseconds>(now-since).count();
            since=now;
        };
        Builder b(input);
        while(b.k<32)b.advance();
        record(0);
        // The export only needs the destination index of each arc. Leave
        // occurrence-level transitions unformed until the evaluator.
        Route route(b,false);Options o(b,route);
        assert(route.table.empty());
        record(1);
        make(out,b,o,min_decoded,mark);
        record(2);
        make(out,b,o,minimum_hash,mark);
        record(3);
        marks.seekg(b.n,ios::cur);
    }
    assert(block==431&&marks.peek()==EOF);
    cerr<<block<<" blocks, serialized "<<out.tellp()<<" B, VM diagnostic ns build, options, closure export, hash export\n";
    for(auto t:times)cerr<<t<<' ';
    cerr<<'\n';
}
