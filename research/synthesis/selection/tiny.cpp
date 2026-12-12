#include "mesh.hpp"
#include <random>
using namespace selectq;
using std::cout;
using Choices=std::map<unsigned,int>;
long examples=0,graphs=0,closed=0,replays=0,terms=0,occurrences=0,strict=0;
void keep(Choices& t,unsigned k,int n){
    auto a=t.emplace(k,n);if(!a.second)a.first->second=std::min(a.first->second,n);
}
void append(Choices& t,const Choices& z) {
    Choices q;
    for(auto [u,i]:t)for(auto [v,j]:z)keep(q,u|v,i+j);
    t.swap(q);
}
Choices arbitrary(const Mesh& m) {
    vector<Choices> d(m.size());
    for(int i=0;i<m.size();++i){
        auto& v=m.v[i];
        auto& a=d[i];
        a[0]=v.d+1-int(v.children.size()); // single letters
        for(int j:v.children)append(a,d[j]);
        keep(a,1u<<i,1);
    }
    Choices r{{0,m.n}};
    for(int i=0;i<m.size();++i){
        auto& v=m.v[i];int t=v.w;
        for(int p:v.from)if(p>=0)t-=m.v[p].w;
        for(int j=0;j<t;j++) {
            for(auto& a:r)a.second-=v.span;
            append(r,d[i]);
        }
    }
    assert(r.at(0)==m.n);return r;
}
Price brute(const Mesh& m,const Choices& d,Fees f){
    Price best=INF;
    for(auto [names,n]:d){
        unsigned seen=names;
        Price score=n*f.step;
        for(int i=m.size();i-->0;)if(seen>>i&1) {
            auto& a=m.v[i];score+=a.d*f.join;
            if((names>>i&1)&&a.span>1)score+=f.desc+f.word*a.span;
            for(int j:a.children)seen|=1u<<j;
        }
        best=std::min(best,score);++terms;
    }
    return best;
}
void test(const Column& c){
    ++examples;
    auto o=diag::Dense(c);
    if(o.period!=c.n)return;
    Order d;d.load(c);Builder u(d);u.build(false,1);Mesh m(u);
    if(m.size()>12)return;
    ++graphs;
    Fees f[]={{4,0,0},{4,8,0},{7,1,2},{4,8,8},{1,0,0,0,0},{2,5,0,1,2}};
    Price best[6];std::fill_n(best,6,INF);
    for(unsigned a=0;a<1u<<m.size();++a){
        Bytes x(m.size());bool valid=true;
        for(int i=0;i<m.size();++i)if((x[i]=(a>>i)&1u))for(int j:m.v[i].children)valid&=x[j];
        if(!valid)continue;
        ++closed;
        Mode s=m.measure(x);
        Residual r(u,1);m.use(x,r);r.audit();
        if(graphs%41==0||graphs<5){
            Program p;p.build(r,false,true);
            rest::Reader y;y.bind(p);y.links(r);
            auto z=o.scalar(c.primary);
            assert(y.run(p)==bool(z));
            if(z)assert(*z==y.answer);
            ++replays;
        }
        for(int i=0;i<6;i++)best[i]=std::min(best[i],s.score(f[i]));
    }
    auto z=arbitrary(m);
    for(int i=0;i<6;i++){
        auto p=m.optimum(f[i]);
        assert(p.first.score(f[i])==best[i]);
        if(!f[i].gap){
            Price testprice=brute(m,z,f[i]);
            assert(testprice<=best[i]);
            if(testprice!=best[i]&&strict++==0){
                std::cerr<<"gapless h="<<m.size()<<" test "<<i<<" n "<<c.n<<" primary "<<c.primary<<" L ";
                for(auto& t:c.runs)for(int k=0;k<t.len;k++)std::cerr<<t.symbol<<",";
                std::cerr<<" min "<<testprice<<" closed "<<best[i]<<"\n";
                for(int j=0;j<m.size();j++){auto& a=m.v[j];std::cerr<<j<<" w "<<a.w<<" span "<<a.span<<" d "<<a.d<<" parents ";for(int p:a.from)std::cerr<<p<<",";std::cerr<<"\n";}
                for(auto t:z){std::cerr<<t.first<<" visits "<<t.second<<" bill "<<brute(m,Choices{t},f[i])<<"\n";}
                assert(c.n==10&&c.primary==5&&testprice==35&&best[i]==38);
            }
            ++occurrences;
        }
    }
}
void split(){
    // B is two letters with 13 occurrences. A has 20 literal
    // letters and one B. A occupies B slots 1,2 and occurs twice.
    // Each exposure run of a built name costs 8. A remaining
    // single-byte letter does not pay a run charge.
    Mesh m;m.n=66;m.v={{13,2,1,{-1,1,-1},{}},{2,22,20,{-1},{0}}};
    Fees f={4,0,8};
    auto [z,x]=m.optimum(f);
    assert(x==Bytes({1,1}));
    auto whole=z.score(f);
    Price part=whole+4-8;
    assert(whole==116&&part==112);
    cout<<"ordered example full "<<whole<<" partial "<<part<<"\n";
}
int main(){
    diag::synthetic(test);
    std::mt19937 rng(75942);
    for(int i=0;i<3000;i++){
        Bytes v;
        while(int(v.size())<45)v.insert(v.end(),1+rng()%9,Byte(rng()%3));
        test(diag::encode(v));
    }
    cout<<"inputs "<<examples<<" eligible "<<graphs<<" closed "<<closed<<" reader "<<replays<<" occurrence comparisons "<<occurrences<<" strict "<<strict<<" priced subsets "<<terms<<"\n";
    split();
}
