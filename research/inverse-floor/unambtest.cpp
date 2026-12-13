#include "unamb.hpp"
#include <map>
using namespace unamb;
V<u> sorted(const Bytes&t){
    u n=t.size();V<u> a(n);std::iota(a.begin(),a.end(),0u);
    std::sort(a.begin(),a.end(),[&](u i,u j){
        for(u h=0;h<n;h++){
            u x=t[(i+h)%n],y=t[(j+h)%n];if(x!=y)return x<y;
        }
        return i<j;
    });return a;
}
V<u> key(const Bytes&x,const V<u>&a,u k){
    V<u> z;
    for(u i:a){
        u q=0;for(u j=0;j<k;j++)q=q*3+x[(i+j)%x.size()];
        z.push_back(q);
    }
    return z;
}
void test(u n,u s,u total){
    V<Bytes> all;V<V<u>> idx;
    for(u h=0;h<total;h++){
        Bytes t(n);u g=h;for(auto&x:t){x=g%s;g/=s;}
        auto a=sorted(t);if(!a[0]){all.push_back(t);idx.push_back(a);}
    }
    wide checked=0,omitted=0,swap=0,change=0,crossing=0;
    for(u d=0;d<n;d++){
        std::map<V<u>,u> q;
        V<V<u>> keys;
        for(u i=0;i<all.size();i++){
            keys.push_back(key(all[i],idx[i],d+1));q[keys.back()]++;
        }
        Graph graph;
        for(u i=0;i<all.size();i++){
            auto&z=keys[i];bool any=false;
            for(u j=0;j<n;j++)any|=(!j||z[j]>z[j-1])&&(j+1==n||z[j]<z[j+1]);
            if(!any){omitted++;continue;}
            Scan sc(all[i],idx[i]);assert(sc.edge<=d+1);
            for(u j=0;j<n;j++){
                bool ok=(!j||z[j]>z[j-1])&&(j+1==n||z[j]<z[j+1]);
                assert(sc.free(idx[i][j],d)==ok);
                if(!ok)continue;
                graph.prepare(sc,d,idx[i][j]);checked++;
                Answer a=graph.spans(),b=graph.tree();crossing+=a.last;
                bool exact=q[z]==1;
                assert(a.unique()==exact&&b.unique()==exact);
                if(exact)continue;
                if(b.last)change++;else swap++;
                auto p=graph.alternate(b);Bytes y(n);
                for(u h=0;h<n;h++)y[h]=all[i][p[h]];
                auto r=sorted(y);
                assert(key(y,r,d+1)==z&&key(y,r,n)!=key(all[i],idx[i],n));
            }
        }
    }
    std::cout<<s<<' '<<n<<' '<<total<<' '<<all.size()<<' '<<checked<<' '<<omitted<<' '
        <<swap<<' '<<change<<' '<<crossing<<std::endl;
}
int main(){
    std::cout<<"alphabet n words necklaces anchors omitted swaps changes crossings\n";
    for(u s:{2,3}){
        u k=1;for(u n=1;n<=(s==2?15:10);n++)test(n,s,k*=s);
    }
}
