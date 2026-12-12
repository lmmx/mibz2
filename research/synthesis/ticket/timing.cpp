#include "ticket.hpp"
#include <ctime>
using namespace ticket;
static Wide stamp(){
    timespec x{};
    assert(!clock_gettime(CLOCK_THREAD_CPUTIME_ID,&x));
    return Wide(x.tv_sec)*1000000000+x.tv_nsec;
}
static void expand(const V<B>&raw,V<B>&out){
    U n=raw.size();
    out.resize(n+16);U k=0,l=0xff00,run=0;
    for(U i=0;i<n;i++){
        U x=raw[i];
        if(run==4){
            if(k+x>out.size())out.resize(k+x+n-i);
            std::memset(out.data()+k,l,x);k+=x;
            l=0xff00;run=0;
        }else{
            if(k==out.size())out.resize(k+n-i);
            out[k++]=B(x);run=l==x?run+1:1;l=x;
        }
    }
    assert(run!=4);
    out.resize(k);
}
template<int grain,bool edits>
struct Task{
    Machine<false,grain,edits> m;
    V<B> middle,out;
    [[gnu::noipa]] void run(const Column&c,const V<B>&ref,int id,int round){
        auto t0=stamp();
        if constexpr(edits)m.edit.prepare(c);
        auto t1=stamp();
        m.build(c);
        auto t2=stamp();
        m.run();
        auto t3=stamp();
        if constexpr(edits)m.edit.apply(m.p);
        auto t4=stamp();
        if constexpr(edits)m.p.direct(out);else m.p.render(middle);
        auto t5=stamp();
        if constexpr(!edits)expand(middle,out);
        auto t6=stamp();
        auto crc=diag::crc(out);
        auto t7=stamp();
        assert(crc==c.crc&&out.size()+4==ref.size()&&std::equal(out.begin(),out.end(),ref.begin()+4));
        std::cout<<id<<','<<round<<','<<grain<<','<<edits<<','<<m.p.top<<','<<m.mem()<<','
            <<t1-t0<<','<<t2-t1<<','<<t3-t2<<','<<t4-t3<<','<<t5-t4<<','<<t6-t5<<','<<t7-t6<<','<<t7-t0<<'\n';
    }
};
int main(int argc,char**argv){
    if(argc<2)return 2;
    Task<8,false>a;Task<8,true>b;Task<16,true>c;Task<32,true>d;
    std::cout<<"block,trial,grain,edits,top,reserved,locate,merge,close,detach,write,expand,crc,total\n";
    int n=argc>2?std::atoi(argv[2]):431,rep=argc>3?std::atoi(argv[3]):4;
    for(int i=0;i<n;i++){
        auto path=diag::stem(argv[1],i);
        auto col=diag::read(path);auto truth=diag::file(path+".block");
        for(int j=0;j<=rep;j++)for(auto q:{0,1,3,2}){
            int k=(q+i+j)&3;
            switch(k){
                case 0:a.run(col,truth,i,j);break;
                case 1:b.run(col,truth,i,j);break;
                case 2:c.run(col,truth,i,j);break;
                case 3:d.run(col,truth,i,j);break;
            }
        }
        if(i%20==0)std::cerr<<i<<'\n';
    }
}
