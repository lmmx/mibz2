#include "pathpick.hpp"
#include <sstream>
#include <omp.h>
using namespace residence;
int main(int argc,char**argv){
    assert(argc==4);
    std::ifstream f(argv[1],std::ios::binary),g(argv[2],std::ios::binary);
    assert(f&&g);u workers=std::stoul(argv[3]);assert(workers<=3);
    std::cout<<"i\tn\tlambda\ttoll\tcut\tpieces\tpeak\tm1\tm2\twork\tgain\tkept_hash\n";
    for(u base=0;base<431;base+=18){
        u m=std::min(18u,431-base);
        V<Chain> chains(m);V<Paths> opt(m);V<std::string> out(m);
        for(u i=0;i<m;i++){
            u n,y;auto&c=chains[i];auto&v=opt[i];
            f.read((char*)&n,4);g.read((char*)&y,4);assert(f&&g&&n==y);
            c.alloc(n*4);c.rows.resize(n);c.n=n;v.price.resize(n);
            f.read((char*)c.rows.data(),n*4);g.read((char*)v.price.data(),n*2);assert(f&&g);
        }
        #pragma omp parallel for schedule(dynamic,1) num_threads(workers)
        for(u i=0;i<m;i++){
            auto&c=chains[i];auto&v=opt[i];
            std::ostringstream o;
            for(u p=12;p<=18;p++)for(u q:{0,1,4,16,64,256,512,1024}){
                auto r=v.result(c,p*1024,q*1024);
                o<<base+i;
                for(auto x:{c.n,p,q,r.erased,r.runs,r.peak,r.m1,r.m2,r.work})o<<'\t'<<x;
                o<<'\t'<<r.gain<<'\t'<<r.hash<<'\n';
            }
            out[i]=o.str();
        }
        for(auto&s:out)std::cout<<s;
        std::cout.flush();std::cerr<<"through "<<base+m-1<<"\n";
    }
    assert(f.peek()==EOF&&g.peek()==EOF);
}
