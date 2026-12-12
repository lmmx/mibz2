#include "count.hpp"
#include <sstream>
using namespace previous;
namespace{
int tests=0;
std::string run(const Column&c,int id,const std::string&choices){
    if(id<0&&Dense(c).period!=c.n)return {};
    Gaps q(Search(c,'W',0));
    std::ostringstream o;
    for(auto a:choices){
        Search s(c,a,0);assert(s.go()==c.n);
        auto g=q.count(s);
        if(g.calls!=s.z.asks||g.literal!=s.z.writes){
            std::cerr<<"failed "<<a<<" n "<<q.n<<" p "<<c.primary<<" r "<<q.r<<" fresh "<<s.z.writes<<" "<<g.literal<<" calls "<<s.z.asks<<" "<<g.calls<<"\n";
            for(auto&w:s.base)std::cerr<<w.symbol<<'x'<<w.end-w.begin<<' ';
            std::cerr<<'\n';std::abort();
        }
        assert(s.z.assignments+s.z.writes-s.z.wide==c.n);
        if(id<0){tests++;continue;}
        o<<id<<','<<a<<','<<q.n<<','<<q.r<<','<<g.chains<<','<<g.one<<','<<g.literal<<','<<g.calls<<','<<g.record<<','<<g.parent<<','<<g.most<<'\n';
    }
    return o.str();
}
}
int main(int argc,char**argv){
    if(argc<2)return 2;
    auto choices=argc>3?argv[3]:"WHULRDB";
    diag::synthetic([&](const Column&c){run(c,-1,choices);});
    std::cerr<<"checked "<<tests<<'\n';
    int n=argc>2?std::atoi(argv[2]):431;
    vector<std::string> result(n);
    #pragma omp parallel for schedule(dynamic)
    for(int i=0;i<n;i++){
        result[i]=run(read(stem(argv[1],i)),i,choices);
        if(i%30==0)std::cerr<<i<<'\n';
    }
    std::cout<<"i,k,n,r,chains,one,fresh,calls,record,parent,max\n";
    for(auto&s:result)std::cout<<s;
}
