#include "model.hpp"
using namespace launch;
int main(int argc,char**argv){
    if(argc!=2)return 2;
    std::ifstream f(argv[1]);
    std::array<Assign,3> summary{};
    V hist(64);
    for(int i=0;i<431;i++){
        Jobs a(f);assert(a.id==i);
        for(int j=0;j<3;j++){
            Assign x;x.issue(a,0,j);
            if(j==1)hist[x.top]++;
            auto&d=summary[j];d.top=max(d.top,x.top);d.bad+=x.bad;d.skips+=x.skips;d.moved+=x.moved;
        }
    }
    for(auto&s:summary)std::cout<<s.top<<" bad "<<s.bad<<" moved "<<s.moved<<" skipped "<<s.skips<<'\n';
    for(int i=0;i<64;i++)if(hist[i])std::cout<<i<<' '<<hist[i]<<'\n';
}
