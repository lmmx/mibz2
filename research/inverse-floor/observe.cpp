#define RAGGED_NO_MAIN
#include "ragged.cpp"
#include "observe.hpp"
namespace experiment{
struct Observer{
    Work w;
    static constexpr const char*names[]={"carry","eight","sixteen","thirtytwo","joint"};
    template<int M>
    void one(const Pack&p,Time&c){
        auto t=Clock::now();
        if constexpr(M==4){
            auto r=observe::read<16,true>(p);
            assert(r.crc==p.crc);c.sum+=r.sum;
            c.elapsed+=ns(t,Clock::now());
        }else{
            auto&cache=w.cache;
            u size=p.logical.size();
            if(cache.size()<size)cache.resize(size);
            for(u j=0;j<size;j++){
                u a=p.ends[j],n=p.ends[j+1]-a;
                cache[j].data=residue(p.loan.data()+a,n);
            }
            Poly v=tab.start;
            for(u j=0;j<size;j++)v=plus(shift(v,p.logical[j].len),cache[p.ids[j]].data);
            assert(~finish(v)==p.crc);
            auto a=Clock::now();
            if constexpr(M==0)c.sum+=p.fold();
            else c.sum+=observe::read<(4<<M)>(p).sum;
            auto b=Clock::now();c.elapsed+=ns(t,b);c.verify+=ns(t,a);c.fold+=ns(a,b);
        }
    }
    void run(u rounds){
        for(u i=0;i<5;i++){
            auto&x=w.panel[i];
            wide surplus[3]{};
            for(auto&p:x.blocks){
                p.loan.resize(p.count+31,0);x.sum+=p.fold();
                u left=p.count&~7u;
                for(auto q:p.logical){
                    u n=std::min(q.len,left);left-=n;
                    for(u k=0;k<3;k++)surplus[k]+=(-n)&((8u<<k)-1);
                }
            }
            assert(x.sum*4==(i==2?12245547841548739912ULL:2207528678264994632ULL));
            std::cerr<<Work::kinds[i]<<" surplus8 "<<surplus[0]<<" surplus16 "<<surplus[1]
                <<" surplus32 "<<surplus[2]<<" guard "<<x.blocks.size()*31<<"\n";
        }
        std::cout<<"round\tshape\tpos\tmode\tcrc_ns\tfold_ns\ttotal_ns\tfold4\n";
        for(u r=0;r<=rounds;r++)for(u j=0;j<5;j++)for(u k=0;k<5;k++){
            u shape=(j+r)%5,m=(r+2*k+shape)%5;
            auto&x=w.panel[shape];Time c;
            for(auto&p:x.blocks)switch(m){
                case 0:one<0>(p,c);break;
                case 1:one<1>(p,c);break;
                case 2:one<2>(p,c);break;
                case 3:one<3>(p,c);break;
                case 4:one<4>(p,c);break;
            }
            assert(c.sum==x.sum);
            std::cout<<r<<'\t'<<Work::kinds[shape]<<'\t'<<k<<'\t'<<names[m]<<'\t'
                <<c.verify<<'\t'<<c.fold<<'\t'<<c.elapsed<<'\t'<<c.sum*4<<'\n';
            std::cout.flush();
        }
    }
};
}
int main(int argc,char**argv){
    using namespace experiment;
    assert(argc==4);Observer t;
    std::ifstream f(argv[2],std::ios::binary);assert(f);
    Bytes alt((std::istreambuf_iterator<char>(f)),{});
    each(argv[1],[&](u,const Block&z,const Lap&l,const Bytes&){t.w.add(z,l,alt);});
    t.run(std::stoul(argv[3]));
}
