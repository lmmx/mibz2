#include "levels.hpp"
using namespace levels;
struct Pattern{
    u width,raw,n,zero,landing,level;
};
struct Pack{
    Meter q;Encode env;Segments g;Weigh weights;Hidden f;Input in;
    std::ofstream graph;
    wide nodes=0,arcs=0,zeros=0,equal=0;
    template<class T>void put(const T&x){
        graph.write((const char*)&x,sizeof(x));assert(graph);
    }
    template<class T>void vec(const V<T>&x){
        put(u(x.size()));
        if(x.size())graph.write((const char*)x.data(),sizeof(T)*x.size());
        assert(graph);
    }
    void body(u i,const Block&z){
        f.project(z,z.symbol,96,false);
        for(u mode=0;mode<3;mode++){
            V<Pair> empty;auto&pairs=mode?f.pairs:empty;
            emit_runs(z.used,mode?f.known:z.symbol,z.p,in);
            g.build(in);weights.build(in,g);assert(weights.valid);
            env.arrange(in,g,weights,pairs,false);
            V<u> order;
            for(auto [x,k]:env.order)order.push_back(env.leaves[k]);
            if(mode==2)std::reverse(order.begin(),order.end());
            q.run(env.p,order);
            V<u> index(env.p.size(),inf),uses(env.p.size(),0);
            V<Pattern> attrs;
            for(auto&r:q.refs)uses[r.id]++;
            for(u id:q.close)if(q.state[id].length>8){
                assert(uses[id]);
                auto&v=env.p[id];auto&s=q.state[id];assert(s.ready);
                index[id]=attrs.size();u zero=!v.times;
                if(zero){
                    assert(s.mass>1&&env.p[q.seq[s.raw+1]].times==1);
                    zeros++;
                }
                attrs.push_back({v.width,s.mass,s.length,zero,s.ready-1,s.layer});
                assert(s.ready-1+v.width<=z.n);
            }
            V<std::array<u,2>> edges;
            // One copy of the same declaration has exactly the same
            // dependencies as every other. Keep the unique pairs.
            for(auto d:q.close)if(index[d]!=inf){
                auto&s=q.state[d];u a=s.back,end=a+s.length;
                auto e=std::lower_bound(q.refs.begin(),q.refs.end(),a,[](auto r,u x){return r.start<x;});
                for(;e!=q.refs.end()&&e->start<end;e++){
                    assert(index[e->id]!=inf&&index[e->id]<index[d]);
                    auto&t=attrs[index[e->id]];auto&v=attrs[index[d]];
                    assert(t.width>v.width&&t.raw<v.raw&&t.n<=v.n&&t.level<v.level);
                    if(t.n==v.n){
                        assert(v.zero&&!t.zero&&v.raw==1+t.raw);
                        equal++;
                    }
                    edges.push_back({index[e->id],index[d]});
                }
            }
            std::sort(edges.begin(),edges.end());edges.erase(std::unique(edges.begin(),edges.end()),edges.end());
            nodes+=attrs.size();arcs+=edges.size();
            put(i);put(mode);vec(attrs);vec(edges);
        }
    }
};
int main(int argc,char**argv){
    assert(argc==3);Pack p;p.graph.open(argv[2],std::ios::binary);assert(p.graph);
    static_assert(sizeof(Pattern)==24&&sizeof(std::array<u,2>)==8);
    each(argv[1],[&](u i,const Block&z,const Lap&,const Bytes&){p.body(i,z);});
    std::cout<<"nodes "<<p.nodes<<" arcs "<<p.arcs<<" zeros "<<p.zeros<<" equal "<<p.equal<<'\n';
}
