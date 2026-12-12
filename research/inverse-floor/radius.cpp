#include "radius.hpp"
#include <sstream>
#include <omp.h>
using namespace residence;
int main(int argc,char**argv){
    assert(argc==4);
    std::ifstream f(argv[1],std::ios::binary),g(argv[2],std::ios::binary);
    assert(f&&g);u workers=std::stoul(argv[3]);assert(workers<=3);
    std::cout<<"i\tn\tw\tkind\tphase\tcount\tm1\tm2\twork\tsum\thash\n";
    for(u base=0;base<431;base+=18){
        u m=std::min(18u,431-base);
        V<Chain> chains(m);V<Radius> opt(m);V<std::string> out(m);
        for(u i=0;i<m;i++){
            u n,y;auto&c=chains[i];auto&v=opt[i].arm;
            f.read((char*)&n,4);g.read((char*)&y,4);assert(f&&g&&n==y);
            c.alloc(n*4);c.rows.resize(n);c.n=n;v.price.resize(n);
            f.read((char*)c.rows.data(),n*4);g.read((char*)v.price.data(),n*2);assert(f&&g);
        }
        #pragma omp parallel for schedule(dynamic,1) num_threads(workers)
        for(u i=0;i<m;i++){
            auto&c=chains[i];auto&v=opt[i];std::ostringstream o;
            for(u w:{1,2,3,4,5,6,7,8,12,16,32}){
                auto bound=v.place(w);
                auto emit=[&](u type,const Radius::Choice&r){
                    o<<base+i;
                    for(auto val:{c.n,w,type,r.phase,r.count,r.m1,r.m2,r.work})o<<'\t'<<val;
                    o<<'\t'<<r.sum<<'\t'<<r.hash<<'\n';
                };
                auto varying=v.price(c,w,w);assert(varying.sum==bound);
                auto fixed=v.price(c,w,0),best=fixed;
                for(u phase=1;phase<w;phase++){
                    auto q=v.price(c,w,phase);
                    assert(q.sum>=bound);
                    if(q.work<best.work)best=q;
                }
                assert(fixed.sum>=bound);
                emit(0,varying);emit(1,fixed);emit(2,best);
            }
            out[i]=o.str();
        }
        for(auto&s:out)std::cout<<s;
        std::cout.flush();std::cerr<<"through "<<base+m-1<<"\n";
    }
    assert(f.peek()==EOF&&g.peek()==EOF);
}
