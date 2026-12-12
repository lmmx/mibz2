#include "verify.hpp"
#include "../obstruction/chain.hpp"
using namespace paths;
int trials=0,steps=0,laps=0,accepted=0,optima=0;
void test(const Column& c,int cost,int rounds,int mini=1,int id=-1,const Bytes& ref={}){
    Grammar g;Order a;a.load(c);++trials;
    int total=0,remain=a.n;
    for(int t=0;t<rounds&&a.n>1;t++){
        Pick p(a,cost,mini);
        if(id==-1&&p.options.size()<13){
            assert(p.h.score==p.brute(0));++optima;
        }
        if(!p.h.chosen)break;
        Combine r(a,p,g);r.run();auto b=r.h;++steps;
        assert(b.area==c.n);
        if(id==-1)verify(a,p,r.out,g);
        total+=a.e.size();
        remain=r.out.n;
        if(id!=-1)std::cout<<id<<','<<cost<<','<<mini<<','<<t<<','<<c.n<<','<<a.n<<','<<a.e.size()<<','<<b.overlaps<<','<<b.offered<<','<<b.score<<','<<b.chosen<<','<<b.cycles<<','<<b.cut<<','<<b.exact<<','<<b.one<<','<<b.both<<','<<b.paths<<','<<b.peak<<','<<b.opened<<','<<b.split<<','<<b.cap<<','<<b.parts<<','<<remain<<','<<b.vol<<','<<b.maxlen<<','<<g.words.size()-257<<','<<total<<'\n';
        a=std::move(r.out);
    }
    auto y=readout(a,g,c.n);
    if(id>=0){
        assert(y.full&&y.legal&&y.bytes.size()+4==ref.size()&&std::equal(y.bytes.begin(),y.bytes.end(),ref.begin()+4)&&crc(y.bytes)==c.crc);
        return;
    }
    Dense d(c);
    assert(y.full==(d.period==c.n));
    if(!y.full)return;
    ++laps;
    auto z=d.scalar(c.primary);assert(bool(z)==y.legal);
    if(z){assert(y.bytes==*z);++accepted;}
}
void heading(){
    std::cout<<"block,price,minimum,depth,n,active,r,overlap,offered,optimum,chosen,cycles,dropped,equal,one,both,paths,peak,start,split,cap,parts,remaining,distinct,longest,words,references\n";
}
int main(int argc,char**argv){
    if(argc>1&&std::string(argv[1])=="chain"){
        heading();
        for(auto [a,k,m]:vector<std::tuple<int,int,int>>{{5,5,5},{5,65,65},{5,1025,1025},{73,730,1230}}){
            forced::Chain s(a,k,m);
            for(int mini:{1,2})test(from(s.l,0),0,1,mini,-k);
        }
        return 0;
    }
    synthetic([](const Column& c){for(int cost:{0,2,16})test(c,cost,64);});
    std::mt19937 gen(11832);
    for(int i=0;i<4800;i++){
        Bytes b;
        for(int n=1+gen()%60;n;n--)b.insert(b.end(),1+gen()%12,Byte(gen()%8));
        auto c=i%2?encode(b):from(b,gen()%b.size());
        test(c,gen()%6,24,1+gen()%3);
    }
    std::cerr<<trials<<" synthetic "<<steps<<" stages "<<optima<<" brute optima "<<laps<<" laps "<<accepted<<" legal\n";
    if(argc>1){
        heading();
        for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
            auto s=stem(argv[1],i);auto c=read(s);auto u=file(s+".block");
            for(int cost:{0,1,8,32})test(c,cost,argc>3?std::atoi(argv[3]):8,1,i,u);
        }
    }
}
