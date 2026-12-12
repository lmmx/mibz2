#include "pathpick.hpp"
#include <omp.h>
#include <sstream>
using namespace residence;
int main(int argc,char**argv){
    assert(argc==3);u workers=std::stoul(argv[2]);assert(workers<=3);
    std::ifstream input(argv[1],std::ios::binary);assert(input);
    std::cout<<"i\tn\tw\tm1\tm2\tcycles\n";
    for(u base=0;base<431;base+=18){
        u m=std::min(18u,431-base);V<Chain> group(m);V<std::string> lines(m);
        for(auto&c:group){
            u n;input.read((char*)&n,4);assert(input);
            c.alloc(n*4);c.rows.resize(n);c.n=n;
            input.read((char*)c.rows.data(),n*4);assert(input);
        }
        #pragma omp parallel for schedule(dynamic,1) num_threads(workers)
        for(u j=0;j<m;j++){
            auto&c=group[j];Paths p;std::ostringstream s;
            for(u w:{1,2,3,4,5,6,7,8,12,16,32}){
                auto a=p.optimal(c,512*w),b=p.optimal(c,4096*w);
                s<<base+j<<'\t'<<c.n<<'\t'<<w<<'\t'<<a<<'\t'<<b<<'\t'<<4*c.n+8*a+24*b<<'\n';
            }
            lines[j]=s.str();
        }
        for(auto&s:lines)std::cout<<s;
        std::cerr<<"through "<<base+m-1<<"\n";std::cout.flush();
    }
    assert(input.peek()==EOF);
}
