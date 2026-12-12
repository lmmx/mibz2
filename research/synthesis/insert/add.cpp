#include "records.hpp"
#include <random>
using namespace disclose;
using anonq::Tape;
using anonq::make_tape;
int trials=0,tests=0,mismatch=0;
void test(int n,vector<Wire> w,const Section* s=nullptr,int id=-1,int tag=-1,int method=-1,uint32_t want=0,const Bytes& ref={}){
    ++trials;
    Census c(n,w);Builder h(n);vector<Wire> old;
    for(int j=0;j<int(w.size());j++){
        auto e=w[j];
        if(id<0)verify(h,e,c.hit[j]);
        bool pass=h.add(e);assert(pass);
        if(id<0){
            ++tests;old.push_back(e);
            if(old.size()<8||old.size()==w.size()||j%19==0)compare(h,old);
        }
    }
    auto v=h.b;
    assert(v.step==v.external+v.inside);
    assert(h.live==1+c.marked-int(w.size()));
    if(v.step!=int(w.size())+c.cost){
        if(mismatch++<3){
            std::cerr<<"mismatch n="<<n<<" R="<<w.size()<<" cost="<<c.cost<<" true="<<v.step-w.size()<<"\n";
            if(n<100)for(auto u:w)std::cerr<<u.l<<' '<<u.f<<' '<<u.w<<'\n';
        }
    }
    if(id<0)return;
    Decode d(*s,h.book,h.table());auto o=d.emit(n);
    assert(o&&o->size()+4==ref.size()&&std::equal(o->begin(),o->end(),ref.begin()+4)&&crc(*o)==want);
    std::cout<<id<<','<<n<<','<<tag<<','<<method<<','<<w.size()<<','<<h.m<<','<<c.marked<<','<<c.seeds<<','<<c.both<<','<<c.with<<','<<c.cost<<','<<c.twice<<','<<v.step<<','<<v.unit<<','<<v.alone<<','<<v.heads<<','<<v.cuts<<','<<v.inside<<','<<v.feedback<<','<<v.repeat<<','<<v.widest<<','<<v.top<<','<<h.live<<','<<h.probes.finds<<','<<h.probes.probes<<','<<h.book.rules.size()-257<<','<<o->size()<<','<<crc(*o)<<'\n';
}
int main(int argc,char**argv){
    std::mt19937 g(5738);
    auto small=[&](const Column& c){
        if(Dense(c).period!=c.n)return;
        auto u=ColumnWord::source(make_tape(c));vector<char> m(u.runs.size());
        for(auto& a:m)a=bool(g()%3);
        Section s(u,m);std::shuffle(s.w.begin(),s.w.end(),g);
        test(c.n,s.w);
    };
    synthetic(small);
    for(int i=0;i<1200;i++){
        Bytes x;int m=2+g()%9;
        for(int k=1+g()%24;k;k--)x.insert(x.end(),1+g()%9,Byte(g()%m));
        small(encode(x));
    }
    std::cerr<<trials<<" synthetic systems "<<tests<<" disclosures "<<mismatch<<" missed prices\n";
    if(argc<2)return 0;
    std::cout<<"block,n,tag,method,r,m,D,S,records,extended,price,twice,steps,unit,simple,heads,cuts,inside,feedback,repeat,widest,top,bands,find,probe,rules,out,crc\n";
    for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
        auto p=stem(argv[1],i);auto t=Tape::load(p);auto u=ColumnWord::source(t);
        auto ref=file(p+".block");
        for(int tag:{-16,0}){
            Section s(u,predict::Plan(u,tag).take);
            for(int method=0;method<4;method++){
                auto w=s.w;
                if(method==1)std::shuffle(w.begin(),w.end(),g);
                if(method>=2)std::stable_sort(w.begin(),w.end(),[=](Wire a,Wire b){return method==2?a.w>b.w:a.w<b.w;});
                test(u.n,w,&s,i,tag,method,t.crc,ref);
            }
        }
    }
    std::cerr<<trials<<" total systems "<<mismatch<<" missed prices\n";
}
