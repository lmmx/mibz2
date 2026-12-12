#include "verify.hpp"
#include "../obstruction/chain.hpp"
using namespace chords;
int trials=0,small=0,stages=0,legal=0,shorter=0,hidden=0,splits=0,arb=0;
int rotation[2]={},powers=0,paid=0,maxstage=0;
void heading(){
    std::cout<<"block,how,stage,n,active,v,e,rank,origin,head,seed,chosen,tree,open,keep,depth,temporary,double,noloop,loops,cw,ccw,turns,folded,pieces,powers,labels,remaining,arcs,nodes,names,vol,longest,rings\n";
}
bool step(Net& g,Words& w,int n,int how,int id,int k,bool check,bool all){
    Choice p(g);
    if(!p.run(how)){assert(!all);return false;}
    auto& b=p.b;
    if(check&&g.size()<=10&&(how==0||how==3)){
        assert(p.best(DSU(g.order()),0,how==0)==b.mass);++small;
    }
    if(all)assert(b.keep==std::max(1,b.rank+(how==3)));
    if(!b.chosen){assert(how==3||!all);return false;}
    Tree t(p,w);t.run();
    Resolve z(t);
    if(!z.run()){assert(!all);++hidden;return false;}
    auto& a=z.out;
    ++stages;
    if(how<=1)assert(2*a.n<=g.n+1);
    if(check)assert(same(t,a));
    Split s;
    bool ok=s.arrange(a,false);
    if(!ok){
        std::cerr<<"failed split invariant "<<g.n<<' '<<g.order()<<' '<<how<<' '<<id<<' '<<k<<"\n";
        std::abort();
    }
    splits+=s.rings;
    rotation[0]+=b.cw;rotation[1]+=b.ccw;powers+=b.powers;
    int area=0;
    for(auto& e:a.e){
        int len=w.len(e.label);area+=e.w*len;b.vol+=len;b.widest=std::max(b.widest,len);
    }
    assert(area==n);
    if(id!=-1){
        std::cout<<id<<','<<how<<','<<k<<','<<n<<','<<g.n<<','<<g.order()<<','<<g.size()<<','<<b.rank<<','
                 <<b.orientation[0]<<','<<b.orientation[1]<<','<<b.seed<<','<<b.chosen<<','<<b.tree<<','<<b.opened<<','<<b.keep<<','<<b.height<<','
                 <<b.arcs<<','<<b.closed<<','<<b.no_loop<<','<<b.loops<<','<<b.cw<<','<<b.ccw<<','<<b.turn<<','<<b.folded<<','
                 <<b.pieces<<','<<b.powers<<','<<b.labels<<','<<a.n<<','<<a.size()<<','<<w.levels.size()<<','<<w.names.size()-257<<','
                 <<b.vol<<','<<b.widest<<','<<s.rings<<'\n';
    }
    g=std::move(a);return true;
}
std::optional<Bytes> run(Net a,int how,int id=-1,bool all=true){
    ++trials;Words w;
    int n=a.n,k=0;bool check=id<0||id==0||id==143;
    if(check)assert(Split().arrange(a,false));
    while(a.n>1&&(how<=1||k<14)){
        if(!step(a,w,n,how,id,k++,check,all))return {};
    }
    if(how<=1)maxstage=std::max(maxstage,k);
    auto y=final_word(a,w,n);
    if(int(y.size())!=n)return {};
    return y;
}
void test(const Column& c,int how,int id=-1,const Bytes& ref={}){
    Net a;a.load(c);
    bool all=id>=0||Dense(c).period==c.n;
    auto raw=run(std::move(a),how,id,all);
    if(!all){assert(!raw);++shorter;return;}
    if(!raw){std::cerr<<"decline "<<c.n<<' '<<id<<' '<<how<<"\n";std::abort();}
    auto x=parse(*raw);
    if(id>=0){
        assert(x&&x->size()+4==ref.size()&&std::equal(x->begin(),x->end(),ref.begin()+4)&&crc(*x)==c.crc);
        ++paid;
    }else {assert(x==Dense(c).scalar(c.primary));legal+=bool(x);}
}
Net random_net(std::mt19937& r,int n){
    vector<int> l,h;
    Net g;
    for(int i=0;i<n;i++){
        int w=i?1+r()%12:1;
        g.vertex();l.insert(l.end(),w,i);h.insert(h.end(),w,i);
    }
    // A random cyclic offset of the second ordered partition
    // allows a ring in the initial split graph.
    int m=l.size(),shift=r()%m;
    std::rotate(h.begin(),h.begin()+shift,h.end());
    vector<vector<int>> slot[2];for(auto& x:slot)x.resize(n);
    for(int j=0;j<m;){
        int k=j+1;
        while(k<m&&l[k]==l[j]&&h[k]==h[j])++k;
        auto t=g.add(l[j],h[j],k-j,1+r()%256);
        if(!l[j])g.mark=t;
        slot[0][l[j]].push_back(t);slot[1][h[j]].push_back(t);
        j=k;
    }
    vector<int> perm(n);std::iota(perm.begin(),perm.end(),0);
    // Freely swap sides with equal width.
    for(int i=0;i<n;i++){
        int j=r()%n;
        if(g.v[i].w==g.v[j].w)std::swap(perm[i],perm[j]);
    }
    for(int s:{OUT,IN})for(int i=0;i<n;i++){
        auto& a=slot[s][i];std::shuffle(a.begin(),a.end(),r);
        for(int j:a){if(s==OUT)g.e[j].at[OUT]=perm[i];g.join(j,s);}
    }
    return g;
}
int main(int argc,char**argv){
    if(argc>1&&std::string(argv[1])=="chain"){
        heading();
        for(auto [a,k,m]:vector<std::tuple<int,int,int>>{{5,5,5},{5,65,65},{5,1025,1025},{73,730,1230}}){
            forced::Chain s(a,k,m);
            for(int how:{0,1,2,3})test(from(s.l,0),how,-k);
        }
        return 0;
    }
    if(argc>1&&std::string(argv[1])=="rot"){
        heading();
        for(int n:{15,101,127,900000}){
            Bytes l(n);l[0]=1;
            for(int h:{0,1,2,3})test(from(l,0),h,-n);
        }
        return 0;
    }
    if(argc==1){
        synthetic([](const Column& c){for(int i=0;i<4;i++)test(c,i);});
        std::mt19937 gen(6255);
        for(int i=0;i<6000;i++){
            Bytes b;
            for(int n=1+gen()%60;n;n--)b.insert(b.end(),1+gen()%12,Byte(gen()%8));
            auto c=i%2?encode(b):from(b,gen()%b.size());
            test(c,gen()%4);
        }
        for(int i=0;i<40000;i++){
            Net a=random_net(gen,1+gen()%60);
            Table d(a);bool all=d.period()==a.n;
            auto y=run(a,gen()%4,-1,all);
            if(all){assert(y&&*y==d.read(a,Words()));++arb;}
            else {assert(!y);++shorter;}
        }
        std::cerr<<trials<<" synthetic "<<stages<<" stages "<<small<<" brute optima "<<shorter<<" short "<<hidden<<" hidden "<<legal<<" legal "<<arb<<" full random\n";
        std::cerr<<rotation[0]<<' '<<rotation[1]<<" rotations "<<powers<<" powers "<<splits<<" output rings "<<maxstage<<" max stages\n";
    }else{
        heading();
        for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
            auto s=stem(argv[1],i);auto c=read(s);auto u=file(s+".block");
            for(int how:{0,1,2,3})test(c,how,i,u);
        }
        std::cerr<<paid<<" exact with CRC "<<stages<<" stages\n";
    }
}
