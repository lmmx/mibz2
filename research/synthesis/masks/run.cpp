#include "audit.hpp"
using namespace masks;
long cases=0,rounds=0,slots=0,cores=0;
int top=0,cycles=0,ended=0,capped=0;
void run(Graph g,int i,int cost,int limit=10){
    ++cases;Words w;
    int k=0;
    while(g.n&&k<limit){
        Core s(g);
        Place t(s,w);
#ifdef FRINGE
        Rim rim;Fringe f(t,rim);f.run();
        if(!s.b.removed){++cycles;break;}
        slots+=audit(t,&rim);
#else
        s.reach();
        if(!s.b.removed){++cycles;break;}
        t.evaluate();
        slots+=audit(t);
#endif
        ++rounds;++k;
        auto& h=s.out;auto& b=s.b;
        cores+=s.b.cc;
        if(i>=0){
            std::cout<<i<<','<<cost<<','<<k<<','<<g.order()<<','<<g.size()<<','<<g.slots()<<','<<g.n<<','<<b.chords<<','<<b.removed<<','<<h.slots()<<','<<h.size()<<','
#ifdef FRINGE
                     <<b.cc<<','<<b.ct<<','<<b.tt<<','<<f.b.hole<<','<<f.b.unselected<<','<<f.b.broken<<','<<f.b.cuts<<','<<f.b.visits<<','<<f.b.splits<<','
                     <<f.b.pairs<<','<<f.b.ignored<<','<<f.b.exits<<','<<f.b.entries<<','<<f.b.whole<<','<<f.b.tokens<<','<<f.b.words<<','<<f.b.middle<<'\n';
#else
                     <<b.cc<<','<<b.ct<<','<<b.tc<<','<<b.tt<<','<<b.live<<','<<b.core<<','<<b.mass[1][0]<<','<<b.mass[0][1]<<','<<b.mass[0][0]<<','
                     <<b.births<<','<<b.deaths<<','<<b.rawwords<<','<<b.arcwords<<','<<b.mix<<','<<t.b.labels<<','<<t.b.height<<'\n';
#endif
        }
        g=std::move(s.out);
    }
    top=std::max(top,k);
    ended+=g.n==0;capped+=g.n!=0&&k==limit;
}
void trial(const Column& c,int i,int price){
    groups::Plan p;p.load(c,price);
    groups::Contacts a(p);a.form();Graph g;g.from(a);
    run(std::move(g),i,price);
}
void random_graph(std::mt19937& dice){
    Graph g;
    int d=1+dice()%30;
    vector<int> port[2];
    for(int i=0;i<d;i++)g.state(1+dice()%350);
    for(int s:{0,1}){
        vector<int> order(d);std::iota(order.begin(),order.end(),0);
        std::shuffle(order.begin(),order.end(),dice);
        for(int i:order){
            int k=1+dice()%g.v[i].w;
            port[s].insert(port[s].end(),k,i);
        }
    }
    int n=std::min(port[0].size(),port[1].size());
    for(int t=0;t<n;){
        int y=t+1;
        while(y<n&&port[0][y]==port[0][t]&&port[1][y]==port[1][t])++y;
        int a=g.edge(port[0][t],port[1][t],y-t,1+dice()%256);
        g.join(a,OUT);g.join(a,IN);t=y;
    }
    for(int s:{0,1})for(int i=0;i<d;i++){
        int need=0;
        vector<int> list;
        g.each(i,s,[&](int j){need+=g.e[j].w;list.push_back(j);});
        std::shuffle(list.begin(),list.end(),dice);
        g.v[i].l[s]={};
        for(int j:list){g.e[j].next[s]=-1;g.join(j,s);}
        int k=g.v[i].w;
        for(int u=0;u<k;u++)if(int(dice()%(k-u))<need){
            --need;g.ports[s].add(g.base[i]+u,1,1);
        }
        assert(!need);
    }
    run(std::move(g),-1,0);
}
int main(int argc,char**argv){
    if(argc==1){
        synthetic([](const Column& c){for(int k:{0,1,-1})trial(c,-1,k);});
        std::mt19937 dice(11);
        for(int i=0;i<15000;i++)random_graph(dice);
    }else{
#ifdef FRINGE
        std::cout<<"block,price,pass,v,e,slots,active,chords,removed,remain,edges,cc,ct,tt,hole,unselected,broken,cuts,visits,splits,pairs,ignored,exits,entries,whole,tokens,sidewords,midwords\n";
#else
        std::cout<<"block,price,pass,v,e,slots,active,chords,removed,remain,edges,cc,ct,tc,tt,live,interior,right,left,outer,ins,outs,vertex64,arc64,mixed64,labels,height\n";
#endif
        for(int i=0;i<(argc>2?atoi(argv[2]):431);i++){
            auto c=read(stem(argv[1],i));
            for(int k:{-16,8,16,32})trial(c,i,k);
        }
    }
    std::cerr<<cases<<" tests, "<<rounds<<" rounds, "<<slots<<" slots verified, "<<cores<<" chord paths, "<<top<<" peak rounds, "
             <<ended<<" finished, "<<cycles<<" no nonloops, "<<capped<<" at cap\n";
}
