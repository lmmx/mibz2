#include "gaps.hpp"
#include <sstream>
using namespace closing;
static std::string test(const Column&c,int index,const std::string&path=""){
    diag::Dense d(c);
    GraphInput a;a.load(c);
    std::ostringstream o;
    for(bool rev:{false,true}){
        closing::Reader r(a);
        if(rev)r.run<true>();else r.run<false>();
        Gaps xg(r);
        auto v=r.p.raw(c.n);
        int y=c.primary;
        for(auto b:v){assert(b==d.f[y]);y=d.psi[y];}
        int period=0,x=r.p.start;
        do{
            auto m=r.p.route[x];
            period+=int(r.p.spell[m.record].size());x=m.next;
        }while(x!=r.p.start);
        assert(period==d.period);
        if(index<0)continue;
        auto decoded=d.scalar(c.primary);
        assert(decoded);
        auto out=diag::file(path+".block");
        assert(out.size()==4+decoded->size()&&std::equal(out.begin()+4,out.end(),decoded->begin()));
        auto &z=r.z;
        o<<index<<','<<rev<<','<<c.n<<','<<z.frames<<','<<r.g.arcs.size()<<','<<z.depth<<','<<z.cuts
            <<','<<z.visits<<','<<z.closed<<','<<z.clones<<','<<z.adds<<','<<z.copies<<','<<z.names<<','<<z.maxlen
            <<','<<z.peak<<','<<z.self<<','<<period<<','<<diag::crc(*decoded)<<','<<xg.rings<<','<<xg.maximum<<','<<xg.many<<'\n';
    }
    return o.str();
}
int main(int argc,char**argv){
    if(argc<2)return 2;
    int cases=0;
    diag::synthetic([&](const Column&c){test(c,-1);cases++;});
    std::cerr<<"arbitrary "<<cases<<"\n";
    int n=argc>2?std::atoi(argv[2]):431;
    std::cout<<"block,rev,n,r,arc,depth,cuts,live,words,split,add,copy,cap,maxlen,peak,self,period,crc,rings,chain,repeat\n";
    vector<std::string> results(n);
    #pragma omp parallel for schedule(dynamic)
    for(int i=0;i<n;i++){
        auto path=diag::stem(argv[1],i);
        results[i]=test(diag::read(path),i,path);
        if(i%30==0)std::cerr<<i<<'\n';
    }
    for(auto&s:results)std::cout<<s;
}
