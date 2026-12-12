#include "clocks.hpp"
#include <random>
#include <set>
using namespace ticks;
using std::cout;
using Lens=vector<int>;
std::set<Lens> make(int h){
    if(h==1)return {{0}};
    std::set<Lens> z;
    for(int i=1;i<h;i++){
        auto a=make(i),b=make(h-i);
        for(auto l:a)for(auto r:b){
            auto u=l;u.insert(u.end(),r.begin(),r.end());
            for(int& w:u)w++;
            std::sort(u.begin(),u.end());
            z.insert(u);
        }
    }
    return z;
}
struct Totals{U cases=0,states=0,cert[4]={},wrap=0,eob=0;};
void check(const Algebra& t,Block& b,Totals& z){
    ticks::Stats s;
    Group<8> g(t,s);int end=g.grid(b,0,0);
    if(!g.n)return;
    g.fold(1,0,g.n);
    assert(end==g.a[1].w);++z.cases;
    for(int i=0;i<t.stop;i++) {
        int j=t.names[i],cost=0,n=0;
        for(int h=0;h<end;h++) {
            int a=b.prefix(h,1);cost+=a;
            j=t.g.arcs[j][a];
            if(j<0){++n;if(j==-2)break;j=t.g.size()-1;}
        }
        int q=g.a[1].action.get(i),v=q&15;
        assert((j==-2?t.stop:t.id[j])==v&&n%16==(q>>4));
        ++z.states;
        if(v==t.stop){++z.eob;continue;}
        assert(cost==g.a[1].ones);
        z.wrap+=n>=16;
        bool exact=false;
        for(int p=0;p<4;p++){
            int a=t.recover(end,cost,q>>4,p,i,v);
            assert(a<0||a==n);
            if(a>=0){++z.cert[p];exact=true;}
            else assert(!exact);
        }
    }
}
void witness(){
    Tree h({1,2,4,4,4,4});Algebra t(h);
    auto value=[&](unsigned x){
        Lanes v=t.real[key(0,4)];
        for(int i=0;i<16;i++)v=t.product(v,t.real[key(x,4)]);
        int n=0,s=t.root;
        for(int i=0;i<=16;i++){
            auto z=t.steps(s,i?x:0,4,[](int,bool){});
            n+=z.n;s=z.state;
        }
        assert(s==t.root&&t.recover(68,32,v.get(t.root)>>4,3,t.root,t.root)<0);
        return std::make_pair(n,v);
    };
    auto a=value(10),b=value(12);
    for(int j=0;j<=t.stop;j++)assert(a.second.get(j)==b.second.get(j));
    assert(a.first==36&&b.first==20);
    cout<<"same folded vector, same width 68, same ones 32, true counts "<<a.first<<" "<<b.first<<"\n";
}
int main(int argc,char**argv){
    if(argc<2)return 1;
    witness();
    Block b(argv[1],0);
    b.b.resize(8192);
    std::mt19937 rng(221900);
    Totals z;
    for(int size=2;size<=9;size++)for(auto p:make(size)){
        std::shuffle(p.begin(),p.end(),rng);
        Tree h(p);Algebra t(h);
        for(int it=0;it<5000;it++) {
            for(int j=0;j<8;j++)b.b[j]=rng();
            check(t,b,z);
        }
        for(int x=0;x<1024;x++){
            for(int j=0;j<8;j++)b.b[j]=Byte(x>>((j%2)*8));
            check(t,b,z);
        }
    }
    int symbols=0,packets=0;
    for(int it=0;it<500;it++){
        b.trees.clear();b.which.clear();b.pos.clear();b.code.clear();
        for(int j=0;j<3;j++) {
            auto v=make(6);auto i=v.begin();std::advance(i,rng()%v.size());
            auto a=*i;std::shuffle(a.begin(),a.end(),rng);
            b.trees.emplace_back(a);
        }
        std::fill(b.b.begin(),b.b.end(),0);
        int n=1+rng()%1800,at=rng()%8;b.pos.push_back(at);
        for(int i=0;i<n;i++){
            if(i%50==0)b.which.push_back(rng()%3);
            auto& t=b.trees[b.which.back()];
            int s=i==n-1?5:rng()%5;
            for(int k=t.lengths[s];k-->0;at++)b.b[at>>3]|=((t.codes[s]>>k)&1)<<(7-(at&7));
            b.pos.push_back(at);b.code.push_back(s);++symbols;
        }
        b.which.insert(b.which.end(),rng()%14,1);
        for(int j=0;j<4;j++){
            Program p;p.scan<16>(b,b.pos[0],j);p.verify(b);
            if(!j)packets+=p.part.size();
        }
    }
    cout<<"windows "<<z.cases<<" entries "<<z.states<<" stop "<<z.eob<<" wrap "<<z.wrap<<" exact";
    for(auto y:z.cert)cout<<" "<<y;
    cout<<" symbols "<<symbols<<" packets "<<packets<<"\n";
}
