#include "local.hpp"
using namespace once;
struct Truth{
    V next,word;
    U first;
    explicit Truth(const Data&d){
        V p(d.m),slot(d.m);std::iota(p.begin(),p.end(),0);
        std::stable_sort(p.begin(),p.end(),[&](int a,int b){return d.letters[a]<d.letters[b];});
        for(int i=0;i<d.m;i++)slot[p[i]]=i;
        first=slot[d.mark];
        U t=0;
        for(auto b:d.bands)for(int i=b.source;t<U(b.end);++i,++t){
            assert(d.letters[p[t]]==d.dict[b.code].back());
            next.push_back(slot[i]);word.push_back(b.code);
        }
    }
};
struct Result{
    L visit=0,raw=0,small=0,cnt[4]{},words=0;
    V z;
};
template<int K>Result inspect(const Data&d,const Truth&g,Store&x){
    assert(g.first==x.origin&&x.s.at_mark==1);
    assert(x.s.up+x.s.down==d.m&&x.s.stored>=d.m);
    Result a;U v=x.origin;
    V seen(d.m);
    do{
        W r=x.e.at(v),z=data(r);int k=0,n=0;
        do{
            assert(z>1);U u=z&(radix-1);
            assert(g.word.at(v)==u&&!seen.at(v)++);
            v=g.next[v];a.z.push_back(u);n+=d.dict[u].size();++k;
            z>>=B;
        }while(z>1);
        assert(k<=K&&v==id(r)&&z==1);
        ++a.cnt[k-1];++a.visit;a.raw+=n;a.small+=n<=8;
        a.words+=k;
    }while(v!=x.origin);
    return a;
}
void check(const Data&d,const Bytes&f,U key,const Result&a){
    assert(a.words==d.m&&a.raw==d.n);
    Bytes out,v;out.reserve(d.n);
    for(auto k:a.z){
        auto&b=d.dict[k];out.insert(out.end(),b.rbegin(),b.rend());
    }
    int p=-1,n=0;
    for(auto it=out.rbegin();it!=out.rend();++it){
        int b=*it;
        if(n==4){v.insert(v.end(),b,p);n=0;p=-1;}
        else{v.push_back(b);n=p==b?n+1:1;p=b;}
    }
    assert(n!=4&&v.size()+4==f.size()&&std::equal(v.begin(),v.end(),f.begin()+4));
    assert(crc(v)==key);
}
template<int K,bool both>Result test(const Data&d,const Truth&g,Store&w,int i){
    std::fill(w.e.begin(),w.e.end(),~0ull);
    w.build<K,true,both>(d);
    auto a=inspect<K>(d,g,w);assert(w.s.stored==d.m+w.s.prefix);
    if(i>=0){
        auto x=w.s;
        std::cout<<i<<','<<K<<','<<both<<','<<d.m<<','<<d.n<<','<<a.visit<<','<<a.small;
        for(auto u:a.cnt)std::cout<<','<<u;
        std::cout<<','<<x.up<<','<<x.down<<','<<x.prefix<<','<<x.blocked<<','<<x.tail<<','<<x.both<<','<<x.groups<<','<<x.band_cut<<','<<x.stored<<'\n';
    }
    return a;
}
Result audit(int i,const Data&d,Store&w){
    assert(d.dict.size()<=radix&&d.m<=int(MASK+1));
    w.reset(d.m);Truth g(d);
    w.individual(d);assert(w.origin==g.first);
    for(int j=0;j<d.m;j++)assert(w.single[j]==(g.next[j]|(g.word[j]<<D)));
    auto a=test<4,true>(d,g,w,i);
    auto equal=[&](const Result&b){assert(b.z==a.z);};
    equal(test<3,true>(d,g,w,i));equal(test<2,true>(d,g,w,i));equal(test<1,true>(d,g,w,i));
    equal(test<4,false>(d,g,w,i));
    static Direct z;z.reset(d.m);z.make<true>(d);
    auto b=inspect<4>(d,g,z);equal(b);
    assert(z.s.stored==d.m&&b.visit==a.visit&&b.words==a.words);
    if(i>=0){
        static View v;v.resize(d.m);
        v.each(w.single.data(),d.m,w.origin);
        assert(std::equal(a.z.begin(),a.z.end(),v.buf.begin()));
        std::fill(v.buf.begin(),v.buf.end(),H(65535));
        v.many(z.table,d.m,z.origin);
        assert(std::equal(a.z.begin(),a.z.end(),v.buf.begin()));
    }
    return a;
}
#ifdef SYNTH
#include "synth.inc"
#else
int main(int argc,char**argv){
    assert(argc>=3);
    Store w;
    std::cout<<"block,K,both,m,n,visit,small,n1,n2,n3,n4,up,down,prefix,blocked,tail,peak,groups,cut,stores\n";
    for(int i=0;i<(argc>3?atoi(argv[3]):431);i++){
        U k=key(argv[1],i);
        if(!std::filesystem::exists(argv[2]+std::string("/")+std::to_string(k)+".bands"))continue;
        auto d=Data::load(argv[2],k);
        auto a=audit(i,d,w);check(d,file(stem(argv[1],i)+".block"),k,a);
    }
}
#endif
