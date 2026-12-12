#pragma once
#include <random>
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
