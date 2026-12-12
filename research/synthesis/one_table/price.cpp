#include "local.hpp"
#include <chrono>
using namespace once;
inline L now(){return std::chrono::duration_cast<std::chrono::nanoseconds>(std::chrono::steady_clock::now().time_since_epoch()).count();}
[[gnu::noinline]]void emit(View&r,const W*e,int m,U x){
    H*out=r.buf.data();for(int i=0;i<m/2;i++){
        W z=e[x];out[i*2]=z>>32;out[i*2+1]=U(z)>>D;x=id(z);
    }
    if(m%2)out[m-1]=e[x]>>32;
}
struct Trial{
    Direct w; View tape; Work old; vector<H> expected;
    void init(const Data&d){
        w.reset(d.m);tape.resize(d.m);old.resize(d.m);
        w.individual(d);tape.each(w.single.data(),d.m,w.origin);
        expected.assign(tape.buf.begin(),tape.buf.begin()+d.m);
    }
    void time_it(const Data&d,int j,int i,int a){
        int m=d.m;
        L t0=now();
        switch(a){
            case 0:old.single(d);break;
            case 1:w.individual(d);break;
            case 2:old.single(d);old.second(m);break;
            case 3:w.build<4,false,false>(d);break;
            case 4:w.build<4>(d);break;
            case 5:w.make(d);break;
        }
        L t1=now();
        switch(a){
            case 0:tape.each(old.A.data(),m,d.mark);break;
            case 1:tape.each(w.single.data(),m,w.origin);break;
            case 2:emit(tape,old.Z.data(),m,d.mark);break;
            default:tape.many(w.table,m,w.origin);
        }
        L t2=now();
        assert(std::equal(expected.begin(),expected.end(),tape.buf.begin()));
        std::cout<<j<<','<<i<<','<<a<<','<<m<<','<<t1-t0<<','<<t2-t1<<'\n';
    }
};
int main(int argc,char**argv){
    assert(argc==3);
    Trial v;std::mt19937 rng(71238);int order[6]={0,1,5,2,4,3};
    std::cout<<"round,id,arm,m,setup,use\n";
    for(int i=0;i<431;i++){
        U h=key(argv[1],i);
        if(!std::filesystem::exists(argv[2]+std::string("/")+std::to_string(h)+".bands"))continue;
        auto d=Data::load(argv[2],h);v.init(d);
        int rows[12]={0,1,2,3,4,5,0,1,2,3,4,5};std::shuffle(rows,rows+12,rng);
        for(int j=0;j<=12;j++)for(int a:order)v.time_it(d,j,i,(a+(j?rows[j-1]:0))%6);
    }
}
