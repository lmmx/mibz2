#include "circuit.hpp"
using namespace between;
struct Truth{
    V a,b;std::vector<W>z;
    explicit Truth(const Data&d){
        V perm(d.m);
        std::iota(perm.begin(),perm.end(),0);
        std::stable_sort(perm.begin(),perm.end(),[&](int x,int y){return d.letters[x]<d.letters[y];});
        a.resize(d.m);b.resize(d.m);z.resize(d.m);
        int t=0;
        for(auto r:d.bands)for(int k=r.source;t<r.end;++k,++t){
            int s=perm[t];
            assert(0<=k&&k<d.m&&d.dict.at(r.code).back()==d.letters[s]);
            a[s]=k+(r.code<<D);b[s]=k;
        }
        V sorted=b;std::sort(sorted.begin(),sorted.end());
        for(int i=0;i<d.m;++i){assert(sorted[i]==U(i));z[i]=W(a[i]>>D)<<32|a[b[i]];}
    }
    void test(Work&w,const Data&d){
        auto clean=[&](){
            for(V*q:{&w.K,&w.parts,&w.A,&w.order})std::fill(q->begin(),q->end(),~U(0));
            for(auto*q:{&w.ctrl,&w.Z})std::fill(q->begin(),q->end(),~W(0));
        };
        auto check=[&](){
            assert(std::equal(a.begin(),a.end(),w.A.begin()));
            assert(z==w.Z);
        };
        w.resize(d.m);
        clean();w.single(d);w.second(d.m);check();
        clean();w.compact(d);w.second(d.m);check();
        clean();w.repeat(d.m,w.masks(d));check();
        clean();w.transfer<8>(d.m,w.windows<8>(d));check();
        clean();w.transfer<64>(d.m,w.windows<64>(d));check();
        clean();w.transfer<256>(d.m,w.windows<256>(d));check();
        clean();w.transfer<1024>(d.m,w.windows<1024>(d));check();
    }
};
void evaluate(const Work&w,const Data&d,const Bytes&f,U key){
    Bytes v;int s=d.mark;
    auto emit=[&](U id){
        auto&b=d.dict.at(id);
        v.insert(v.end(),b.rbegin(),b.rend());
    };
    for(int m=d.m;m>0;m-=2){
        W u=w.Z.at(s);emit(u>>32);
        if(m>1)emit(U(u)>>D);
        s=u&MASK;
    }
    assert(int(v.size())==d.n);
    Bytes decoded;int k=0,old=-1;
    for(auto it=v.rbegin();it!=v.rend();++it){
        int a=*it;
        if(k==4){
            decoded.insert(decoded.end(),a,old);
            k=0;old=-1;
        }else{
            decoded.push_back(a);k=a==old?k+1:1;old=a;
        }
    }
    assert(k!=4&&f.size()==decoded.size()+4);
    assert(std::equal(decoded.begin(),decoded.end(),f.begin()+4));
    assert(crc(decoded)==key);
}
void synth(){
    std::mt19937 g(2781);Work w;L n=0;
    for(int i=1;i<=3500;i++){
        Data d{};int m=i<80?i:1+g()%1800,alpha=1+g()%256;
        d.m=m;
        for(int j=0;j<alpha;j++)d.dict.push_back(Bytes{uint8_t(g()),uint8_t(j)});
        int cap=1+(g()%std::max(m/4,1));
        int t=0;V a,lens(m+1);
        while(t<m){
            int k=std::min<int>(1+g()%cap,m-t);a.push_back(t);lens[t]=k;
            d.bands.push_back({t+k,0,int(g()%alpha)});t+=k;
        }
        std::sort(d.bands.begin(),d.bands.end(),[](auto&x,auto&y){return x.code<y.code;});
        // Keep the letters in T order and assign them shuffled destination intervals.
        t=0;std::shuffle(a.begin(),a.end(),g);
        for(int j=0;j<int(a.size());++j){
            auto&v=d.bands[j];v.source=a[j];t+=lens[a[j]];v.end=t;
            for(U k=0;k<lens[a[j]];k++)d.letters.push_back(v.code);
        }
        assert(t==m);
        std::shuffle(d.letters.begin(),d.letters.end(),g);
        Truth(d).test(w,d);n+=m;
    }
    std::cout<<"synthetic 3500 "<<n<<'\n';
}
int main(int argc,char**argv){
    synth();if(argc==1)return 0;
    assert(argc==3);
    Work w;L m=0,n=0,v=0;int blocks=0;
    for(int i=0;i<431;i++){
        U k=key(argv[1],i);
        if(!std::filesystem::exists(argv[2]+std::string("/")+std::to_string(k)+".bands"))continue;
        auto d=Data::load(argv[2],k);assert(d.m<int(MASK)&&d.dict.size()<(1u<<(32-D)));
        Truth(d).test(w,d);
        auto f=file(stem(argv[1],i)+".block");
        evaluate(w,d,f,k);m+=d.m;n+=d.n;v+=f.size()-4;++blocks;
    }
    assert(blocks==233);std::cout<<"actual "<<blocks<<" "<<m<<" "<<n<<" "<<v<<'\n';
}
