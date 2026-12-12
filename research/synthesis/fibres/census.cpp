#include "windows.hpp"
using namespace fibre;
using std::cout;
int main(int ac,char**av){
    assert(ac>=3);
    cout<<"block,width,code,"<<Metrics::header()<<"\n"<<std::setprecision(13);
    for(int i=0;i<431;i++){
        Block b(av[1],i);Tape v(b);
        if(b.code.size()<20000)continue;
        for(int j=2;j<ac;j++){
            int t=atoi(av[j]),w=abs(t);
            Metrics z;
            v.walk(b,w,t>0,[&](int,const Record& r,const int* rank){
                Label gold[W];Agree s[W];
                auto a=r.evaluate(rank,gold);
                bool seen[W]={};
                auto n=r.reverse(a,z.q,[&](int j,Label h){s[j].see(h);seen[j]|=h==gold[j];});
                for(int j=0;j<r.n;j++)assert(seen[j]);
                z.add(r,a,n,s);
            });
            cout<<i<<","<<w<<","<<(t>0)<<",";z.show(cout);cout<<"\n";
        }
        cout.flush();
    }
}
