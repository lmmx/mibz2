#include "gaporder.hpp"
#include "lchange.hpp"
using namespace gaporder;
void test(u f,u n,u total){
    Necklace p;Search g;Changed c;
    V<u> near(n+2),far(n+2),both(n+2),count(n+2),zero(n+2);
    Bytes l(n);
    for(u j=0;j<total;j++)if(p.build(n,f,j)){
        Scan s(p.word,p.sa);
        for(u k=0;k<n;k++)l[k]=p.word[(p.sa[k]+n-1)%n];
        auto w=g.run(s,l);
        c.replay(s,l,0,w);
        for(u k=1;k<=n;k++){
            count[k]++;
            bool a=g.near.height()>k,b=g.far.height()>k;
            if(a&&b)both[k]++;else if(a)near[k]++;else if(b)far[k]++;else zero[k]++;
        }
    }
    for(u k=1;k<=n;k++){
        assert(count[k]==near[k]+far[k]+both[k]+zero[k]);
        std::cout<<f<<'\t'<<n<<'\t'<<k<<'\t'<<count[k]<<'\t'<<near[k]<<'\t'
                 <<far[k]<<'\t'<<both[k]<<'\t'<<zero[k]<<'\n';
    }
}
int main(){
    std::cout<<"alphabet\tn\tk\tnecklaces\tnear\tfar\tboth\tunique\n";
    for(u f:{2,3,4}){
        u total=1;
        for(u n=1;n<=(f==2?19:f==3?11:9);n++)test(f,n,total*=f);
    }
}
