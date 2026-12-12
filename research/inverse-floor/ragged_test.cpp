#include "ragged.hpp"
using namespace ragged;
u state=500981;
u random_u(){state^=state<<13;state^=state>>17;state^=state<<5;return state;}
wide tests=0,checks=0,bytes=0;
void test(std::span<const u>sizes){
    u n=std::accumulate(sizes.begin(),sizes.end(),0u),off=random_u()%32;
    bytes+=n;tests++;
    Bytes data(n+off+15);
    for(b&v:data)v=b(random_u());
    const b*p=data.data()+off;
    u start=tests%3?random_u():~0u;
    Four v(seed(start));Line s(seed(start));
    Poly z=seed(start);u a=start,k=start;
    assert(finish(z)==start);
    for(u m:sizes){
        for(u i=0;i<m;i++)a=feed(a,p[i]);
        v.add(p,m);s.add(p,m);z=plus(shift(z,m),residue(p,m));k=sliced.apply(k,p,m);
        p+=m;
        assert(finish(v.close())==a&&finish(s.state)==a&&finish(z)==a&&k==a);
        checks++;
    }
    assert(a==sliced.apply(start,data.data()+off,n));
}
int main(){
    for(u j=0;j<=16;j++)for(u mask=0;mask<(1u<<std::max(0,int(j)-1));mask++){
        V<u> v;u x=0;
        for(u i=0;i<j;i++)if(i+1==j||((mask>>i)&1)){v.push_back(i-x+1);x=i+1;}
        test(v);
    }
    for(u j=0;j<=1024;j++)for(u a=0;a<=16;a++)test(std::array<u,4>{a,j,0,16-a});
    for(u j=0;j<3000;j++){
        V<u> v;
        for(u i=0;i<40;i++)v.push_back(random_u()%(j%3?45:768));
        test(v);
    }
    test(std::array<u,5>{13,900000,65536,0,127});
    std::cout<<"partitions "<<tests<<" prefix checks "<<checks<<" bytes "<<bytes<<" mu "<<mu()<<'\n';
}
