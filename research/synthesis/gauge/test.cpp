#include <cstring>
#include <random>
#include "schedule.hpp"
#include "../obstruction/chain.hpp"
using namespace gauge;
int total=0,accepted=0,checks=0;
void process(const Column& c,int id=-1,const Bytes& ref={}){
    Net g;g.load(c);Bounds b(g);Orbit a(g);++total;
    if(int(a.es.size())!=c.n){assert(id==-1);return;}
    bool ok=b.run();assert(ok);++accepted;
    auto bytes=parse(a.reference);
    if(id>=0)assert(bytes&&bytes->size()+4==ref.size()&&std::equal(bytes->begin(),bytes->end(),ref.begin()+4)&&crc(*bytes)==c.crc);
    else assert(bytes==Dense(c).scalar(c.primary));
    long long clock[2]={},vol[2]={},maxlen[2]={},maxd=0;
    for(int i=0;i<g.order();i++){
        for(int s:{0,1}){
            int d=b.h[s].depth[i];clock[s]+=1ll*d*g.v[i].w;vol[s]+=d;
            maxlen[s]=max(maxlen[s],1ll*d);
        }
        maxd=max(maxd,1ll*b.hi[i]-b.lo[i]);
    }
    int opt=a.optimum(b,c.n),opt8=a.optimum(b,8),opt16=a.optimum(b,16);
    auto run=[&](vector<int> x,int kind,int cap,long long paid){
        Local t(b);
        for(int j=0;j<2;j++){
            if(j)t.settle(x,cap);
            WordsBefore w;w.compile(b,x);w.verify(a);++checks;
            assert(w.largest<=cap&&w.active>=opt);
            if(cap<=8)assert(w.active>=opt8);
            if(cap<=16)assert(w.active>=opt16);
            if(c.n<1000)assert(b.positive(x,true));
            if(id!=-1){
                std::cout<<id<<','<<c.n<<','<<g.order()<<','<<g.size()<<','<<kind<<','<<j<<','<<cap<<','
                         <<b.h[0].probes<<','<<b.h[1].probes<<','<<vol[0]<<','<<vol[1]<<','<<clock[0]<<','<<clock[1]<<','<<maxlen[0]<<','<<maxlen[1]<<','<<maxd<<','
                         <<opt<<','<<opt8<<','<<opt16<<','<<w.active<<','<<w.records<<','<<w.volume<<','<<w.largest<<','<<w.cap8<<','<<w.cap16<<','<<w.past<<','<<w.future<<','<<w.skipped<<','<<t.moves<<','<<t.visits<<','<<paid<<'\n';
            }
        }
    };
    run(b.lo,0,c.n,0);run(b.hi,1,c.n,0);
    run(vector<int>(g.order(),0),2,c.n,0);
    for(int k:{1,3}){
        Sliding choice(b);auto x=choice.select(k);
        run(std::move(x),2+k,c.n,choice.paid);
    }
    for(int cap:{8,16})for(int s:{OUT,IN})run(b.capped(s,cap),6+s,cap,0);
}
void heading(){
    std::cout<<"block,n,v,e,kind,settle,cap,afind,bfind,asum,bsum,aw,bw,amax,bmax,wmax,lower,lower8,lower16,active,records,volume,longest,more8,more16,past,future,skipped,moves,visits,paid\n";
}
int main(int argc,char**argv){
    if(argc==1){
        synthetic([](const Column& c){process(c);});
        std::mt19937 gen(995);
        for(int i=0;i<2000;i++){
            Bytes b;for(int n=1+gen()%30;n;n--)b.insert(b.end(),1+gen()%7,Byte(gen()%8));
            process(encode(b));
        }
    }else if(std::string(argv[1])=="forced"){
        heading();
        for(auto [a,k,m]:vector<std::tuple<int,int,int>>{{5,5,5},{5,65,65},{5,1025,1025},{73,730,1230}}){
            forced::Chain s(a,k,m);process(from(s.l,0),-k);
        }
        for(int n:{15,101,127,900000}){
            Bytes l(n);l[0]=1;process(from(l,0),-n);
        }
    }else{
        heading();
        for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
            auto s=stem(argv[1],i);process(read(s),i,file(s+".block"));
        }
    }
    std::cerr<<total<<" trials "<<accepted<<" full "<<checks<<" exact gauges\n";
}
