#include "forest.hpp"
#include <random>
using namespace towers;
int trials=0,co=0;
void attempt(const Atlas&g,int id=-1){
    Chart q(g);if(!q.good)return;
    Tree a(g,0,Partition(g,0)),b(g,1,Partition(g,1));
    assert(a.area==g.n-g.ports&&b.area==a.area&&a.end.size()==q.b.size()&&b.end.size()==q.b.size());
    auto x=test(g,q,a,b);
    for(auto& t:a.c)t.wide=t.wire<0;
    for(auto& t:b.c)t.wide=t.wire<0;
    auto y=test(g,q,a,b,true);
    assert(x.matched==y.matched&&x.selected[0]>=y.selected[0]);
    ++trials;co+=x.matched;
    if(id<0)return;
    std::cout<<id<<','<<g.n<<','<<g.ports<<','<<g.thick.size()<<','<<q.b.size()<<','<<q.bytes.size()<<','<<a.size()<<','<<b.size()<<','<<x.matched<<','<<x.local<<','<<x.arcs<<','<<x.both<<','<<x.both_steps<<','<<x.selected[0]<<','<<x.selected[1]<<','<<y.selected[0]<<','<<y.selected[1]<<','<<x.wide[0]<<','<<x.wide[1]<<','<<y.wide[0]<<','<<y.wide[1]<<','<<x.simples<<','<<x.mixed<<','<<x.overlap<<','<<x.back<<','<<x.none<<','<<y.overlap<<'\n';
}
Atlas build(int n,vector<Wire> z){
    Atlas g;g.n=g.ports=n;g.thick=z;
    for(auto t:z)g.ports-=t.w;
    g.order.resize(z.size());std::iota(g.order.begin(),g.order.end(),0);
    std::sort(g.order.begin(),g.order.end(),[&](int i,int j){return z[i].f<z[j].f;});
    for(int i=0;i<2;i++){
        int x=0;
        for(int j=0;j<int(z.size());j++){
            auto h=z[i?g.order[j]:j];int l=i?h.f:h.l;
            assert(x<=l);
            if(x<l)g.gap[i].push_back({x,l-x});
            x=l+h.w;
        }
        if(x<n)g.gap[i].push_back({x,n-x});
    }
    return g;
}
void synthetic(){
    diag::synthetic([](const Column&c){
        vector<Wire> z;
        for(auto r:c.runs)if(r.len>1){
            if(r.source<=c.primary&&c.primary<r.source+r.len){
                int w=c.primary-r.source;
                if(w)z.push_back({r.source,r.dest,w,r.symbol});
                if(w+1<r.len)z.push_back({r.source+w+1,r.dest+w+1,r.len-w-1,r.symbol});
            }else z.push_back({r.source,r.dest,r.len,r.symbol});
        }
        attempt(build(c.n,z));
    });
    std::mt19937 gen(92);
    for(int j=0;j<40000;j++){
        int k=gen()%19+1,n=0;
        vector<Wire> z;
        vector<int> p;
        for(int i=0;i<k;i++){
            int w=1+gen()%15;
            z.push_back({n,-1,w,int(gen()&255)});
            n+=w;p.push_back(i);
        }
        std::shuffle(p.begin(),p.end(),gen);
        int x=0;
        for(int i:p){z[i].f=x;x+=z[i].w;}
        z.erase(z.begin()+gen()%k);
        z.erase(std::remove_if(z.begin(),z.end(),[&](auto){return gen()%5==0;}),z.end());
        attempt(build(n,z));
    }
    std::cerr<<"covered "<<trials<<" synthetic examples, matched "<<co<<"\n";
}
int main(int argc,char**argv){
    synthetic();
    if(argc<2)return 0;
    std::cout<<"block,n,m,wires,bands,traced,u,v,opt,whole,arcs,overlaps,overlap_mass,max_u,rest_v,min_u,rest2_v,big_u,big_v,big2_u,big2_v,simple,mixed,joins,only_v,empty,joins2\n";
    for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
        auto p=stem(argv[1],i);auto t=Tape::load(p);Sizes b;Layout l(t,4096,b);
        attempt(l.g,i);
    }
}
