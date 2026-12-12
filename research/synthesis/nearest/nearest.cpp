#include "nearest.hpp"
#include "../insert/add.hpp"
#include <random>
using namespace nearest;
using anonq::Tape;
using anonq::make_tape;
int total=0,events=0,exact=0;
Window layout(const vector<Wire>& w){
    Window q;q.count=w.size();
    for(int s:{0,1}){
        auto& v=q.list[s];v.resize(w.size());std::iota(v.begin(),v.end(),0);
        std::sort(v.begin(),v.end(),[&](int i,int j){return s?w[i].f>w[j].f:w[i].l>w[j].l;});
    }
    return q;
}
void test(const Column& c,const Section& s,const vector<Wire>& w,int tag=0,int id=-1,int mode=-1,const Bytes& ref={}){
    int r=w.size();Window t=layout(w);Prior p(t);Near v(c.n,r);++total;
    if(id<0){
        disclose::Builder dense(c.n);
        for(int j=0;j<r;j++){
            for(int a:{0,1}){
                auto pos=[&](int i){return a?w[i].f:w[i].l;};
                int k=r;
                for(int i=0;i<j;i++)if(pos(i)>pos(j)&&(k==r||pos(i)<pos(k)))k=i;
                assert(k==p.right[j].x[a]);
            }
            bool pass=v.add(w[j],j,p.right[j]),allowed=dense.add(w[j]);
            assert(pass&&allowed&&v.b.steps==dense.b.step);++events;
            auto z=v.readback(t,j+1,true);
            auto q=dense.physical();
            std::sort(q.begin(),q.end(),[](Vertex a,Vertex b){return a.l<b.l;});
            assert(z.size()==q.size());
            for(int i=0;i<int(z.size());i++){
                auto a=z[i],b=q[i];
                assert(a.l==b.l&&a.f==b.f&&a.w==b.w&&a.word==b.word);
            }
        }
    }else{bool ok=v.go(w,p);assert(ok);}
    auto h=v.b;
    Decode d(s,v.book,v.readback(t,r));auto z=d.emit(c.n);
    if(id<0){
        Dense a(c);assert(z==a.scalar(c.primary));exact+=bool(z);return;
    }
    assert(z&&z->size()+4==ref.size()&&std::equal(z->begin(),z->end(),ref.begin()+4)&&crc(*z)==c.crc);
    std::cout<<id<<','<<c.n<<','<<tag<<','<<mode<<','<<r<<','<<v.m<<','<<p.pop<<','<<p.peak<<','<<h.steps<<','<<h.one<<','<<h.exact<<','<<h.simple<<','<<h.pure<<','<<h.width<<','<<v.clips<<','<<v.below<<','<<v.unmatched<<','<<v.over<<','<<v.extra<<','<<v.top<<','<<h.cuts<<','<<h.pairs<<','<<h.live<<','<<h.peak<<','<<z->size()<<','<<crc(*z)<<'\n';
}
int main(int argc,char**argv){
    std::mt19937 g(3398);
    auto small=[&](const Column& c){
        if(Dense(c).period!=c.n)return;
        auto u=ColumnWord::source(make_tape(c));vector<char> m(u.runs.size());
        for(auto& a:m)a=bool(g()%3);
        Section s(u,m);auto w=s.w;
        std::shuffle(w.begin(),w.end(),g);
        test(c,s,w);
    };
    synthetic(small);
    for(int i=0;i<2500;i++){
        Bytes x;int m=2+g()%9;
        for(int k=1+g()%40;k;k--)x.insert(x.end(),1+g()%16,Byte(g()%m));
        small(encode(x));
    }
    std::cerr<<total<<" primitive systems "<<events<<" disclosures "<<exact<<" decodes\n";
    if(argc<2)return 0;
    std::cout<<"block,n,tag,mode,r,m,pop,stack,steps,unit,equal,simple,pure,max,upper,lower,both,over,extra,jump,cuts,binary,bands,peak,out,crc\n";
    for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
        auto p=stem(argv[1],i);auto t=Tape::load(p);auto c=read(p);auto u=ColumnWord::source(t);
        auto ref=file(p+".block");
        for(int tag:{-16,0}){
            Section s(u,predict::Plan(u,tag).take);
            for(int method:{2,3,4,5,6,7}){
                auto w=s.w;
                if(tag==0&&method==6)continue;
                if(method==3||method==5||method==7)std::reverse(w.begin(),w.end());
                if(method<4)std::stable_sort(w.begin(),w.end(),[](Wire a,Wire b){return a.w>b.w;});
                else std::stable_sort(w.begin(),w.end(),[&](Wire a,Wire b){return __builtin_clz(unsigned(a.w))/(method/2-1)<__builtin_clz(unsigned(b.w))/(method/2-1);});
                test(c,s,w,tag,i,method,ref);
            }
        }
    }
}
