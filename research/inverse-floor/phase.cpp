#include "phase.hpp"
#include <sstream>
#include <omp.h>
using namespace residence;
int main(int argc,char**argv){
    assert(argc==4);u workers=std::stoul(argv[3]);assert(workers<=3);
    {
        std::ofstream out(argv[2],std::ios::binary);
        Phase a;
        each(argv[1],[&](u,const Block&z,const Lap&l,const Bytes&){a.read(z,l);a.save(out);});
    }
    std::ifstream f(argv[2],std::ios::binary);assert(f);
    std::cout<<"i\tname\tw\tn\tanchors\tk\tsegments\tactive\tslots\ta\tb\twork\ta2\tb2\twork2\n";
    for(u base=0;base<431;base+=18){
        u m=std::min(18u,431-base);V<Phase> group(m);V<std::string> lines(m);
        for(auto&a:group)a.load(f);
        #pragma omp parallel for schedule(dynamic,1) num_threads(workers)
        for(u j=0;j<m;j++){
            std::ostringstream out;
            group[j].trials([&](const std::string&name,Phase::Trial r){
                out<<base+j<<'\t'<<name;
                for(u v:{r.w,r.n,r.anchors,r.k,r.segments,r.active,r.slots})out<<'\t'<<v;
                for(u k=0;k<2;k++)out<<'\t'<<r.m1[k]<<'\t'<<r.m2[k]<<'\t'<<r.work[k];
                out<<'\n';
            });
            lines[j]=out.str();
        }
        for(auto&s:lines)std::cout<<s;
        std::cout.flush();std::cerr<<"through "<<base+m-1<<"\n";
    }
    assert(f.peek()==EOF);
}
