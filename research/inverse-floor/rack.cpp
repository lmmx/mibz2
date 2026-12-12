#include "rack.hpp"
#include <omp.h>
#include <sstream>
using namespace racks;
struct Job{
    Phase p;Bytes mask;
    std::string run(u i){
        racks::Trial t;std::ostringstream out;
        for(u r=0;r<3;r++){
            t.select(p,mask,r);
            t.before();
            for(u how=0;how<3;how++)for(u cap=1;cap<=4;cap++)t.record(cap,how,i,r,out);
        }
        return out.str();
    }
};
int main(int argc,char**argv){
    assert(argc==3);
    std::ifstream a(argv[1],std::ios::binary),b(argv[2],std::ios::binary);
    std::cout<<"i\trule\thow\tcap\tn\tk\tlines\theads\tlower\tclasses\tfloor\tpadding\tchanges\trepeat\tone\tjoint\tm1\tm2\twork\n";
    for(u first=0;first<431;first+=12){
        auto c=std::min(12u,431-first);V<Job> rows(c);V<std::string> out(c);
        for(auto&x:rows){
            x.p.load(a);u n;b.read((char*)&n,4);assert(b&&x.p.raw.size()==n);
            x.mask.resize((n+7)/8);b.read((char*)x.mask.data(),x.mask.size());assert(b);
        }
        #pragma omp parallel for num_threads(3) schedule(dynamic)
        for(u j=0;j<c;j++)out[j]=rows[j].run(first+j);
        for(auto&s:out)std::cout<<s;
        std::cerr<<"through "<<first+c-1<<"\n";
    }
    assert(a.peek()==EOF&&b.peek()==EOF);
}
