// VM screen. All arms granted a reference, a switch matching, flags
// in arbitrary original order, fixed labels and a genuine marked lap.
#include "two.hpp"
#include <chrono>
#include <memory>
using namespace wiring;
using Clock=std::chrono::steady_clock;
inline L tick(){return std::chrono::duration_cast<std::chrono::nanoseconds>(Clock::now().time_since_epoch()).count();}
struct Trial{
    V p;
    vector<W> scalar,flat,table;
    vector<U> masks;
    PairPlan plan;
    int initial=0;
    [[gnu::noinline]]void bind(const Public&g,const Bytes&f,bool two){
        p=g.base;
        for(int i=0;i<g.count();++i){
            auto [x,y]=g.sw[i];
            int d=(p[x]^p[y])&(-int(f[i]));
            p[x]^=d;p[y]^=d;
        }
        scalar.resize(g.size());
        if(two){
            for(int i=0;i<g.size();++i){
                int x=p[i],y=p[x];
                scalar[i]=W(g.incoming[x])|(W(g.incoming[y])<<16)|(W(y)<<32);
            }
        }else{
            for(int i=0;i<g.size();++i){
                int x=p[i];scalar[i]=W(g.incoming[x])|(W(x)<<32);
            }
        }
        initial=g.start;
    }
    [[gnu::noinline]]void reference(const Public&g){
        flat.resize(g.size());auto&j=g.base;
        for(int x=0;x<g.size();++x){
            flat[x]=W(g.incoming[x])|(W(g.incoming[j[x]])<<16)|(W(j[j[x]])<<32);
        }
        initial=j[g.start];
    }
    [[gnu::noinline]]void patch(const Public&g,const Bytes&f){
        for(int i=0;i<g.count();++i){
            auto [x,y]=g.sw[i];
            W d=(flat[x]^flat[y])&(-W(f[i])<<16);
            flat[x]^=d;flat[y]^=d;
        }
        for(int i=0;i<g.count();++i){
            auto [a,b]=g.sw[i];int x=g.base[a],y=g.base[b];
            W d=(flat[x]^flat[y])&-W(f[i]);
            flat[x]^=d;flat[y]^=d;
        }
    }
    [[gnu::noinline]]void prepare_pages(const Public&g,const Bytes&f){
        Graph graph(g);
        plan.build(g,graph,[&](int i){return f[i];});
        initial=plan.entry;
    }
    [[gnu::noinline]]void deliver(const Bytes&f){
        plan.compile([&](int i){return f[i];},masks,table);
    }
    [[gnu::noinline]]void given(){
        for(int i=0;i<int(plan.program.size());++i)plan.program[i].load(table.data()+16*i,masks[i]);
    }
    // A single chain delivering real ordered word identifiers. Deliberately
    // one 64-bit load per one- or two-step record. No write or verification.
    [[gnu::noinline]]static W consume(const W*d,int start,int n,bool two){
        int x=start;W sum=0;
        if(two){
            for(int i=0;i<n/2;++i){W v=d[x];sum=(sum*517+H(v))*517+H(v>>16);x=v>>32;}
            if(n&1)sum=sum*517+H(d[x]);
        }else{
            for(int i=0;i<n;++i){W v=d[x];sum=sum*517+H(v);x=v>>32;}
        }
        return sum;
    }
    void run(int round,int id,int arm,const Public&g,const Bytes&f,W expected){
        L a=tick(),b=a,c=a,d=a,e=a;
        const W*r=nullptr;int start=g.start;
        if(arm<=1){
            bind(g,f,arm);r=scalar.data();d=c=b=tick();
        }else if(arm==2){
            reference(g);b=tick();
            patch(g,f);r=flat.data();start=initial;d=c=tick();
        }else{
            prepare_pages(g,f);b=tick();deliver(f);c=tick();
            // Record the given-mask valuation separately. Keep it after
            // the use of the fully constructed program for equal treatment.
            start=initial;r=table.data();
        }
        W z=consume(r,start,g.size(),arm!=0);d=tick();
        if(arm==3){
            given();e=tick();
            assert(consume(table.data(),start,g.size(),true)==expected);
        }else e=d;
        assert(z==expected);
        if(arm==3)plan.audit(g,f,table);
        std::cout<<round<<','<<id<<','<<arm<<','<<b-a<<','<<c-b<<','<<d-c<<','<<e-d<<','<<z<<'\n';
    }
};
int main(int argc,char**argv){
    assert(argc==3);
    std::cout<<"round,block,arm,setup,bind,use,already,fold\n";
    Trial v;std::mt19937 rnd(128752);
    const int order[4]={0,1,3,2};
    for(int i=0;i<431;++i){
        auto ck=key(argv[1],i);
        if(!std::filesystem::exists(argv[2]+std::string("/")+std::to_string(ck)+".bands"))continue;
        auto d=Data::load(argv[2],ck);auto c=read(stem(argv[1],i));
        Model q(c,d,Split{0},2);
        auto g=prepare(q,d.mark);auto f=answers(q,d,g);
        auto real=g.circuit(f);W reference=0;
        int x=d.mark;
        for(int k=0;k<d.m;k++){x=real[x];reference=reference*517+g.incoming[x];}
        assert(x==d.mark);
        std::array<int,8> runs{0,1,2,3,4,5,6,7};
        std::shuffle(runs.begin(),runs.end(),rnd);
        for(int r=0;r<=8;++r){
            int j=r?runs[r-1]:0;
            for(int a:order)v.run(r,i,((j>=4?-a:a)+4+j)%4,g,f,reference);
        }
    }
}
