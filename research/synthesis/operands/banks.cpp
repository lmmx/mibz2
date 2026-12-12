#include "census.hpp"
using namespace receipt;
namespace {
using A=array<int,8>;
int keys(const A &v,const A &c) {
    int n=0;
    for(int i=1;i<=7;i++)n+=(v[i]-v[i-1])*c[7-i];
    return n;
}
void merge(A &x,const A&y){
    for(int i=1;i<=7;i++)x[i]=max(x[i],y[i]);
}
int limit(const Ceiling &q,int m){
    A c;
    copy_n(q.tails,8,c.begin());
    int ret=1<<20;
    for(int i=0;i<=(m==0?0:7);i++){
        A a{},b{};
        for(auto &v:q.t){
            int f=0;
            switch(m){
                case 0:f=v.bit;break;
                case 1:f=v.height<=i;break;
                case 2:f=v.by[i]!=0;break;
                case 3:f=v.by[i]>=(1<<i)/2;break;
                case 4:f=v.height<=i||v.by[1];break;
            }
            if(f<=0)merge(a,v.by);
            if(f!=0)merge(b,v.by);
        }
        ret=min(ret,1+max(keys(a,c),keys(b,c)));
    }
    return ret;
}
A bycount(const Ceiling&q,bool split){
    A c[8]{},out{};
    for(int i=0;i<=7;i++){
        c[0][i]=1;
        for(int h=1;h<=7;h++)
            for(int d=1;d<=i;d++)c[h][i]+=q.n[d]*c[h-1][i-d];
    }
    out[0]=1;
    for(auto &v:q.t)for(int h=1;h<=7;h++){
        A u;
        copy_n(q.first,8,u.begin());
        out[h]=max(out[h],keys(split?v.by:u,c[h-1]));
    }
    return out;
}
}
int main(int argc,char **argv){
    if(argc!=2)return 2;
    cout<<"block,book,bits,h,k,keys,b,ht,mi,half,cut,sum,top,univ";
    for(int i=1;i<=7;i++)cout<<",t"<<i;
    cout<<",miss\n";
    visit(argv[1],cin,[&](const Header& b){
        for(int i=0;i<int(b.t.size());i++){
            auto &x=b.t[i];if(x.lut.empty())continue;
            int words=0,bits=0,loss[21]{};
            for(int k=0;k<b.size();k++)if(i==b.sel[k/50]){
                int d=x.lengths[b.symbol[k]];
                for(int h=0;h<=x.width;h++)loss[h]+=h<d || b.symbol[k]==b.eob;
                bits+=d;words++;
            }
            for(int j=x.width;j>=1;j--){
                Ceiling z(x,j);
                if(z.root<0 || z.needed>16)continue;
                auto u=bycount(z,true),v=bycount(z,false);
                cout<<b.index<<','<<i<<','<<bits<<','<<j<<','<<z.needed<<','<<z.size;
                for(int k=0;k<5;k++)cout<<','<<limit(z,k);
                cout<<','<<accumulate(u.begin(),u.end(),0)<<','<<*max_element(u.begin(),u.end())
                    <<','<<accumulate(v.begin(),v.end(),0);
                assert(accumulate(v.begin(),v.end(),0)==z.size);
                for(int k=1;k<=7;k++)cout<<','<<u[k];
                cout<<','<<loss[j]<<'\n';
                break;
            }
        }
    });
}
