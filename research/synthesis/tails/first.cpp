#include "solve.hpp"
using namespace fixed_end;
int main(){
    using std::cout;
    for(int n=1;n<=20;n++){
        for(unsigned v=0;v<1u<<n;v++){
            Bytes l(n);for(int i=0;i<n;i++)l[i]=Byte((v>>i)&1);
            Column c=from(l,0);Dense d(c);
            if(d.period!=n)continue;
            for(int p=0;p<n;p++){
                c.primary=p;
                for(char k:std::string("JIRM")){
                    Solve<32> a(c,k);a.go();
                    if(a.wire.c.surprise){
                        cout<<"L=";for(int t:l)cout<<t;
                        cout<<" p="<<p<<" mode="<<k<<" late="<<a.wire.c.surprise<<"\n";
                        cout<<"orbit";
                        int x=p;do{cout<<' '<<x;x=d.psi[x];}while(x!=p);
                        cout<<"\n";
                        for(size_t j=1;j<a.wire.gates.size();j++){
                            auto&g=a.wire.gates[j];auto b=g.a;
                            cout<<"post ["<<b.lo<<','<<b.hi<<") shift "<<b.delta<<" bytes "<<b.bytes<<" at "<<b.at<<"\n";
                        }
                        return 0;
                    }
                }
            }
        }
    }
    return 1;
}
