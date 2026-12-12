#include "pricing.hpp"
#include <omp.h>
using namespace residence;
int main(int argc,char**argv){
    assert(argc==4);u workers=std::stoul(argv[3]);assert(workers<=3);
    std::ifstream input(argv[1],std::ios::binary);assert(input);
    std::ofstream file(argv[2],std::ios::binary);assert(file);
    std::cout<<"i\tn\tlines\tpass\tgroups\tmulti\tdust\tloss\ttotal\trent\tdual\n";
    for(u base=0;base<431;base+=18){
        u m=std::min(18u,431-base);V<Chain> group(m);V<Weights> work(m);
        for(auto&c:group){
            u n;input.read((char*)&n,4);assert(input);
            c.alloc(n*4);c.rows.resize(n);c.n=n;
            input.read((char*)c.rows.data(),n*4);assert(input);
        }
        #pragma omp parallel for schedule(dynamic,1) num_threads(workers)
        for(u j=0;j<m;j++){
            Coupled t;Intervals h;auto&c=group[j];h.build(c);
            work[j].make(c,t.search(c,h,16*1024,18));
        }
        for(u j=0;j<m;j++){
            auto&x=work[j];auto&c=group[j];
            std::cout<<base+j<<'\t'<<c.n<<'\t'<<c.lines<<'\t'<<x.passes<<'\t'<<x.groups<<'\t'<<x.edges<<'\t'
                     <<x.dust<<'\t'<<x.loss<<'\t'<<x.total<<'\t'<<x.rent<<'\t'<<x.total-x.rent<<'\n';
            file.write((const char*)&c.n,4);file.write((const char*)x.tape.data(),c.n*2);assert(file);
        }
        std::cout.flush();std::cerr<<"through "<<base+m-1<<"\n";
    }
    assert(input.peek()==EOF);
}
