#include "form.hpp"
#include <sstream>
using namespace central;
namespace {
int ok=0,bad=0,partial=0,other=0;
std::string case1(const Column&c,int id,const Bytes*ref){
    diag::Dense d(c);auto expected=d.scalar(c.primary);
    std::ostringstream s;
    for(int k:{2,3,4}){
        try{
            Build b;b.load(c);b.reduce(k);
            Order x;x.collect(b);
            Code f,p;
            int n=x.widths.size();f.resize(n,x.m);p.resize(n,x.m);
            Bytes out(x.decoded+32);
            f.publish<0>(x);f.emit<false,true>(x,out.data());
            assert(expected&&d.period==c.n);
            out.resize(x.decoded);assert(out==*expected);
            p.publish<1>(x);
            assert(f.link==p.aux&&f.seed==p.seed);
            f.publish<2,true>(x);
            assert(f.link==p.link);
            std::fill(out.begin(),out.end(),0x2b);
            f.emit<true,true>(x,out.data());assert(out==*expected);
            if(id<0){ok++;continue;}
            auto crc=diag::crc(out);
            assert(ref->size()==out.size()+4&&std::equal(out.begin(),out.end(),ref->begin()+4)&&c.crc==crc);
            s<<id<<','<<k<<','<<b.edits<<','<<b.events<<','<<b.joins<<','<<x.m<<','<<n<<','<<x.text.size()-32<<','<<x.largest<<','<<f.h.pairs<<','
             <<f.h.one<<','<<f.h.same<<','<<out.size()<<','<<crc<<'\n';
        }catch(Bad&){
            assert(id<0);
            if(d.period==c.n){assert(!expected);bad++;}else other++;
        }catch(Multi&){
            assert(id<0&&d.period!=c.n);partial++;
        }catch(Large&){
            std::cerr<<"too big "<<id<<" at "<<k<<'\n';std::abort();
        }
    }
    return s.str();
}
}
int main(int argc,char**argv){
    if(argc<2)return 2;
    diag::synthetic([](const Column&c){case1(c,-1,nullptr);});
    std::cerr<<"tiny "<<ok<<" bad "<<bad<<" short "<<partial<<" early "<<other<<'\n';
    int n=argc>2?std::atoi(argv[2]):431;
    vector<std::string> all(n);
    #pragma omp parallel for schedule(dynamic)
    for(int i=0;i<n;i++){
        auto path=diag::stem(argv[1],i);
        auto ref=diag::file(path+".block");
        all[i]=case1(diag::read(path),i,&ref);
        if(i%40==0)std::cerr<<i<<'\n';
    }
    std::cout<<"i,k,edits,events,joins,visits,words,text,longest,pairs,one,same,output,crc\n";
    for(auto&s:all)std::cout<<s;
}
