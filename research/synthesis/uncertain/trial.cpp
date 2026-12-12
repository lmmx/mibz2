#include "pair.hpp"
using namespace partial;
using std::cout;
int main(int argc,char** argv){
    if(argc<2)return 1;
    int n=argc>2?atoi(argv[2]):431;
    cout<<"block,k,n,abc,atoms,ranges,paired,valid,images,last,alive,loops,tested,fixed0,fixedpos,ms0,mspos,variable,tiedpos,remain,queries,nodes,open,lookups,candidates,confirmed,shifted,zero_alt,live_alt,known_total,full\n";
    for(int i=0;i<n;i++){
        auto col=diag::read(stem(argv[1],i));
        auto ctrl=counts(col);
        for(int w:{2,8,32,128,512,2048}){
            Inv data(col,w);
            const Cuts& c=data.c;
            assert(c==ctrl);
            tally::Reader<Inv> d(data,false);
            Profile p{};CountBill f{};
            Price tests=0,zero=0,yes=0,ms0=0,mspos=0,change=0,tied=0,unknown=0,candidates=0,confirmed=0,shifted=0,zero_alt=0,live_alt=0,known=0;
            for(int a:d.letters){
                auto m=given(data,a);
                Possible s(m,col.n,4,p);
                Joint j{m,f,{}};
                Range u=j.power(0,4);
                bool fixed=true,did=false;
                for(int b:d.letters){
                    ++tests;
                    int l=c[b],h=c[b+1];
                    Range v=j.power(h,4);
                    int g=v.l-u.l,t=v.h-u.h;
                    bool any=s.any(l,h-1);
                    int variable=0;
                    if(!any){
                        assert(!g&&!t);zero++;ms0+=u.l!=u.h;
                    }else if(g!=t){
                        ++change;variable=1;
                    }else if(!g){
                        ++change;++zero_alt;variable=1;
                    }else if(u.l==u.h){
                        ++yes;
                    }else{
                        ++tied;
                        int ok=j.query(l,h,4,g,4096);
                        if(ok<0){++change;++live_alt;variable=1;}
                        if(ok>0){++yes;++mspos;}
                        if(!ok){++unknown;variable=1;}
                    }
                    if(variable)fixed=false;
                    // Separate reference. May reveal real tile order.
                    if(any){
                        int h0=d.power(a,4,h,true).l,l0=d.power(a,4,l,true).l;
                        assert(l0>=u.l&&l0<=u.h&&h0>=v.l&&h0<=v.h);
                        candidates+=h0-l0;did|=h0>l0;
                        if(!variable){
                            assert(h0-l0==g);
                            confirmed+=g;shifted+=(u.l!=u.h)*g;
                        }
                    }
                    u=v;
                }
                known+=fixed;
                if(fixed&&did)assert(confirmed>0);
            }
            assert(zero+yes+change+unknown==tests);
            cout<<i<<","<<w<<","<<col.n<<","<<d.letters.size()<<","<<p.atoms<<","<<p.per<<","<<p.overlaps<<","<<p.valid<<","<<p.images<<","<<p.final<<","<<p.nonempty<<","<<p.loops<<","<<tests<<","<<zero<<","<<yes<<","<<ms0<<","<<mspos<<","<<change<<","<<tied<<","<<unknown<<","<<f.queries<<","<<f.recursion<<","<<f.both<<","<<f.probes<<","<<candidates<<","<<confirmed<<","<<shifted<<","<<zero_alt<<","<<live_alt<<","<<known<<","<<(known==Price(d.letters.size()))<<"\n";
        }
    }
}
