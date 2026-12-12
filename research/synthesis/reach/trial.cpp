#include "rescue.hpp"
#include <chrono>
using namespace reach;
void measure(int id,const Column& c,const std::vector<int>& params,int w) {
    Dense d(c);
    Levels levels(d);
    for(int k:params) {
        while(levels.k<k) levels.advance();
        assert(levels.k==k);
        Atlas t(levels);
        Lap l(c.primary,levels,t);
        int bad=0,hot=0;
        if(k<w) {
            auto e=extra(c.n,w,k,l.marks);
            for(auto q:e) {bad+=q>=k;hot+=q==inf;}
        }
        int cert=witnesses(l,w);
        Rescue r(l,w);
        r.verify(l,w);
        assert(cert*(k+1)<=r.bytes);
        if(id<0) {assert(l.unpacked()==0);continue;}
        assert(d.period==c.n);
        std::cout<<id<<','<<c.n<<','<<w<<','<<k<<','<<t.gram_count<<','<<t.bets<<','
                 <<t.heads<<','<<t.cuts<<','<<t.bank.size()<<','<<t.kept<<','
                 <<l.marks.size()<<','<<bad<<','<<hot<<','<<cert<<','<<r.touched
                 <<','<<r.add.size()<<','<<r.bytes<<std::endl;
    }
}
int main(int argc,char** argv) {
    if(argc==1) {
        int tests=0;
        diag::synthetic([&](const Column& c){
            if(c.n<3) return;
            int w=std::min(6,(c.n+1)/2);
            std::vector<int> ks(w);std::iota(ks.begin(),ks.end(),1);
            measure(-1,c,ks,w);
            tests+=w;
        });
        std::cerr<<tests<<" small cases including short primary cycles\n";
        return 0;
    }
    std::cout<<"block,n,w,k,grams,next,heads,cuts,bank,kept,marks,bad,infinite,witnesses,touched,add,bytes\n";
    auto start=std::chrono::steady_clock::now();
    int large=0;
    for(int i=0;i<431;++i) {
        auto c=diag::read(diag::stem(argv[1],i));
        if(c.n<450000) continue;
        int q=large++;
        if(argc>2 && q%std::stoi(argv[2])) continue;
        measure(i,c,{4,6,8,10,12,14,16,20,24,28,31,32},32);
    }
    std::cerr<<large<<" large blocks enumerated in "<<std::chrono::duration<double>(
        std::chrono::steady_clock::now()-start).count()<<"s\n";
}
