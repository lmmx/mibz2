#include "lanes.hpp"
#include <sstream>
using namespace simultaneous;
namespace{
int tests=0;
struct Setting{int width,stride;};
std::string run(const Column&c,int id,const vector<Setting>&configs){
    Dense d(c);if(d.period!=c.n){assert(id<0);return {};}
    Bytes ref;int q=c.primary;
    do{ref.push_back(d.f[q]);q=d.psi[q];}while(q!=c.primary);
    std::ostringstream o;Counts safe{};
    for(auto a:configs)for(int mode:{0,1,2}){
        Engine e(c,'J',mode,a.stride,a.width);
        auto b=e.run();auto z=e.z;
        assert(ref==b);
        if(!safe.calls)safe=z;
        else assert(safe.calls==z.calls&&safe.closes==z.closes&&safe.hit==z.hit&&safe.published==z.published);
        if(id<0){tests++;continue;}
        o<<id<<','<<a.width<<','<<a.stride<<','<<mode<<','<<z.cuts<<','<<z.calls<<','<<z.closes<<','<<z.hit<<','<<z.other<<','<<z.published<<','
            <<z.peak<<','<<z.rounds<<','<<z.wait<<','<<z.tail<<','<<z.saved<<','<<z.attempt<<','<<z.most<<','<<z.peakbusy<<'\n';
    }
    return o.str();
}
}
int main(int argc,char**argv){
    if(argc<2)return 2;
    int n=argc>2?std::atoi(argv[2]):431;
    vector<Setting> p={{8,256},{16,64},{32,16}};
    diag::synthetic([&](const Column&c){run(c,-1,{{2,1},{8,1},{4,3}});});
    std::cerr<<"synthetic "<<tests<<'\n';
    vector<std::string> out(n);
    #pragma omp parallel for schedule(dynamic)
    for(int i=0;i<n;i++){
        out[i]=run(read(stem(argv[1],i)),i,p);
        if(i%50==0)std::cerr<<i<<'\n';
    }
    std::cout<<"i,b,s,k,cuts,calls,closes,hits,cross,keep,peak,rounds,wait,tail,admit,compete,longest,busy\n";
    for(auto&s:out)std::cout<<s;
}
