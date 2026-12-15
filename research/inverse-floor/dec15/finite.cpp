#define RULER_TEST
#include "ruler.cpp"
using Full=std::map<u,std::pair<u,u>>;
using P=std::pair<u,u>;
struct Trial:Test {
    u call(const Bytes&L,const V<u>&psi,u p,u mask,bool guard){
        // S is arbitrary, contains p. Singleton runs force the requested S.
        Block z;z.n=L.size();z.p=p;z.l=L;
        for(u i=0;i<L.size();i++)if(mask>>i&1)z.runs.push_back({i,1,0});
        Lap lap;lap.psi=psi;
        g.build(z,lap,1);census();
        Bytes raw;
        V<u> pos(g.m);
        for(u i=0,x=g.root;i<g.m;i++){
            pos[x]=raw.size();raw.insert(raw.end(),g.ptr(x),g.ptr(x)+g.size(x));x=g.next[x];
        }
        auto n=g.n;
        assert(raw.size()==n);
        V<P> site(n,{256,0});bool safe=n>=5;
        for(auto a:marks){
            u i=pos[a.x]+a.j;
            assert(site[i].first==256);
            site[i]={a.a,a.c};
            if(i<4||a.a==a.c||(raw[(i+1)%n]==a.c&&raw[(i+2)%n]==a.c&&raw[(i+3)%n]==a.c))safe=false;
        }
        Bytes patched,expected;
        for(u i=0;i<n;i++){
            bool equal=true;
            b v=raw[(i+n-1)%n];
            for(u j=2;j<=4;j++)equal&=raw[(i+4*n-j)%n]==v;
            assert(equal==(site[i].first!=256));
            if(equal){
                assert(site[i]==P(v,raw[i]));
                patched.insert(patched.end(),raw[i],v);
            }else patched.push_back(raw[i]);
        }
        u k=0,c=256;
        for(b x: raw)if(k==4){expected.insert(expected.end(),x,b(c));c=256;k=0;}
        else {expected.push_back(x);k=c==x?k+1:1;c=x;}
        if(guard&&safe)assert(k!=4&&expected==patched);
        return safe;
    }
};
int main(){
    wide trials=0,pass=0,any=0,wrapped=0;
    for(u n=1;n<=10;n++)for(u w=0;w<(1u<<n);w++){
        Bytes l;for(u i=0;i<n;i++)l.push_back(w>>i&1);
        V<u> psi;
        for(u a:{0,1})for(u i=0;i<n;i++)if(l[i]==a)psi.push_back(i);
        u d=0;for(u i=0;;){d++;i=psi[i];if(i==0)break;}
        if(d<n)continue;
        for(u mask=1;mask<1u<<n;mask++)for(u p=0;p<n;p++)if(mask>>p&1){
            Trial t;auto ok=t.call(l,psi,p,mask,true);
            pass+=ok;trials++;any+=!t.marks.empty();wrapped+=!t.marks.empty()&&!ok;
        }
    }
    std::cout<<"all "<<trials<<" accepted "<<pass<<" with_marks "<<any<<" nonempty_declines "<<wrapped<<'\n';
}
