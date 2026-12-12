#include "twins.hpp"
using namespace twins;
struct Meter{
    std::mt19937 gen{7687867};
    Bytes copy;
    void body(u i,const Block&z,const Lap&l,const Bytes&data){
        if(z.n<=450000)return;
        u prior=0;
        auto all=candidates(z,l,&prior);
        auto run=[&](u j){
            Bytes busy(z.symbol.size());
            V<Twist> chosen;
            u missing=0,changed=0,flips=0,left=0,right=0,other=0,cross=0,out=0,spare=0;
            std::array<u,3> local{},lines{},same{};
            std::array<V<u>,3> used;
            V<std::pair<u,u>> ranges;
            for(auto&h:all){
                if(!h.clear(busy))continue;
                h.take(busy);chosen.push_back(h);
                missing+=h.t==inf;
                for(u k=0;k<3;k++)changed+=h.key[k]!=inf&&h.val[k]!=z.symbol[h.key[k]];
                h.bits(z,[&](u){flips++;});
                auto [lo,hi]=h.limits(z);
                bool in=h.a>=z.n/2||h.c<z.n/2;
                if(h.a>=z.n/2)right++;
                else if(h.c<z.n/2)left++;
                else other++;
                ranges.emplace_back(h.c-h.a,h.a);
                for(u k=0;k<3;k++){
                    u length=std::array<u,3>{64,256,512}[k];
                    if(lo/length==hi/length){
                        local[k]++;same[k]+=in;
                        used[k].push_back(lo/length);
                    }
                }
            }
            for(u k=0;k<3;k++){
                auto&v=used[k];std::sort(v.begin(),v.end());
                lines[k]=std::unique(v.begin(),v.end())-v.begin();
            }
            std::sort(ranges.begin(),ranges.end());
            for(u t=1;t<ranges.size();t++){
                auto [d,y]=ranges[t];
                for(u k=t;k&&ranges[k-1].first==d;k--){
                    u gap=y-ranges[k-1].second;
                    if(gap>=d)break;
                    cross++;out+=2*gap;spare+=gap<=128;
                }
            }
            if(copy.empty())copy=data;
            auto a=altered(z,chosen,copy);u hits=0;
            for(u y=z.beg/8;y<=(z.end-1)/8;y++){
                hits+=std::popcount(u(data[y]^copy[y]));copy[y]=data[y];
            }
            assert(hits==flips&&a.n==z.n);
            std::cout<<i;
            for(u v:{j,z.n,z.end-z.beg,u(z.runs.size()),prior,u(all.size()),u(chosen.size()),missing,
                     changed,flips,left,right,other,cross,out,spare})std::cout<<'\t'<<v;
            for(auto&a:{local,lines,same})for(u v:a)std::cout<<'\t'<<v;
            std::cout<<'\n';
        };
        run(0);
        std::reverse(all.begin(),all.end());run(1);
        for(u j=2;j<5;j++){std::shuffle(all.begin(),all.end(),gen);run(j);}
    }
};
int main(int argc,char**argv){
    assert(argc==2);
    std::cout<<"block\torder\tn\tbits\truns\tprior\tall\tchosen\tnorepair\tcodes\tflips\tleft\tright\tother\tcross\tout\tshort";
    for(auto t:{"inside","cells","halves"})for(u j:{8,32,64})std::cout<<'\t'<<t<<j;
    std::cout<<'\n';
    Meter h;
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&data){h.body(i,z,l,data);});
}
