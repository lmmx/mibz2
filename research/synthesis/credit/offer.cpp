#include "../lengths/source.hpp"
using namespace codeword;
int main(int ac,char**av){
    assert(ac==2);
    std::cout<<"i,selectors,symbols,end,alphabet,last,n,digits,maximum,maxbit,raw_bound,tight_bound,actual\n";
    for(int i=0;i<431;i++){
        Block u(av[1],i);
        int x=0,n=0,d=0,c=0,m=0;
        for(int h:u.code){
            if(h<=1){
                n+=(h+1)<<x;
                d++;x++;m=std::max(m,x);
            }else{
                c+=h!=int(u.alpha.size())+1;x=0;
            }
        }
        n+=c;
        auto a=read(stem(av[1],i));assert(a.n==n);
        int dec=int(file(stem(av[1],i)+".block").size())-4;
        int full=n+n/5*254;
        int hi=std::max(0,int(u.alpha.back())-1);
        int paid=n+n/5*hi;
        assert(dec<=paid&&paid<=full);
        std::cout<<i<<","<<u.which.size()<<","<<u.code.size()<<","<<u.pos.back()<<","<<u.alpha.size()<<","<<int(u.alpha.back())<<","<<n<<","<<d<<","<<m<<","<<u.pos[0]<<","<<full<<","<<paid<<","<<dec<<"\n";
    }
}
