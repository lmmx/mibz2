#include "demand.hpp"
#include "../diagonal/test.hpp"
#include <random>
using namespace crossing;
#ifdef PERIODIC
constexpr bool wrap=true;
#else
constexpr bool wrap=false;
#endif
void check(const Column& c, int m=0) {
    Dense d(c);
    auto x=d.scalar(c.primary);
    crossing::Stats s;Requests q;Bytes y;
    bool b=direct<true,wrap>(c,y,s,q);
    assert(b==(x.has_value()&&c.n==d.period)&&(!b||*x==y));
    if(m)std::cout<<m<<','<<c.n<<','<<c.runs.size()<<','<<s.chains<<','<<s.steps<<','<<q.main<<','<<q.nested<<','<<q.bytes<<','<<q.extra<<','<<q.peak<<'\n';
}
int main(){
    std::mt19937 rng(123781);
    for(int i=0;i<10000;i++){
        int n=1+rng()%100;
        Bytes x(n);
        int alpha=i%4==0?256:2+i%6;
        for(auto& a:x)a=rng()%alpha;
        if(i%2)check(encode(x));
        else check(from(x,rng()%n));
    }
    std::cout<<"m,n,r,chains,steps,main,nested,bytes,extra,depth\n";
    for(int m=4;m<=8192;m*=2){
        // Text (bc)^m d. The b-rotations sort in ascending text position,
        // then the c-rotations, then the last d-rotation.
        Bytes l{100};l.insert(l.end(),m-1,99);l.insert(l.end(),m,98);l.push_back(99);
        auto c=from(l,0);
        auto s=Dense(c).scalar(0);assert(s&&s->size()==l.size());
        for(int j=0;j<2*m;j++)assert((*s)[j]==98+j%2);
        assert(s->back()==100);
        check(c,m);
    }
}
