#include "walk.hpp"
using namespace early;
struct Trace{
    V x;W fold=0;
    explicit Trace(const Data&d){
        V sorted(d.m),a(d.m);std::iota(sorted.begin(),sorted.end(),0);
        std::stable_sort(sorted.begin(),sorted.end(),[&](int l,int r){return d.letters[l]<d.letters[r];});
        U t=0;
        for(auto b:d.bands)for(int s=b.source;t<U(b.end);++s,++t)a[sorted[t]]=s+(b.code<<D);
        U j=d.mark;
        for(int i=0;i<d.m;++i){
            U v=a[j];x.push_back(code(v));j=loc(v);fold=fold*5+code(v);
        }
    }
    template<typename W>void visit(W tour)const{for(auto z:x)assert(tour.step()==z);}
    void check(Scratch&w,const Data&d){
        w.reset(d.m);w.seed=d.mark;
        w.v.single(d);visit(Packed{w.v.A.data(),w.seed});assert(compact(w)==fold);
        w.compose();visit(Advance(w.split.data(),w.seed,w.b1));assert(ahead(w)==fold);
        w.big(d);visit(Large{w.wide.data(),w.seed});assert(big(w)==fold);
        int p=w.through<false>(d);visit(Packed{w.split.data(),w.seed});assert(packed(w)==fold);
        V target=w.split;
        for(int k=0;k<2;k++){
            std::fill(w.split.begin(),w.split.end(),0xcdcdcdcd);
            std::fill(w.letter.begin(),w.letter.end(),0xdc);
            int h=k?w.through<true,true>(d):w.through<true>(d);
            assert(p==h);
            visit(Advance(w.split.data(),w.seed,w.b1));assert(ahead(w)==fold);
            int j=0;
            for(int i=0;i<p;i++)if(w.split[i]!=0xcdcdcdcd){
                U y=loc(target[i]),z=loc(target[y]);
                assert(w.split[i]==((target[i]&~high)|tag(z)));++j;
            }
            assert(j==d.m);
        }
    }
    void output(const Data&d,const Bytes&f,U key)const{
        Bytes bytes,v;
        for(auto z:x){
            auto&t=d.dict.at(z);
            bytes.insert(bytes.end(),t.rbegin(),t.rend());
        }
        assert(bytes.size()==size_t(d.n));
        int k=0,prev=-1;
        for(auto it=bytes.rbegin();it!=bytes.rend();++it){
            int a=*it;
            if(k==4){v.insert(v.end(),a,prev);k=0;prev=-1;}
            else{v.push_back(a);k=a==prev?k+1:1;prev=a;}
        }
        assert(k!=4&&f.size()==v.size()+4);
        assert(std::equal(v.begin(),v.end(),f.begin()+4)&&crc(v)==key);
    }
};
void synthetic_cases(){
    std::mt19937 g(71);Scratch w;int c=0;L v=0;
    for(int m:{1,2,3,4,5,7,8,9,15,16,33,68,257,1043,65535,65536,65537,90000,131072,131073,196608,262144}){
        for(int j=0;j<(m<4096?20:3);j++){
            Data d{};d.m=m;d.mark=g()%m;
            V b,len;
            // Each interval of T receives a shuffled S destination of
            // its length. Fill exactly to page boundaries to test gaps.
            int t=0;while(t<m){
                int l=std::min({m-t,65536-(t%65536),1+int(g()%1024)});
                b.push_back(t);len.push_back(l);t+=l;
            }
            V a(len.size());std::iota(a.begin(),a.end(),0);std::shuffle(a.begin(),a.end(),g);
            V mapped(len.size());t=0;
            for(U i:a){mapped[i]=t;t+=len[i];}
            for(int i=0;i<256;i++)d.dict.push_back(Bytes{Y(i)});
            for(U i=0;i<len.size();++i){
                int x=b[i]/1024;
                d.bands.push_back({int(b[i]+len[i]),int(mapped[i]),x});
                d.letters.insert(d.letters.end(),len[i],x);
            }
            // Never permit a literal group to straddle the page boundary.
            std::shuffle(d.letters.begin(),d.letters.end(),g);
            Trace z(d);z.check(w,d);++c;v+=m;
        }
    }
    std::cout<<"synthetic "<<c<<" "<<v<<'\n';
}
int main(int argc,char**argv){
    synthetic_cases();if(argc==1)return 0;
    assert(argc==3);Scratch w;int blocks=0;L m=0,n=0,final=0,r=0;
    for(int i=0;i<431;i++){
        U k=key(argv[1],i);
        if(!std::filesystem::exists(argv[2]+std::string("/")+std::to_string(k)+".bands"))continue;
        auto d=Data::load(argv[2],k);assert(d.dict.size()<=4096);
        Trace z(d);z.check(w,d);auto f=file(stem(argv[1],i)+".block");z.output(d,f,k);
        m+=d.m;n+=d.n;final+=f.size()-4;r+=w.through<true>(d);++blocks;
    }
    std::cout<<"blocks "<<blocks<<" m "<<m<<" encoded "<<n<<" output "<<final<<" slots "<<r<<'\n';
}
