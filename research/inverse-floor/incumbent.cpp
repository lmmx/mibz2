#include "incumbent.hpp"
#include <omp.h>
#include <sstream>
using namespace residence;
int main(int argc,char**argv){
    assert(argc==3);u workers=std::stoul(argv[2]);assert(workers<=3);
    std::ifstream f(argv[1],std::ios::binary);assert(f);
    std::cout<<"i\tn\td\tr\tk\tm1\tm2\twork\tbase\ttarget\tchanges\tstops\thash\n";
    for(u base=0;base<431;base+=18){
        u m=std::min(18u,431-base);V<Phase> jobs(m);V<std::string> lines(m);
        for(auto&s:jobs)s.load(f);
        #pragma omp parallel for schedule(dynamic,1) num_threads(workers)
        for(u j=0;j<m;j++){
            Promise p;Paths ref;std::ostringstream o;
            for(u d:{40,64,16,0}){
                p.init(jobs[j],d,d==16);u ceiling=inf;
                for(u r=0;r<=5;r++){
                    auto z=p.quote();assert(z.work<=ceiling);
                    if(!r||r==5)p.independent(z,ref);
                    if(r<5)p.advance(z);else z.target=z.work;
                    ceiling=z.target;
                    o<<base+j;
                    for(auto v:{p.n,d,r,z.k,z.a,z.b,z.work,z.base,z.target,z.changes,z.stops})o<<'\t'<<v;
                    o<<'\t'<<z.hash<<'\n';
                }
            }
            lines[j]=o.str();
        }
        for(auto&s:lines)std::cout<<s;
        std::cout.flush();std::cerr<<"through "<<base+m-1<<"\n";
    }
    assert(f.peek()==EOF);
}
