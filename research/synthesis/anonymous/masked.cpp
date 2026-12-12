#include "masks.hpp"
#include <random>
using namespace anonq;
// Exhaustive order relations on small charts, random associativity on
// a whole word. Empty relations are legal in this algebra.
void basics(){
    vector<Map> q;
    for(int x=0;x<64;x++)for(int y=0;y<64;y++)if(count(x)==count(y))q.push_back({U(x),U(y)});
    for(auto a:q)for(auto b:q){
        auto c=product(a,b);U x=0,y=0;
        for(int i=0;i<6;i++)if((a.x>>i)&1){
            int j=lane(a,i);
            if((b.x>>j)&1){
                int k=lane(b,j);
                x|=U(1)<<i;y|=U(1)<<k;
                assert(lane(c,i)==k);
            }
        }
        assert(c.x==x&&c.y==y);
    }
    std::mt19937_64 rng(12391);
    auto make=[&](){
        auto a=rng(),b=rng();
        int k=std::min(count(a),count(b));
        return Map{_pdep_u64(low(k),a),_pdep_u64(low(k),b)};
    };
    for(int i=0;i<500000;i++){
        auto a=make(),b=make(),c=make();
        auto u=product(a,product(b,c)),v=product(product(a,b),c);
        assert(u.x==v.x&&u.y==v.y);
    }
    std::cerr<<"relations "<<q.size()<<" pair tests "<<q.size()*q.size()<<" associativity 500000\n";
}
Tape make_tape(const Column& c){
    Tape t;t.p=c.primary;
    for(auto r:c.runs)t.alphabet.push_back(r.symbol);
    std::sort(t.alphabet.begin(),t.alphabet.end());
    t.alphabet.erase(std::unique(t.alphabet.begin(),t.alphabet.end()),t.alphabet.end());
    auto a=t.alphabet;
    for(auto r:c.runs){
        auto i=std::find(a.begin(),a.end(),r.symbol);
        int x=i-a.begin();
        if(x){t.a.push_back(x+1);std::rotate(a.begin(),i,i+1);}
        for(int h=r.len-(x!=0);h;h=(h-1)>>1)t.a.push_back((h-1)&1);
    }
    t.a.push_back(int(a.size())+1);
    return t;
}
int main(int argc,char** argv){
    basics();
    int n=0,ok=0;
    diag::synthetic([&](const Column& c){
        auto t=make_tape(c);
        Sizes s;
        Layout l(t,4,s,true);Network a(l);
        auto d=Dense(c);auto ref=d.scalar(c.primary);
        auto test=[&](Charts& u){
            Bytes y;bool b=a.write(u,y);
            ++n;assert(b==(d.period==c.n&&ref.has_value()));
            if(b){++ok;assert(y==*ref);}
        };
        test(a.one);auto two=a.extend(a.one);test(two);auto three=a.extend(two);test(three);
    });
    std::cerr<<"tiny "<<n<<" accepted "<<ok<<"\n";
    if(argc==1)return 0;
    std::cout<<"block,h,n,m,charts,sets,arcs,unit,m4,m16,max,tests,search,decoded,crc\n";
    for(int i=0;i<(argc==2?431:std::atoi(argv[2]));i++){
        auto p=stem(argv[1],i);
        auto t=Tape::load(p);
        auto ref=file(p+".block");
        Sizes s;Layout l(t,4096,s,true);Network a(l);
        assert(a.valid&&a.elements==l.m);
        auto test=[&](Charts& c) {
            assert(c.partition(l.origin)&&c.v.positions==l.m);
            Bytes y;assert(a.write(c,y));
            assert(ref.size()==y.size()+4&&std::equal(y.begin(),y.end(),ref.begin()+4)&&crc(y)==t.crc);
            auto v=c.v;
            std::cout<<i<<','<<c.h<<','<<l.n<<','<<l.m<<','<<c.from.size()<<','<<a.inputs<<','<<v.arcs<<','<<v.unit<<','<<v.a4<<','<<v.a16<<','<<v.longest<<','<<v.tests<<','<<v.search<<','<<y.size()<<','<<t.crc<<'\n';
        };
        test(a.one);auto two=a.extend(a.one);test(two);auto three=a.extend(two);test(three);
    }
}
