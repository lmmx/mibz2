#include "direct.hpp"
using namespace receipt;
int main(int argc,char **argv){
    if(argc!=2)return 2;
    I steps=0,books=0,slots=0,banks=0,one=0,bad=0,failed=0,bits=0;
    visit(argv[1],cin,[&](const Header &h){
        for(int i=0;i<int(h.t.size());i++){
            auto &x=h.t[i];if(x.lut.empty())continue;
            auto m=make_unique<Machine>();
            bool done=false;
            for(int j=x.width;j>=1;j--){
                Ceiling z(x,j);
                if(z.root<0 || z.needed>16)continue;
                Capacity c(z);
                if(!done){
                    auto s=c.solve(8);
                    m->build(x,z);
                    Binding b;
                    b.fill(c,s,z,*m);
                    b.check(z,*m,steps);
                    slots+=b.occupied;
                    banks+=b.bank.size();
                    books++;
                    done=true;
                }
                Profile v{};
                for(auto &u:c.front)v=join(v,u);
                if(c.cost(c.demand(v))<=256){
                    one++;
                    for(int k=0;k<h.size();k++)if(i==h.sel[k/50]){
                        int d=x.lengths[h.symbol[k]];
                        if(d>j||h.symbol[k]==h.eob)bad++,bits+=d;
                    }
                    break;
                }else if(j==1){
                    failed++;
                }
            }
        }
    });
    cout<<"books "<<books<<" steps "<<steps<<" slots "<<slots<<" banks "<<banks
        <<" single "<<one<<" impossible_at_one "<<failed<<" single_escape "<<bad<<" bits "<<bits<<'\n';
}
