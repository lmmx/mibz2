#include "peel.hpp"
using namespace junctions;
long cases=0,ok=0,full=0,partial=0;
void test(const Column& c,int id=-1){
    ++cases;
    vector<int> base;
    bool lap=Dense(c).period==c.n;
    for(int mode=0;mode<3;mode++){
        Peel a(c);
        if(!a.run(mode,c.n+c.primary*37)){assert(!lap);continue;}
        vector<int> sig;
        if(!a.audit(c,true,sig)){assert(!lap);continue;}
        assert(lap);auto u=a.h;
        if(mode==0){base=sig;++ok;if(a.live==1)++full;else ++partial;}
        else assert(sig==base);
        if(id>=0)std::cout<<id<<','<<mode<<','<<c.n<<','<<u.initial<<','<<u.offers<<','<<u.stale<<','<<u.red<<','<<u.by[0]<<','<<u.by[1]<<','<<u.moved<<','<<u.units<<','<<u.alone<<','<<u.many<<','<<u.widest<<','<<u.most<<','<<u.peak<<','<<u.links<<','<<u.area<<','<<u.cuts<<'\n';
    }
}
int main(int argc,char**argv){
    synthetic([](const Column& c){test(c);});
    std::mt19937 g(1223);
    for(int i=0;i<3000;i++){
        Bytes x;
        for(int j=1+g()%65;j;j--)x.insert(x.end(),1+g()%8,Byte(g()%7));
        auto c=encode(x);test(c);
    }
    std::cerr<<cases<<" synthetic "<<ok<<" laps "<<full<<" complete "<<partial<<" partial\n";
    if(argc>1){
        std::cout<<"block,order,n,r,offers,stale,removed,F,L,moves,units,alone,many,widest,most,peak,links,mass,junctions\n";
        for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++)test(read(stem(argv[1],i)),i);
    }
}
