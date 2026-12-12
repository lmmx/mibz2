#include "walk.hpp"
#include <chrono>
using namespace early;
inline L now(){return std::chrono::duration_cast<std::chrono::nanoseconds>(std::chrono::steady_clock::now().time_since_epoch()).count();}
void time_it(Scratch&w,const Data&d,int id,int r,int a,W target){
    auto m=d.m;w.seed=d.mark;
    L t1=now();L t2=0;
    switch(a){
        case 0:w.v.single(d);break;
        case 1:w.v.single(d);t2=now();w.compose();break;
        case 2:w.big(d);break;
        case 3:w.through<false>(d);break;
        case 4:w.through<true>(d);break;
        case 5:w.through<true,true>(d);break;
    }
    L t3=now();if(!t2)t2=t3;
    W z=0;
    switch(a){
        case 0:z=compact(w);break;
        case 2:z=big(w);break;
        case 3:z=packed(w);break;
        default:z=ahead(w);
    }
    L t4=now();assert(z==target);
    std::cout<<r<<','<<id<<','<<a<<','<<m<<','<<t2-t1<<','<<t3-t2<<','<<t4-t3<<','<<z<<'\n';
}
int main(int argc,char**argv){
    assert(argc==3);
    Scratch w;std::mt19937 rng(48932);
    int order[6]={0,1,5,2,4,3};
    std::cout<<"round,id,arm,m,first,second,use,fold\n";
    for(int i=0;i<431;i++){
        U k=key(argv[1],i);
        if(!std::filesystem::exists(argv[2]+std::string("/")+std::to_string(k)+".bands"))continue;
        auto d=Data::load(argv[2],k);w.reset(d.m);w.seed=d.mark;w.v.single(d);
        W z=compact(w);
        int rows[12]={0,1,2,3,4,5,0,1,2,3,4,5};std::shuffle(rows,rows+12,rng);
        for(int j=0;j<=12;j++)for(int a:order)time_it(w,d,i,j,(a+(j?rows[j-1]:0))%6,z);
    }
}
