#include "pareto.hpp"
using namespace receipt;
int main(int argc,char **argv){
    if(argc!=2)return 2;
    cout<<"block,book,bits,words,h,miss,front,low,round,cap,banks,search,fine,coarse,lower_banks\n";
    visit(argv[1],cin,[&](const Header& b){
        for(int i=0;i<int(b.t.size());i++){
            auto &x=b.t[i];if(x.lut.empty())continue;
            for(int j=x.width;j>=1;j--){
                Ceiling z(x,j);
                if(z.root<0||z.needed>16)continue;
                Capacity c(z);
                int words=0,bits=0,loss=0;
                for(int k=0;k<b.size();k++)if(i==b.sel[k/50]){
                    int d=x.lengths[b.symbol[k]];
                    loss+=j<d || b.symbol[k]==b.eob;
                    bits+=d;words++;
                }
                auto s=c.solve(8);
                int a=c.cost(c.lower,1),b8=c.cost(c.lower,8);
                cout<<b.index<<','<<i<<','<<bits<<','<<words<<','<<j<<','<<loss
                    <<','<<c.front.size()<<','<<a<<','<<b8<<','<<s.least
                    <<','<<s.bank.size()<<','<<s.trials<<','<<c.solve(1).bank.size()
                    <<','<<c.solve(16).bank.size()<<','<<c.solve(8,b8).bank.size()<<'\n';
                break;
            }
        }
    });
}
