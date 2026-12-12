#include "circuit.hpp"
#include <chrono>
using namespace between;
inline L now(){return std::chrono::duration_cast<std::chrono::nanoseconds>(std::chrono::steady_clock::now().time_since_epoch()).count();}
[[gnu::noinline]]W use(const U*r,int m,int s){
    W z=0;
    for(int i=0;i<m;i++){U x=r[s];z=z*517+(x>>D);s=x&MASK;}
    return z;
}
[[gnu::noinline]]W use(const W*r,int m,int s){
    W z=0;
    for(int i=0;i<m/2;i++){W x=r[s];z=(z*517+(x>>32))*517+(U(x)>>D);s=x&MASK;}
    if(m%2)z=z*517+(r[s]>>32);
    return z;
}
void run(Work&w,const Data&d,int id,int r,int a,W target){
    int m=d.m,n=0;
    L t1=now();
    switch(a){
        case 0:case 2:w.single(d);break;
        case 1:case 3:w.compact(d);break;
        case 4:n=w.windows<8>(d);break;
        case 5:n=w.masks(d);break;
        case 6:n=w.windows<256>(d);break;
        case 7:n=w.windows<1024>(d);break;
    }
    L t2=now();
    switch(a){
        case 2:case 3:w.second(m);break;
        case 4:w.transfer<8>(m,n);break;
        case 5:w.repeat(m,n);break;
        case 6:w.transfer<256>(m,n);break;
        case 7:w.transfer<1024>(m,n);break;
    }
    L t3=now();
    W z=a<2?use(w.A.data(),m,d.mark):use(w.Z.data(),m,d.mark);
    L t4=now();assert(z==target);
    std::cout<<r<<','<<id<<','<<a<<','<<n<<','<<t2-t1<<','<<t3-t2<<','<<t4-t3<<','<<z<<'\n';
}
int main(int argc,char**argv){
    assert(argc==3);
    Work w;std::mt19937 rng(7653);
    int order[8]={0,1,7,2,6,3,5,4};
    std::cout<<"round,id,arm,transfers,first,second,use,fold\n";
    for(int i=0;i<431;i++){
        U k=key(argv[1],i);
        if(!std::filesystem::exists(argv[2]+std::string("/")+std::to_string(k)+".bands"))continue;
        auto d=Data::load(argv[2],k);w.resize(d.m);w.single(d);
        W z=use(w.A.data(),d.m,d.mark);
        int rows[8]={0,1,2,3,4,5,6,7};std::shuffle(rows,rows+8,rng);
        for(int j=0;j<=8;j++)for(int a:order)run(w,d,i,j,(a+(j?rows[j-1]:0))%8,z);
    }
}
