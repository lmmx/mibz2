#include "canopies.hpp"
#include <sstream>
using namespace trees2;
namespace {
int tested=0,multi=0,steps=0;
std::string run(const Column&c,int id,int cap){
    diag::Dense d(c);
    GraphInput a;a.load(c);
    std::ostringstream out;
    for(int option:{0,1}){
        Level x;Grammar g;
        if(option)x.ports(a);else x.strips(a);
        int count=x.check(d,c.primary,g);
        assert(count==d.period);
        int n0=c.n;
        for(int k=0;k<cap;k++){
            Round r(x,g);r.build();auto&y=r.y;
            auto&z=r.z;
            int n=y.mass();
            int t=y.check(d,c.primary,g);
            assert(n<=n0&&t<=count);
            if(d.period==c.n)assert(n==t&&!z.rings);
            bool stop=y.arcs()==x.arcs()||n==1;
            if(id<0)steps++;
            else out<<id<<','<<c.n<<','<<option<<','<<k<<','<<n0<<','<<x.arcs()<<','<<z.groups<<','<<z.ties<<','<<z.merges<<','<<z.forks<<','<<z.mixes
                <<','<<z.peaks<<','<<z.leaves<<','<<n<<','<<z.peak_width<<','<<z.mixed_width<<','<<z.height<<','<<z.tree_steps<<','<<z.split_cost
                <<','<<y.bytes(g)<<','<<g.pairs.size()<<','<<stop<<'\n';
            if(stop)break;
            n0=n;count=t;
            x=std::move(y);
        }
        if(id<0){tested++;multi+=d.period<c.n;}
    }
    return out.str();
}
}
int main(int argc,char**argv){
    if(argc<2)return 2;
    diag::synthetic([](const Column&c){run(c,-1,256);});
    std::cerr<<"tiny "<<tested<<" with_short_period "<<multi<<" rounds "<<steps<<'\n';
    int n=argc>2?std::atoi(argv[2]):431;
    int cap=argc>3?std::atoi(argv[3]):256;
    vector<std::string> all(n);
    #pragma omp parallel for schedule(dynamic)
    for(int i=0;i<n;i++){
        all[i]=run(diag::read(diag::stem(argv[1],i)),i,cap);
        if(i%40==0)std::cerr<<i<<'\n';
    }
    std::cout<<"id,n,mode,k,before,arcs,groups,ties,merge,fork,mix,peak,after,mass,pm,mm,height,paths,split,bytes,joins,stop\n";
    for(auto&t:all)std::cout<<t;
}
