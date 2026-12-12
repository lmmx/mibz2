#include "levels.hpp"
using namespace levels;
struct Examples{
    u key=89237;
    u pick(u n){key^=key<<13;key^=key>>17;key^=key<<5;return key%n;}
    Meter q;
    template<class T>void shuffle(V<T>&v){
        for(u i=1;i<v.size();i++)std::swap(v[i],v[pick(i+1)]);
    }
    void run(){
        V<Stripe> p;V<u> targets,order,ro,units;
        wide total=0,accepted=0,claims=0,arcs=0,links=0,equals=0;
        for(u i=0;i<150000;i++){
            total++;
            u m=1+pick(50),n=0;
            p.clear();targets.clear();order.clear();
            for(u j=0;j<m;j++){
                u w=pick(3)?1+pick(10):1;
                p.push_back({n,w,0,inf,b(j),b(pick(5)?pick(20):0)});
                n+=w;targets.push_back(j);
            }
            shuffle(targets);
            u place=0;
            ro.resize(n);
            for(u k:targets){
                auto&t=p[k];t.to=place;place+=t.width;
                for(u j=t.from;j<t.from+t.width;j++)ro[j]=k;
            }
            Bytes seen(n);bool valid=true;
            for(u j=0;j<n;j++)if(!seen[j]){
                u x=j;units.clear();
                do{
                    assert(!seen[x]++);auto k=ro[x];auto&t=p[k];
                    if(t.width==1)units.push_back(k);
                    x=x-t.from+t.to;
                }while(x!=j);
                if(units.empty()){valid=false;break;}
                shuffle(units);units.resize(1+pick(units.size()));
                for(u k:units){p[k].cut=order.size();order.push_back(k);}
            }
            if(!valid)continue;
            shuffle(order);
            q.run(p,order,pick(12));accepted++;claims+=q.claims;links+=q.links;
            arcs+=q.arcs.size();equals+=q.twins;
            auto test=[&](const Cutset&v){
                if(v.lo.size()>14)return;
                // Enumerate all allowed cut patterns.
                u best=inf;
                for(u mask=0;mask<(1u<<v.lo.size());mask++){
                    auto n=u(std::popcount(mask));
                    if(n>=best)continue;
                    bool ok=true;
                    for(u x=1;x<v.lo.size();x++)if(v.lo[x]){
                        auto a=v.lo[x];if(!(mask&((1u<<x)-(1u<<a))))ok=false;
                    }
                    if(ok)best=n;
                }
                assert(best==v.solve().size());
            };
            test(q.widths);test(q.lengths);
        }
        std::cerr<<"random "<<total<<" valid "<<accepted<<" fresh "<<claims<<" calls "<<arcs<<" arcs "<<links<<" twins "<<equals<<'\n';
    }
};
struct Pin{
    Meter q;Encode env;Segments g;Weigh weights;Hidden f;Input in;
    Cutset w[4],d[4];
    std::ofstream h;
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
            assert(q.pos==weights.exact);
            for(u j:{mode,3u}){w[j].merge(q.widths);d[j].merge(q.lengths);}
            auto W=q.widths.solve(),D=q.lengths.solve();
            u heads=q.refs.empty()?0:1;
            std::array<u,128> groups{};
            for(auto&r:q.refs)groups[r.layer]|=1u<<group(q.state[r.id].length);
            u active=0;
            for(auto b:groups)active+=std::popcount(b);
            std::cout<<i;
            for(u v:{mode,z.n,q.pos,q.claims,u(q.close.size()),q.hits,u(q.refs.size()),q.weight,
                q.longest,q.links,q.shared,q.twins,q.wtop,q.ltop,heads+u(W.size()),heads+u(D.size()),active})std::cout<<'\t'<<v;
            std::cout<<'\n';
            for(u j=1;j<=q.longest;j++)h<<i<<'\t'<<mode<<'\t'<<j<<'\t'<<q.heights[j]<<'\t'<<groups[j]<<'\n';
        }
    }
    void print()const{
        for(u i=0;i<4;i++)for(u key:{0u,1u}){
            auto&q=key?d[i]:w[i];auto v=q.solve();
            std::cerr<<"mode "<<i<<" "<<(key?"length":"width")<<" bins "<<1+v.size()<<" equal "<<q.equal<<" witnesses";
            for(auto [a,b]:v)std::cerr<<' '<<a<<'-'<<b;
            std::cerr<<'\n';
        }
    }
};
int main(int argc,char**argv){
    assert(argc==3);
    Examples e;e.run();Pin p;
    p.h.open(argv[2]);assert(p.h);
    p.h<<"block\tmode\theight\tcount\tgroups\n";
    std::cout<<"block\tmode\traw\tdecoded\tfresh\tdefinitions\thits\trequests\tbytes\theight\tlinks\tshared\ttwins\twtop\tltop\twidthbins\tlengthbins\tgroups\n";
    each(argv[1],[&](u i,const Block&z,const Lap&,const Bytes&){p.body(i,z);});
    p.print();
}
