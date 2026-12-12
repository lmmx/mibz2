#include "square.hpp"
using namespace squares;
using namespace std;
void solve(int id,int k,const V&T,const Public&g,const Bytes&f,const V&which){
    int n=g.count();
    V next(n,-1),before(n,-1);Bytes p(n),seen(n),z(n);
    auto possible=[&](int x,int y){
        if(g.base[x]==y)return true;
        int i=which[x];return i>=0&&g.base[g.sw[i].other(x)]==y;
    };
    int arcs=0,checked=0,free=0,maxlen=0;
    for(int i=0;i<n;i++){
        int x=g.sw[i].x,y=g.sw[i].y;
        int a=T[x],b=T[y],c=T[g.base[x]],d=T[g.base[y]];
        bool ok=possible(a,c)&&possible(b,d);
        bool other=possible(a,d)&&possible(b,c);
        assert(ok||other);
        if(!(ok&&other)){p[i]=other;continue;}
        int j=which[a];assert(j>=0&&which[b]==j&&before[j]<0);
        before[j]=i;next[i]=j;++arcs;
        p[i]=(c!=g.base[a]);
    }
    auto carry=[&](int i,int l){
        while(i>=0&&!seen[i]){
            int j=next[i];
            z[i]=p[i]^(j<0?0:z[j]);seen[i]=1;
            assert(f[i]==z[i]);++checked;++l;
            i=before[i];
        }
        maxlen=max(l,maxlen);
    };
    for(int i=0;i<n;i++)if(next[i]<0)carry(i,0);
    for(int i=0;i<n;i++)if(!seen[i]){
        z[i]=f[i];seen[i]=1;free++;++checked;
        carry(before[i],1);
    }
    assert(checked==n);
    cout<<id<<','<<k<<','<<g.size()<<','<<n<<','<<arcs<<','<<free<<','<<maxlen<<'\n';
}
int main(int argc,char**argv){
    assert(argc>=3);
    cout<<"block,k,m,switches,arcs,cycles,longest\n";
    for(int i=0;i<(argc>3?atoi(argv[3]):431);i++){
        auto ck=key(argv[1],i);
        if(!filesystem::exists(argv[2]+string("/")+to_string(ck)+".bands"))continue;
        auto d=Data::load(argv[2],ck);auto c=read(stem(argv[1],i));
        Model m(c,d,Split{0},2);auto g=prepare(m,d.mark);auto f=answers(m,d,g);auto truth=g.circuit(f);
        V v=order(truth),b(g.size()),group(g.size(),-1),h(g.size());
        for(int j=0;j<g.size();++j)b[v[j]]=j;
        for(int j=0;j<g.count();++j)group[g.sw[j].x]=group[g.sw[j].y]=j;
        for(int k:{1,2,3,4,5,6,7,8,16,32,64}){
            for(int j=0;j<g.size();j++)h[b[j]]=b[(j+k)%g.size()];
            solve(i,k,h,g,f,group);
        }
    }
}
