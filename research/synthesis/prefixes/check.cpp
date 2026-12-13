#include "lanes.hpp"
#include "discover.hpp"
namespace physical {
template<int N>
void execute(const prefix::Lanes<N>&v,Bytes&buf){
    std::array<V<int>,N> queue;
    V<unsigned char> ready(buf.size(),1);
    for(int i=1;i<int(v.task.size());i++){
        auto&a=v.task[i];
        queue[a.w].push_back(i);
        for(int p=a.d;p<a.d+a.n;p++){assert(ready[p]);ready[p]=0;}
    }
    std::array<int,N> past{},pos{};
    size_t k=0;
    while(k+1<v.task.size()){
        size_t old=k;
        for(int t=N;t-->0;){
            while(pos[t]<int(queue[t].size())){
                int h=queue[t][pos[t]];
                auto&a=v.task[h];
                bool go=true;for(int j=0;j<N;j++)go&=a.wait[j]<=past[j];
                if(!go)break;
                for(int i=0;i<a.n;i++){assert(ready[a.s+i]);ready[a.d+i]=1;}
                std::memcpy(buf.data()+a.d,buf.data()+a.s,a.n);
                k++;pos[t]++;
                if(a.post)past[t]=h;
            }
        }
        assert(k>old);
    }
}
template<int N>
void trial(u i,const V<Stripe>&p,u start,const Bytes&gold,u crc,u length,int bias,char mode){
    prefix::Lanes<N> w(length,bias,mode);
    Bytes buf=discover(p,start,length,w);
    w.validate(length);execute(w,buf);verify(buf,gold,crc);
    auto&c=w.c;
    std::cout<<i<<','<<bias<<','<<mode<<','<<N<<','<<length<<','<<c.n<<','<<c.m<<','<<c.regions<<','<<c.wake<<','<<c.remaining<<','<<c.receipts<<','<<c.span[0]<<'\n';
}
}
int main(int argc,char**argv){
    using namespace physical;
    if(argc!=2)return 1;
    std::cout<<"i,bias,mode,lanes,length,n,calls,regions,wake,waits,posts,d0\n";
    input(argv[1],[](u i,const V<Stripe>&p,u start,const Bytes&gold,u crc,u length){
        trial<4>(i,p,start,gold,crc,length,0,'F');trial<4>(i,p,start,gold,crc,length,32,'F');
        trial<8>(i,p,start,gold,crc,length,0,'P');
    });
}
