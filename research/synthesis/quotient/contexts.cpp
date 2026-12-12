#include "states.hpp"
using namespace acts;
using std::cout;
int main(int argc,char**argv){
    if(argc<2)return 1;
    cout<<"block,id,bits,h,seen,prior,later,rank,hi,hiword,total,over16,over8,peakstates,low\n";
    for(int b=0;b<431;b++){
        Block t(argv[1],b);
        for(int id:std::set<int>(t.which.begin(),t.which.end())){
            auto& x=t.trees[id];Shape m(x);
            int h=*std::max_element(x.lengths.begin(),x.lengths.end()),a=0,bits=0;
            t.runs([&](const Tree& u,int l,int r){if(&u==&x)for(int i=l;i<r;i++){
                int n=x.lengths[t.code[i]];bits+=n;a=std::max(a,n);
            }});
            for(int d=0;d<=5;d++)for(int p=0;p<=d;p++) {
                int q=d-p,worst=0,top=0,low=0,key=-1,sum=0,r16=0,r8=0,peak=0;
                for(int c=0;c<1<<d;c++){
                    unsigned finals=0;int first[20]={};
                    for(int s=0;s<m.size();s++) {
                        auto y=m.step(s,c>>q,p);
                        auto z=m.step(y.end,c,q);
                        if(!z.mask)finals|=1u<<z.end;
                        else first[31-__builtin_clz(z.mask)]=1;
                    }
                    int u=__builtin_popcount(finals);
                    peak=std::max(peak,u);
                    int n=u+std::accumulate(first,first+q,0);
                    sum+=n;r16+=n>16;r8+=n>8;
                    if(!c)low=n;
                    if(n>worst)worst=n,key=c;
                    if(c==(1<<d)-1)top=n;
                }
                cout<<b<<","<<id<<","<<bits<<","<<h<<","<<a<<","<<p<<","<<q<<","<<worst<<","<<top<<","<<key<<","<<sum<<","<<r16<<","<<r8<<","<<peak<<","<<low<<"\n";
            }
        }
    }
}
