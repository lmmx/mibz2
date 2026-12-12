#include "query.hpp"
#include <sstream>
using namespace previous;
namespace{
int count=0;
std::string trial(const Column&c,int id,const std::string&choices){
    Dense d(c);Bytes ref;
    int q=c.primary;
    do{ref.push_back(d.f[q]);q=d.psi[q];}while(q!=c.primary);
    std::ostringstream o;
    for(char key:choices)for(int policy:{0,1}){
        Search x(c,key,policy);int period=x.go();
        if(period!=d.period||!std::equal(ref.begin(),ref.end(),x.out.begin())){
            std::cerr<<"mismatch "<<id<<' '<<key<<' '<<policy<<' '<<c.primary<<' '<<c.n<<'\n';
            std::abort();
        }
        auto&z=x.z;
        if(id<0){count++;continue;}
        assert(period==c.n);
        o<<id<<','<<key<<','<<policy<<','<<c.n<<','<<x.base.size()<<','<<z.asks<<','<<z.writes<<','<<z.reuse<<','<<z.cover<<','
            <<z.wide<<','<<z.solo<<','<<z.assignments<<','<<z.bound<<','<<z.peak<<','<<z.longCalls<<','<<z.longBytes<<','<<z.longest<<'\n';
    }
    return o.str();
}
}
int main(int argc,char**argv){
    if(argc<2)return 2;
    std::string plan=argc>3?argv[3]:"WHULRDB";
    diag::synthetic([&](const Column&c){trial(c,-1,plan);});
    std::cerr<<"synthetic "<<count<<'\n';
    int n=argc>2?std::atoi(argv[2]):431;
    vector<std::string> results(n);
    #pragma omp parallel for schedule(dynamic)
    for(int i=0;i<n;i++){
        results[i]=trial(read(stem(argv[1],i)),i,plan);
        if(i%30==0)std::cerr<<i<<'\n';
    }
    std::cout<<"i,k,lazy,n,strips,calls,fresh,copy,bytes,stored,single,fill,over,peak,long,coverage,longest\n";
    for(auto&s:results)std::cout<<s;
}
