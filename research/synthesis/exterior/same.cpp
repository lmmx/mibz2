#include "check.hpp"
#include "../slice/consume.hpp"
#include <random>
using namespace exterior;
using anonq::make_tape;
using anonq::Tape;
int samples=0,cycles=0,agreed=0,tally=0;
void test(int n,const vector<Wire>& w,int id=-1){
    ++samples;
    Bands h(n,w);slicer::Tile t;slicer::Init v(w,false);v.build(t,w,n);
    bool x=h.run(),y=t.run(n);
    assert(x==y);
    if(!x){++cycles;return;}
    if(id<0)audit(h);
    auto z=h.table();
    std::sort(t.paths.begin(),t.paths.end(),[](auto r,auto s){return r.src<s.src;});
    assert(t.paths.size()==z.size());
    vector<slicer::Words::Task> run;
    int load=0,maximum=0;
    for(int i=0;i<int(z.size());i++){
        auto r=z[i];auto j=t.paths[i];
        assert(r.l==j.src&&r.f==j.dst&&r.w==j.w&&h.book.len(r.word)==j.len);
        Bytes s,u;if(r.word)h.book.spell(r.word,s);
        t.book.slice(j.word,j.l,j.len,run,[&](int k){u.push_back(k);});
        assert(s==u);++agreed;
        load+=s.size();maximum=std::max(maximum,int(s.size()));
    }
    tally+=load;
    if(id>=0)std::cout<<id<<','<<n<<','<<w.size()<<','<<h.m<<','<<z.size()<<','<<load<<','<<maximum<<','<<t.b.steps<<','<<t.book.v.size()-257<<','<<h.book.rules.size()-257<<'\n';
}
// A partial injection, not assumed to be representable by stable LF.
void random_maps(){
    std::mt19937 gen(8194);
    for(int it=0;it<20000;++it){
        int n=1+gen()%200;vector<int> x(n);
        std::iota(x.begin(),x.end(),0);
        // Randomly ordered whole intervals of positive length.
        vector<int> widths,perm;
        for(int k=n;k;){
            int w=std::min(k,1+int(gen()%13));
            perm.push_back(widths.size());widths.push_back(w);k-=w;
        }
        std::shuffle(perm.begin(),perm.end(),gen);
        vector<int> pos(perm.size());
        int a=0;
        for(int i:perm){pos[i]=a;a+=widths[i];}
        vector<Wire> w;
        a=0;
        for(int i=0;i<int(perm.size());i++){
            if(gen()%3)w.push_back({a,pos[i],widths[i],int(gen()%2)});
            a+=widths[i];
        }
        test(n,w);
    }
    for(int i=1;i<=64;i++){
        vector<Wire> w;
        for(int j=0;j<i;j++)w.push_back({6*j+1,6*j+3,1,j&1});
        test(6*i,w);
        Bands h(6*i,w);bool ok=h.run();
        assert(ok&&h.b.band==3*i+1&&h.b.seeds==4*i);
    }
}
int main(int argc,char**argv){
    random_maps();std::mt19937 g(941);
    synthetic([&](const Column& c){
        auto u=ColumnWord::source(make_tape(c));vector<char> m(u.runs.size());
        for(auto& k:m)k=g()%2;
        Section s(u,m);test(c.n,s.w);
    });
    std::cerr<<samples<<" partial maps "<<cycles<<" internal cycles "<<agreed<<" identical bands and "<<tally<<" spelling bytes\n";
    if(argc<2)return 0;
    std::cout<<"block,n,w,m,bands,bytes,longest,steps,standard,openings\n";
    for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
        auto p=stem(argv[1],i);auto t=Tape::load(p);auto u=ColumnWord::source(t);
        Section s(u,predict::Plan(u,-16).take);test(u.n,s.w,i);
    }
    std::cerr<<samples<<" partial maps "<<cycles<<" internal cycles "<<agreed<<" identical bands and "<<tally<<" spelling bytes\n";
}
