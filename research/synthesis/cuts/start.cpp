#include "../diagonal/test.hpp"
#include <iostream>
int main(int argc,char**argv) {
    assert(argc>1);
    long n=0,r=0,h=0,a=0,u=0;
    for(int i=0;i<431;i++){
        auto c=diag::read(diag::stem(argv[1],i));
        if(c.n<450000)continue;
        n+=c.n;r+=c.runs.size();
        diag::Bytes cut(c.n+1);
        for(auto x:c.runs) cut[x.dest]=1;
        int b=0,m=0;
        for(int j=1;j<=c.n;++j)if(cut[j]||j==c.n){
            while(c.runs[m].source+c.runs[m].len<=b)++m;
            if(c.runs[m].source+c.runs[m].len<j){a++;h+=j-b;
                int d=m;while(c.runs[d].source<j){u++;++d;if(d==int(c.runs.size()))break;}
            }
            b=j;
        }
    }
    std::cout<<n<<" runs "<<r<<" active "<<a<<" slots "<<h<<" arcs "<<u<<"\n";
}
