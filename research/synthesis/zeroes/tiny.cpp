#include "zero.hpp"
#include <random>
#include <set>
using namespace zero;
using std::cout;
using Lens=vector<int>;
U cases=0,raw=0,trees=0,situations=0,symbols=0;
int maxq=0;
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
template<int B> void test(const Tables& t,const Block& b,int at,int before){
    Counters q;
    Batch<B> v(t,q);
    int end=v.locate(b,at,before);v.compile();
    int expected=before;
    for(int i=before;i<at+8*B;++i)if(!b.prefix(i,1))expected=i+1;
    assert(expected==end);++cases;
    for(int i=0;i<t.b.size();++i){
        ++situations;
        auto j=t.b.list[i];vector<int> truth,all;
        for(int x=before;x<end;x++){
            auto z=t.b.m.step(j,b.prefix(x,1),1);
            if(z.count)truth.push_back(x+1);
            j=z.end;++raw;
        }
        int h=v.eval(i,[&](int a){all.push_back(a);});
        assert(j==t.b.list[h]&&all==truth);
    }
}
int main(int argc,char **argv){
    if(argc<2)return 1;
    Block b(argv[1],0);
    b.b.resize(4000);
    std::mt19937 rng(2578);
    for(int size=2;size<=9;size++)for(auto p:make(size)){
        std::shuffle(p.begin(),p.end(),rng);
        ++trees;
        Tree h(p);
        Tables d(h);
        maxq=std::max(maxq,d.b.size());
        for(int x=0;x<65536;x++){
            b.b[0]=x>>8;b.b[1]=x&255;test<2>(d,b,0,0);
        }
        for(int k=0;k<500;k++){
            for(int i=0;i<64;i++)b.b[i]=rng();
            int gap=rng()%132;
            for(int j=0;j<gap;j++)b.b[j>>3]|=1<<(7-(j&7));
            test<8>(d,b,gap,0);
        }
    }
    // Non-byte start, repeated selectors, early stop, arbitrary extras.
    for(int it=0;it<1000;it++){
        b.trees.clear();b.which.clear();b.pos.clear();b.code.clear();
        for(int j=0;j<3;j++) {
            auto v=make(6);auto i=v.begin();std::advance(i,rng()%v.size());
            auto a=*i;std::shuffle(a.begin(),a.end(),rng);
            b.trees.emplace_back(a);
        }
        std::fill(b.b.begin(),b.b.end(),0);
        int n=1+rng()%800,at=rng()%8;
        b.pos.push_back(at);
        for(int i=0;i<n;i++){
            if(i%50==0)b.which.push_back(rng()%3);
            auto& t=b.trees[b.which.back()];
            int s=i==n-1?5:rng()%5;
            for(int k=t.lengths[s];k-->0;at++)b.b[at>>3]|=((t.codes[s]>>k)&1)<<(7-(at&7));
            b.pos.push_back(at);b.code.push_back(s);
            ++symbols;
        }
        b.which.insert(b.which.end(),rng()%14,0);
        Scanner r;r.run<8>(b,b.pos[0]);r.verify(b);
    }
    cout<<"trees "<<trees<<" maxstates "<<maxq<<" inputs "<<cases<<" situations "<<situations<<" bits "<<raw<<" random_symbols "<<symbols<<"\n";
}
