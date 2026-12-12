#include "peaks.hpp"
#include <sstream>
using namespace peaks;
namespace{
int count=0;
std::string run(const Column&c,int id,const std::string&keys){
    Dense d(c);Bytes ref;
    int x=c.primary;
    do{ref.push_back(d.f[x]);x=d.psi[x];}while(x!=c.primary);
    Search seed(c,'R',0);Census census(seed);
    if(id<0){
        Gaps g(seed);
        vector<Contact> m(seed.base.size());
        for(int i=0;i<c.n;i++)if(g.inner[i]){
            m[g.owner[i]].a+=!g.arrive[i];
            m[g.owner[i]].b+=!g.inner[g.link[i]];
        }
        for(int i=0;i<int(m.size());i++)assert(m[i].a==census.m[i].a&&m[i].b==census.m[i].b);
    }
    std::ostringstream o;
    for(char k:keys)for(int t:{0,1}){
        auto s=seed;s.lazy=t;
        census.set(s,k);
        int got=s.go();const auto&z=s.z;
        assert(got==d.period&&std::equal(ref.begin(),ref.end(),s.out.begin()));
        if(!t&&d.period==c.n){
            auto a=Ledger(Gaps(s)).price(s);
            assert(a.fresh==z.writes&&a.call==z.asks);
        }
        if(id<0){count++;continue;}
        assert(got==c.n);
        o<<id<<','<<k<<','<<t<<','<<s.n<<','<<s.base.size()<<','<<z.writes<<','<<z.asks<<','<<z.reuse<<','<<z.cover
            <<','<<z.wide<<','<<z.solo<<','<<z.assignments<<','<<z.bound<<','<<z.peak<<','<<z.longCalls<<','<<z.longBytes<<','<<z.longest<<'\n';
    }
    return o.str();
}
}
int main(int argc,char**argv){
    if(argc<2)return 2;
    int n=argc>2?std::atoi(argv[2]):431;
    std::string choices=argc>3?argv[3]:"JIM";
    diag::synthetic([&](const Column&c){run(c,-1,choices);});
    std::cerr<<"synthetic "<<count<<'\n';
    vector<std::string> out(n);
    #pragma omp parallel for schedule(dynamic)
    for(int i=0;i<n;i++){
        out[i]=run(read(stem(argv[1],i)),i,choices);
        if(i%50==0)std::cerr<<i<<'\n';
    }
    std::cout<<"i,k,t,n,r,fresh,calls,copy,bytes,stored,single,fill,over,depth,long,coverage,max\n";
    for(auto&s:out)std::cout<<s;
}
