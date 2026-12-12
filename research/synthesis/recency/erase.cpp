#include "erase.hpp"
#include <random>
using namespace recency;
int total=0;
void trial(const Bytes&r,int m,int id=-1,int n=0){
    for(int mode:{0,1,2}){
        for(int w:{1,4,8,16,32,64}){
            if(mode!=2&&w<8&&(id>=0||r.size()>100))continue;
            if(mode==0&&id<0)continue;
            if(mode==2&&w<8&&id>=0)continue;
            Code c(r,m);
            auto z=mode==2?c.layers(w):c.round(w,mode==1);
            ++total;
            if(id<0)continue;
            int count=r.size();
            for(int j=0;j<int(z.size());j++){
                std::cout<<id<<','<<n<<','<<m<<','<<mode<<','<<w<<','<<j<<','<<count<<','<<z[j]<<'\n';
                count=z[j];
            }
        }
    }
}
int main(int argc,char** argv){
    for(int m=1;m<=4;m++){
        int k=1;
        for(int n=1;n<=6;n++){
            k*=m;
            for(int j=0;j<k;j++){
                Bytes r;
                for(int i=0,u=j;i<n;i++,u/=m)r.push_back(u%m);
                trial(r,m);
            }
        }
    }
    std::mt19937 rng(4993);
    for(int m=1;m<=256;m++)for(int i=0;i<12;i++){
        Bytes r(1+rng()%1000);
        for(auto& x:r)x=i<4?std::min(i,m-1):rng()%m;
        trial(r,m);
    }
    std::cerr<<"tested "<<total<<" cascades\n";
    if(argc<2)return 0;
    std::cout<<"block,n,sigma,mode,k,pass,events,residual\n";
    for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
        auto t=Tape::load(stem(argv[1],i));Raw a(t);trial(a.rank,t.alphabet.size(),i,a.n);
    }
}
