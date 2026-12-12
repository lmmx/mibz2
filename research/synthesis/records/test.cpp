#include "layers.hpp"
#include <random>
using namespace records;
long long trials=0;
void examine(const Bytes&r,int m,int i=-1,const Raw*raw=nullptr){
    Data data(m);
    auto a=direct(r,m),b=waves(r,m,[&](int d,int k){data.take(d,k);});
    auto c=stairs(r,m);
    assert(data.n==int(r.size())&&a.hit==b.hit&&a.claim==b.claim&&a.labels==b.labels&&c==b.claim);
    int time=m;
    for(int j=0;j<int(r.size());j++){
        assert((int(r[j])<time)==(a.claim[j]==1));
        time=1+std::min(time,int(r[j]));
    }
    if(i<0){trials++;return;}
    VI width(m+1);
    for(int j=0;j<int(r.size());j++)width[a.claim[j]]+=raw->width[j];
    for(int j=1;j<=data.high;j++)
        std::cout<<i<<','<<raw->n<<','<<m<<','<<data.n<<','<<j<<','<<data.nr[j]<<','<<width[j]<<'\n';
}
int main(int argc,char**argv){
    if(argc<2)return 2;
    for(int m=1;m<=5;m++){
        int cnt=1;
        for(int n=1;n<=7;n++){
            cnt*=m;
            for(int j=0;j<cnt;j++){
                Bytes r;for(int t=j,k=0;k<n;k++,t/=m)r.push_back(t%m);
                examine(r,m);
            }
        }
    }
    std::mt19937 gen(918);
    for(int m=1;m<=256;m++)for(int k=0;k<12;k++){
        Bytes r;for(int j=1+gen()%512;j>0;j--)r.push_back(gen()%m);
        examine(r,m);
    }
    std::cerr<<trials<<" small\n";
    std::cout<<"block,n,m,total,depth,events,width\n";
    for(int i=0;i<431;i++){
        auto t=Tape::load(stem(argv[1],i));Raw raw(t);
        examine(raw.rank,t.alphabet.size(),i,&raw);
    }
}
