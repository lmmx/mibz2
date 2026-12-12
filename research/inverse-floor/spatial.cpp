#include "spatial.hpp"
#include <chrono>
using namespace spatial;
int main(int argc,char**argv){
    assert(argc==2);
    Bytes work;Lookup e;Horizon h;
    std::cout<<"block\tgroup\tfirst\tlast\tinside\toutside\torders0\torders1\ttested0\ttested1\tmoves\tus\ttwists\tsingle\tbyte8\tbyte16\tbyte32\tbyte64\tbyte256\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&data){
        if(i!=1&&i!=3&&i!=5&&i!=7&&i!=9&&i!=270)return;
        if(work.empty())work=data;
        auto all=prepare(z,l);
        h.reset(z);u hit=0;wide total=0;
        while(h.next(all)){
            auto&v=h.p;
            auto t=std::chrono::steady_clock::now();
            bool found=e.trial(h,l);
            auto elapsed=std::chrono::duration_cast<std::chrono::microseconds>(std::chrono::steady_clock::now()-t).count();
            total+=elapsed;
            std::cout<<i;
            for(u x:{h.accept,v.lo,v.hi,u(v.take[0].size()),u(v.take[1].size()),h.volume[0],h.volume[1],
                e.tested[0],e.tested[1],e.moves,u(elapsed)})std::cout<<'\t'<<x;
            if(found){
                auto chosen=e.selected(v);
                auto alt=altered(z,chosen,work);
                assert(!std::memcmp(data.data()+z.beg/8,work.data()+z.beg/8,v.lo-z.beg/8));
                assert(!std::memcmp(data.data()+v.hi+1,work.data()+v.hi+1,(z.end+7)/8-v.hi-1));
                Lap q;q.trace(alt);assert(l.decoded.size()==q.decoded.size()&&q.decoded!=l.decoded);
                std::cout<<'\t'<<chosen.size();
                u n=l.decoded.size();
                for(u k:{1,8,16,32,64,256}){
                    u d=0;
                    for(u j=0;j<n;j+=k)
                        d+=!!std::memcmp(l.decoded.data()+j,q.decoded.data()+j,std::min(k,n-j));
                    std::cout<<'\t'<<d;
                }
                std::memcpy(work.data()+v.lo,data.data()+v.lo,v.hi+1-v.lo);hit++;
            }else std::cout<<"\t0\t0\t0\t0\t0\t0\t0";
            std::cout<<'\n';
        }
        assert(work==data);
        std::cerr<<"block "<<i<<" grouped "<<h.accept<<" hit "<<hit<<" skipped "<<h.skip<<" search_us "<<total<<'\n';
    });
}
