#include "reflect.hpp"
#include <omp.h>
#include <sstream>
using namespace residence;
int main(int argc,char**argv){
    assert(argc==4);u workers=std::stoul(argv[3]);assert(workers<=3);
    std::ifstream f(argv[1],std::ios::binary);assert(f);
    std::ofstream masks(argv[2],std::ios::binary);assert(masks);
    std::cout<<"i\tn\tpair\tr\tk\tm1\tm2\twork\tbase\ttarget\tchanges\thash\n";
    for(u base=0;base<431;base+=18){
        u m=std::min(18u,431-base);V<Phase> jobs(m);V<std::string> lines(m);
        V<Bytes> selected(m);
        for(auto&s:jobs)s.load(f);
        #pragma omp parallel for schedule(dynamic,1) num_threads(workers)
        for(u j=0;j<m;j++){
            Reflect p;Paths ref;std::ostringstream o;
            for(u t=0;t<2;t++){
                auto path=p.settle(jobs[j],t);
                p.independent(path[12],ref);
                auto&v=selected[j];u n=v.size();
                v.resize(n+(p.n+7)/8);
                for(u i=0;i<p.n;i++)if(p.kept[i])v[n+i/8]|=1u<<(i&7);
                for(u r=0;r<path.size();r++){
                    auto z=path[r];o<<base+j;
                    for(auto v:{p.n,t,r,z.k,z.a,z.b,z.work,z.base,z.target,z.changes})o<<'\t'<<v;
                    o<<'\t'<<(r==12?z.hash:0)<<'\n';
                }
            }
            lines[j]=o.str();
        }
        for(u j=0;j<m;j++){
            u n=jobs[j].rank.size();masks.write((const char*)&n,4);
            masks.write((const char*)selected[j].data(),selected[j].size());assert(masks);
            std::cout<<lines[j];
        }
        std::cout.flush();std::cerr<<"through "<<base+m-1<<"\n";
    }
    assert(f.peek()==EOF);
}
