#include "together.hpp"
#include <sstream>
#include <omp.h>
using namespace residence;
static auto labels={12u,13u,14u,15u,16u,17u,18u,20u};
int main(int argc,char**argv){
    assert(argc==5);
    u passes=std::stoul(argv[2]),span=std::stoul(argv[3]),workers=std::stoul(argv[4]);
    assert(passes&&span&&workers<=3);
    std::ifstream input(argv[1],std::ios::binary);assert(input);
    std::cout<<"i\tn\tlambda\tpass\tdual\tcut\tm1\tm2\twork\tkept_hash\tprice_hash\n";
    for(u start=0;start<span;start+=12){
        u m=std::min(12u,span-start);
        V<Chain> group(m);
        for(auto&c:group){
            u n;input.read((char*)&n,4);assert(input);
            c.alloc(n*4);c.rows.resize(n);c.n=n;
            input.read((char*)c.rows.data(),n*4);assert(input);
        }
        V<std::string> lines(m);
        #pragma omp parallel for schedule(dynamic,1) num_threads(workers)
        for(u j=0;j<m;j++){
            Coupled t;std::ostringstream o;
            auto&c=group[j];Intervals h;h.build(c);
            for(auto d:labels){
                auto a=t.search(c,h,t.unit*d,passes);
                auto q=t.actual(c,a);
                u w=q.kept*4+q.miss1*8+q.miss2*24;
                wide hash=0;
                for(auto&v:a.at)hash=(hash*509+v.x)*509+v.y;
                assert(a.certificate<=(i64(w)+i64(d)*a.erase)*t.unit);
                o<<start+j<<'\t'<<c.n<<'\t'<<d<<'\t'<<a.pass<<'\t'<<a.certificate<<'\t'<<a.erase<<'\t'
                 <<q.miss1<<'\t'<<q.miss2<<'\t'<<w<<'\t'<<q.hash<<'\t'<<hash<<'\n';
            }
            lines[j]=o.str();
        }
        for(auto&s:lines)std::cout<<s;
        std::cout.flush();std::cerr<<"through "<<start+m-1<<"\n";
    }
    if(span==431)assert(input.peek()==EOF);
}
