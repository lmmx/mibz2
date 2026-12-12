#include "two.hpp"
#include <cmath>
using namespace wiring;
struct Scope{
    L n=0,s=0,c=0,fit=0,big=0,bad=0;
    double bits=0;
    explicit Scope(UF&u){
        for(int t:u.r)if(t<0){
            int k=-t; n+=k;++c;fit+=k*(k<=16);s+=k==1;
            big=std::max<L>(big,k);bits+=k*std::log2(k);
            bad+=k*(k>64);
        }
    }
};
void evaluate(const Data&d,const Public&g,const PairPlan&a,const vector<W>&z,
              const Bytes&raw,U ck){
    Bytes out;out.reserve(d.n);
    int x=a.entry;
    for(int left=g.size();left>0;left-=2){
        auto w=z.at(x);
        auto add=[&](int id){
            auto&b=d.dict.at(id);
            out.insert(out.end(),b.rbegin(),b.rend());
        };
        add(H(w));if(left>1)add(H(w>>16));x=w>>32;
    }
    assert(int(out.size())==d.n);
    if(!(g.size()&1))assert(x==a.entry);
    Bytes v;int b=-1,n=0;
    for(auto it=out.rbegin();it!=out.rend();++it){
        int y=*it;
        if(n==4){v.insert(v.end(),y,b);n=0;b=-1;}
        else{v.push_back(y);n=b==y?n+1:1;b=y;}
    }
    assert(n!=4&&v.size()+4==raw.size()&&std::equal(v.begin(),v.end(),raw.begin()+4)&&crc(v)==ck);
}
void check(UF&u,UF&v){
    int m=u.r.size();
    V x(m,-1),y(m,-1);
    for(int i=0;i<m;++i){
        int a=u.root(i),b=v.root(i);
        assert((x[a]<0||x[a]==b)&&(y[b]<0||y[b]==a));x[a]=b;y[b]=a;
    }
}
void trial(int i,const Column&c,const Data&d,Split s,const Bytes&raw,U ck,std::ofstream&out){
    Model q(c,d,s,2);
    auto g=prepare(q,d.mark); // g has no answer bit
    Graph graph(g);V canon;
    Bytes f;int initial=g.splice(f,canon);assert(initial>0);
    auto active=mobile(g,canon);
    auto truebit=answers(q,d,g);V truth=g.circuit(truebit);
    assert(active==mobile(g,truth));
    auto pos=order(truth);
    int odd=0;
    for(auto t:g.sw)odd+=(pos[t.x]^pos[t.y])&1;
    // Compare the universal predictions made from a public canonical
    // splice against a wholly different choice of reference.
    for(int k=0;k<2;++k){
        auto allow=k?active:Bytes(g.count(),1);
        Quotient v(g,canon,allow),w(g,truth,allow);
        for(int j=1;j<=5;++j){
            v.step();w.step();check(v.d,w.d);
            Scope a(v.d);
            out<<i<<','<<s.kind<<','<<k<<','<<j<<','<<a.n<<','<<a.c<<','<<a.s
                <<','<<a.fit<<','<<a.big<<','<<a.bad<<','<<llround(a.bits)<<'\n';
        }
    }
    int cuts[3]{},r=0,m=0,a=0;
    for(int k=0;k<3;++k){
        int limit=8<<k;
        auto first=graph.cut(limit,r,m,a);
        cuts[k]=sum(first);assert(cuts[k]*limit<=4*g.count());
        graph.parts(first,[&](const V&x,const V&,bool){assert(int(x.size())<=limit);});
    }
    PairPlan b;
    Bytes read(g.count());int early=0;
    b.build(g,graph,[&](int k){assert(!read[k]);read[k]=1;++early;return truebit[k];});
    vector<U>masks;vector<W>program;
    b.compile([&](int k){assert(!read[k]);read[k]=1;return truebit[k];},masks,program);
    assert(sum(read)==g.count());b.audit(g,truebit,program);evaluate(d,g,b,program,raw,ck);
    int late=g.count()-early;
    // Vary all undisclosed bits on the very same program and compare
    // the two steps from EVERY starting point, regardless of cycles.
    for(int x:b.selected)truebit[x]^=1;
    b.compile([&](int k){return truebit[k];},masks,program);b.audit(g,truebit,program);
    std::cout<<i<<','<<s.kind<<','<<g.size()<<','<<g.count()<<','<<sum(active)<<','<<initial
             <<','<<odd<<','<<r<<','<<m<<','<<cuts[0]<<','<<cuts[1]<<','<<cuts[2]<<','<<early
             <<','<<late<<','<<b.chains<<','<<b.program.size()<<','<<program.size()<<'\n';
}
int main(int argc,char**argv){
    assert(argc>=4);
    std::ofstream out(argv[3]);assert(out);
    out<<"block,kind,primitive,d,m,groups,single,fit16,largest,over64,bits\n";
    std::cout<<"block,kind,m,bits,live,cycles,odd,rings,big,cut8,cut16,cut32,early,late,chains,pages,slots\n";
    for(int i=0;i<(argc>4?atoi(argv[4]):431);++i){
        auto ck=key(argv[1],i);
        if(!std::filesystem::exists(argv[2]+std::string("/")+std::to_string(ck)+".bands"))continue;
        auto d=Data::load(argv[2],ck);auto c=read(stem(argv[1],i));
        auto raw=file(stem(argv[1],i)+".block");
        for(int j=0;j<4;++j)trial(i,c,d,Split{j},raw,ck,out);
    }
}
