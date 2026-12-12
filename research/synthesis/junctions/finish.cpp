#include "finish.hpp"
using namespace junctions;
int tests=0,good=0,refuse=0,bad=0;
void test(const Column& c,int id=-1,const Bytes& ref={}){
    Finish a(c);
    bool ok=a.run(1);
    Dense d(c);
    int counts[4]={0};
    for(int how=0;how<4;how++){
        ++tests;Finish v(a);
        if(!ok||!v.finish(how)){assert(d.period<c.n&&id<0);++refuse;continue;}
        auto x=v.emit();assert(d.period==c.n);
        if(id<0){
            assert(x==d.scalar(c.primary));
            if(x)++good;else ++bad;
            continue;
        }
        assert(x&&x->size()+4==ref.size()&&std::equal(x->begin(),x->end(),ref.begin()+4)&&crc(*x)==c.crc);
        counts[how]=v.opened;
        std::cout<<id<<','<<how<<','<<c.n<<','<<v.h.initial<<','<<v.initial_live<<','<<v.h.area<<','<<v.opened<<','<<v.same<<','<<v.scanned<<','<<v.peak_open<<','<<v.peak_interval<<','<<v.base<<','<<v.h.moved-v.base<<','<<x->size()<<','<<crc(*x)<<'\n';
    }
    (void)counts;
}
int main(int argc,char**argv){
    synthetic([](const Column& c){test(c);});
    std::mt19937 g(2183);
    for(int i=0;i<3000;i++){
        Bytes x;
        for(int j=1+g()%65;j;j--)x.insert(x.end(),1+g()%8,Byte(g()%7));
        test(i%2?encode(x):from(x,g()%x.size()));
    }
    std::cerr<<tests<<" synthetic "<<good<<" accept "<<bad<<" bad parse "<<refuse<<" short\n";
    if(argc>1){
        std::cout<<"block,how,n,r,links,mass,opened,stalled,scans,peak,maxcut,base,more,out,crc\n";
        for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
            auto p=stem(argv[1],i);test(read(p),i,file(p+".block"));
        }
    }
}
