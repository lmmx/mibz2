#include <algorithm>
#include <array>
#include <iostream>
#include <cassert>
#include <tuple>
#include <cstdint>
#include <random>
#include <cmath>
using u=std::uint32_t;
using wide=std::uint64_t;
constexpr u K=10,N=1800,target=411431400;
struct Job {u w,n,c;};
struct Result{
    u peak=0,dispatch=0,wait=0;wide dispersion=0;
    auto score()const{return std::tuple(peak,wait,dispersion);}
    bool operator<(const Result&o)const{return score()<o.score();}
};
struct Test{
    int n=0;
    std::array<Job,N> a;
    u total=0,final=0;
    int lane[N],greedy[N],cyclic[N],base[N];
    Result price(const int*ass,bool print=false){
        u e[K]{},free0[K]{},free1[K]{};
        u s=0;wide idle=0;
        for(int j=0;j<n;j++){
            auto k=ass[j];
            auto start=std::max(e[k],free0[k]);
            idle+=start-e[k];
            e[k]=start+a[j].w;
            s=std::max(s,e[k])+a[j].c;
            free0[k]=free1[k];free1[k]=s;
        }
        wide dispersion=0;
        for(u x:e){wide t=x<total?total-x:x-total;dispersion+=t*t;}
        assert(idle<1ULL<<32);
        if(print){
            for(int i=0;i<n;i++)std::cout<<ass[i];
            std::cout<<'\n';
        }
        return {s,*std::max_element(e,e+K),u(idle),dispersion};
    }
    Result select(bool retime){
        u e[K]{},free0[K]{},free1[K]{};
        u s=0;
        for(int j=0;j<n;j++){
            int best=0;
            auto cost=[&](int k){
                return retime?std::max(e[k],free0[k]):e[k];
            };
            for(int k=1;k<int(K);k++)if(cost(k)<cost(best))best=k;
            greedy[j]=best;
            e[best]=cost(best)+a[j].w;
            s=std::max(s,e[best])+a[j].c;
            free0[best]=free1[best];free1[best]=s;
        }
        return price(greedy);
    }
    int rounds=0;
    Result adjust(int distance,int count){
        Result best=price(lane);
        for(int step=0;step<count;step++){
            int ii=-1,jj=-1;
            for(int i=0;i<n;i++){
                if(a[i].n<450000)continue;
                for(int j=std::min(n,i+distance+1);--j>i;){
                    if(lane[i]==lane[j]||a[j].n<450000)continue;
                    std::swap(lane[i],lane[j]);auto z=price(lane);std::swap(lane[i],lane[j]);
                    if(z<best){ii=i;jj=j;best=z;}
                }
            }
            if(ii<0)break;
            std::swap(lane[ii],lane[jj]);rounds++;
            if(best.peak<=target&&best.wait<=10000)break;
        }
        return best;
    }
    void run(int variant){
        for(int j=0;j<n;j++)cyclic[j]=j%K;
        for(u d:{0,64,32,16,8,4,3,2}){
            for(int j=0;j<n;j++)a[j].c=d?(a[j].n+d-1)/d:0;
            auto c=price(cyclic);
            auto g=select(false);std::copy_n(greedy,n,lane);
            auto q=select(true);
            if(q<g)std::copy_n(greedy,n,lane);
            if(d&&price(base)<price(lane))std::copy_n(base,n,lane);
            rounds=0;
            auto h=adjust(12,6);
            if(h.peak>target&&d!=2)h=adjust(32,4);
            if(!d)std::copy_n(lane,n,base);
            std::cout<<variant<<'\t'<<d<<'\t'<<n<<'\t'<<total;
            for(auto z:{c,g,q,h})std::cout<<'\t'<<z.peak<<'\t'<<z.dispatch<<'\t'<<z.wait;
            std::cout<<'\t'<<rounds<<'\t';price(lane,true);
            std::cout.flush();
        }
    }
};
int main(){
    std::cout<<"mode\tB\tgroups\tmean";
    for(auto tag:{"cyc","fifo","ready","opt"})
        for(auto key:{"done","send","idle"})std::cout<<'\t'<<tag<<'_'<<key;
    std::cout<<"\tsteps\tassignment\n";
    for(int variant:{0,1}){
        Test t{};
        wide total=0;
        u owed=0,bytes=0;
        for(u i=0;i<1724;i++){
            u w,n;std::cin>>w>>n;assert(std::cin);
            total+=w;owed+=w;bytes+=n;
            if(bytes>=450000||i==1723){
                t.a[t.n++]={owed,bytes,0};owed=bytes=0;
            }
        }
        t.total=(total+9)/K;
        t.run(variant);
    }
}
