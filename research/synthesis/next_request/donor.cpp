#include "donor.hpp"
using namespace exposed;
int tests=0;
static std::string solve(const Column&c,int id){
    GraphInput a;a.load(c);Graph g(a);
    Search<Donors> r(a,g);
    r.action.init(r.end,g.n);
    int k=r.serve();
    diag::Dense d(c);auto b=r.action.out;
    assert(k==d.period&&int(b.size())==k);
    int x=c.primary;for(auto v:b){assert(d.f[x]==v);x=d.psi[x];}
    if(id<0){tests++;return {};}
    assert(k==c.n);
    auto&z=r.action.z;
    assert(z.direct==g.r);
    std::ostringstream s;
    s<<id<<','<<k<<','<<z.direct<<','<<z.disjoint<<','<<z.left<<','<<z.right<<','<<z.leftWords<<','<<z.rightWords<<','<<z.atomic<<','<<z.pair<<','<<z.triple<<','<<z.copies<<','<<z.reuse<<','<<z.used<<','<<z.longCopies<<','<<z.cover<<','<<z.longest<<','<<z.peak<<'\n';
    return s.str();
}
int main(int argc,char**argv){
    if(argc<2)return 2;
    diag::synthetic([](const Column&c){solve(c,-1);});
    std::cerr<<"small "<<tests<<'\n';
    int n=argc>2?std::atoi(argv[2]):431;
    vector<std::string> all(n);
    #pragma omp parallel for schedule(dynamic)
    for(int i=0;i<n;i++){
        all[i]=solve(diag::read(diag::stem(argv[1],i)),i);
        if(i%50==0)std::cerr<<i<<'\n';
    }
    std::cout<<"i,n,direct,apart,left,right,lb,rb,atom,pair,triple,copies,reuse,used,long,cover,max,peak\n";
    for(auto&s:all)std::cout<<s;
}
