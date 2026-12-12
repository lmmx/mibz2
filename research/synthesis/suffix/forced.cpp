#include "forced.hpp"
using namespace forced;
int main(){
    std::cout<<"m,n,r,period,charge,skip,powers,active,step,carry,unit,split,longest,results,bound\n";
    for(int m=12;m<=1024;m=m<36?m+1:m<64?64:m*2){
        auto c=family(m);
        Book b;Dense d(c);
        assert(d.period==c.n);
        auto g=Order::make(ColumnWord::source(make_tape(c)));
        assert(g.r()==4*m);
        Profile r;auto a=power(exact(g,b,r),b,r);
        Sweep s(b,a);auto out=s.run();
        int B=0;
        for(int q=m;q>=14;q--)B+=(2*q+2)/3;
        assert(s.b.carry>=B);
        std::cout<<m<<','<<c.n<<','<<g.r()<<','<<d.period<<','<<r.charge<<','<<r.skip<<','<<r.powers<<','<<a.r()<<','<<s.b.step<<','<<s.b.carry<<','<<s.b.unit<<','<<s.b.split<<','<<s.b.longest<<','<<out.r()<<','<<B<<'\n';
    }
}
