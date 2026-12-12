#include "sum.hpp"
#include <chrono>
using namespace sums;
inline L now(){return std::chrono::duration_cast<std::chrono::nanoseconds>(std::chrono::steady_clock::now().time_since_epoch()).count();}
void time_it(U*x,U*k,const Data&d,int id,int r,int a,W target){
    bool flag=covered(d);int u=!flag&&a>=2?(a>=4?0:1):a;
    L t1=now();
    switch(u){
        case 0:construct<0>(d,k,x);break;
        case 1:construct<0>(d,k,row);break;
        case 2:construct<1>(d,k,row);break;
        case 3:construct<2>(d,k,row);break;
        case 4:construct<2>(d,k,x);break;
        case 5:construct<1>(d,k,x);break;
    }
    L t2=now();W z=0;
    switch(u){
        case 0:z=use(Normal{x,size_t(d.mark)},d.m);break;
        case 1:z=use(Fixed{size_t(d.mark)},d.m);break;
        case 2:case 3:z=use(Add<false>(d.mark,row),d.m);break;
        case 4:case 5:z=use(Add<true>(d.mark,x),d.m);break;
    }
    L t3=now();assert(z==target);
    std::cout<<r<<','<<id<<','<<a<<','<<flag<<','<<d.m<<','<<t2-t1<<','<<t3-t2<<','<<z<<'\n';
}
int main(int argc,char**argv){
    assert(argc==3);
    V k(MASK+12),x(MASK+1);GS gs(x.data());
    std::mt19937 rng(9017);
    int order[6]={0,1,5,2,4,3};
    std::cout<<"round,id,arm,admit,m,build,use,fold\n";
    for(int i=0;i<431;i++){
        U h=key(argv[1],i);
        if(!std::filesystem::exists(argv[2]+std::string("/")+std::to_string(h)+".bands"))continue;
        auto d=Data::load(argv[2],h);construct<0>(d,k.data(),x.data());
        W z=use(Normal{x.data(),size_t(d.mark)},d.m);
        int rows[12]={0,1,2,3,4,5,0,1,2,3,4,5};std::shuffle(rows,rows+12,rng);
        for(int j=0;j<=12;j++)for(int a:order)time_it(x.data(),k.data(),d,i,j,(a+(j?rows[j-1]:0))%6,z);
    }
}
