#include "observe.hpp"
using namespace observe;
struct Test{
    struct D{u pos,len;};
    V<D> logical;Bytes loan;u count;
    u seed=0x92171523;
    u rand(){seed^=seed<<13;seed^=seed>>17;seed^=seed<<5;return seed;}
    wide cases=0,bytes=0,pieces=0;
    void exercise(std::span<const u>v,bool carry){
        cases++;pieces+=v.size();
        logical.resize(v.size());V<u> order(v.size());std::iota(order.begin(),order.end(),0u);
        for(u i=1;i<order.size();i++)std::swap(order[i],order[rand()%(i+1)]);
        count=std::accumulate(v.begin(),v.end(),0u);bytes+=count;
        u off=rand()%32;loan.resize(count+31+off);
        for(auto&x:loan)x=carry?255:b(rand());
        for(auto i:order){logical[i]={off,v[i]};off+=v[i];}
        Bytes raw;
        for(auto r:logical)raw.insert(raw.end(),loan.begin()+r.pos,loan.begin()+r.pos+r.len);
        wide sum=0;u crc=~0u;
        for(u i=0;i<count;i++){
            sum+=wide(raw[i])<<(i<(count&~7u)?8*(i&7):0);crc=feed(crc,raw[i]);
        }
        assert(read<8>(*this).sum==sum&&read<16>(*this).sum==sum&&read<32>(*this).sum==sum);
        auto r=read<16,true>(*this);assert(r.crc==~crc&&r.sum==sum);
    }
};
int main(){
    Test t;
    for(u n=0;n<=17;n++)for(u m=0;m<(1u<<std::max(0,int(n)-1));m++){
        V<u> v;
        for(u i=0,j=0;i<n;i++)if(i+1==n||((m>>i)&1)){v.push_back(i+1-j);j=i+1;}
        t.exercise(v,m%5==0);
    }
    for(u i=0;i<16;i++)for(u n=0;n<130;n++)for(u j=0;j<16;j++)
        for(bool all:{true,false})t.exercise(std::array<u,5>{i,0,n,j,0},all);
    for(u i=0;i<10000;i++){
        V<u> v;for(u k=0;k<36;k++)v.push_back(t.rand()%217);
        t.exercise(v,i%3==0);
    }
    std::cout<<"tests "<<t.cases<<" bytes "<<t.bytes<<" spans "<<t.pieces<<'\n';
}
