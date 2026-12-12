#include "peaks.hpp"
#include <sstream>
using namespace peaks;
namespace{
std::string run(const Column&c,int id,const std::string&keys){
    Search s(c,'R',0);Census census(s);
    Ledger g{Gaps(s)};
    int big=0;for(int i=1;i<int(g.rows.start.size());i++)big+=g.rows.start[i]-g.rows.start[i-1]>=3;
    std::ostringstream o;
    for(char k:keys){
        census.set(s,k);
        auto z=g.price(s);
        o<<id<<','<<k<<','<<s.n<<','<<s.base.size()<<','<<big<<','<<z.fresh<<','<<z.call<<','<<z.record<<','<<z.parent<<','<<z.exact<<','<<z.badA<<','<<z.badB<<'\n';
    }
    return o.str();
}
}
int main(int argc,char**argv){
    if(argc<2)return 2;
    int n=argc>2?std::atoi(argv[2]):431;
    std::string choices=argc>3?argv[3]:"RWABCDEFGHIJKLMNOPQVXYZ";
    vector<std::string> out(n);
    #pragma omp parallel for schedule(dynamic)
    for(int i=0;i<n;i++){
        out[i]=run(read(stem(argv[1],i)),i,choices);
        if(i%50==0)std::cerr<<i<<'\n';
    }
    std::cout<<"i,k,n,r,big,fresh,calls,record,parent,exact,badA,badB\n";
    for(auto&s:out)std::cout<<s;
}
