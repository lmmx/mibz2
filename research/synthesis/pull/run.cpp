#include "pull.hpp"
#include <sstream>
using namespace pull;
static std::string check(const Column&c,int i){
    GraphInput a;a.load(c);
    Engine p(a);auto raw=p.run();p.verify(c,raw);
    if(i<0)return {};
    auto &v=p.z;
    std::ostringstream o;
    o<<i<<','<<c.n<<','<<p.g.r<<','<<p.g.arcs.size()<<','<<v.cuts<<','<<v.writes<<','<<v.closed<<','<<v.updates<<','<<v.copies
     <<','<<v.peak<<','<<v.moves<<','<<v.pulls<<','<<v.waiting<<','<<v.nonhead<<','<<v.first<<','<<v.longest<<','<<v.largetext
     <<','<<v.initial<<','<<v.early<<','<<v.event<<','<<p.names.probes<<','<<p.names.furthest<<','<<v.ready<<'\n';
    return o.str();
}
int main(int argc,char**argv){
    if(argc<2)return 2;
    int count=0;
    diag::synthetic([&](const Column&c){check(c,-1);count++;});
    std::cerr<<"tiny "<<count<<'\n';
    int n=argc>2?std::atoi(argv[2]):431;
    std::cout<<"id,n,r,e,cuts,live,words,appends,copy,active,moved,reads,miss,interior,first,worst,maxlen,initial,early,total,probes,furthest,ready\n";
    vector<std::string> rows(n);
    #pragma omp parallel for schedule(dynamic)
    for(int i=0;i<n;i++){
        rows[i]=check(diag::read(diag::stem(argv[1],i)),i);if(i%40==0)std::cerr<<i<<'\n';
    }
    for(auto&s:rows)std::cout<<s;
}
