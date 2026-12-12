#include "cone.hpp"
#include <random>
using namespace back;
using std::cout;
struct Lookup {
    int bits;
    vector<int> q;
    Lookup(const Tree&t):bits(*std::max_element(t.lengths.begin(),t.lengths.end())),q(1<<bits,-1){
        for(int i=0;i<=t.end();i++) {
            int l=t.lengths[i],d=bits-l;
            for(int j=t.codes[i]<<d;j<(t.codes[i]+1)<<d;j++){
                assert(q[j]==-1);q[j]=(i<<5)|l;
            }
        }
    }
    int decode(const Block& b,int x)const{return q[b.prefix(x,bits)];}
};
// Decode a multiset of suffixes. Translate each physical bit position
// to the true event *only in the auditor*. Any common event must be true.
struct Verify {
    const Block& b;
    vector<Lookup> l;
    vector<int> idx;
    explicit Verify(const Block& b):b(b),idx(b.pos.back()+1,-1){
        for(auto&t:b.trees)l.emplace_back(t);
        for(int i=0;i<int(b.code.size());i++)idx[b.pos[i]]=i;
    }
    void test(int c,int k,int j,int i,const vector<State>& u,int m,const Probe& q) const{
        int n=b.code.size(),e=n-i;
        vector<int> hit(e),count(e);
        long long probes=0;
        for(auto [x,w,steps]:u){
            int suffix=0;
            for(int p=i;p<i+steps;p++){
                int t=l[b.which[p/50]].decode(b,x);
                assert(t>=0);probes++;
                int s=t>>5,y=x+(t&31);
                int a=idx[x];
                bool match=a>=0&&s==b.code[a]&&y==b.pos[a+1];
                if(match && a>=i) {
                    ++hit[a-i];
                    if(p==a)++count[a-i];
                }
                if(a==n-(i+steps-p)&&match)++suffix;else suffix=0;
                assert((s==b.trees[0].end())==(p+1==i+steps));
                x=y;
            }
            assert(x==b.pos.back()&&w==suffix);
        }
        // We require a known stop of the digit chain. Here the next
        // symbol must also be known at the same bit position.
        int size=u.size(),sites=0,ordinal=0,regions=0,longest=0,tail=0,closed=0,raw=0,all=0,moves=0;
        for(int a=0;a<e;a++){
            if(hit[a]==size){
                ordinal+=count[a]==size;
                regions+=!tail;
                ++sites;
                longest=std::max(longest,++tail);
            }else tail=0;
            int s=b.code[a+i];
            if(s<2||s==b.trees[0].end())continue;
            moves++;
            int d=a+1,length=1,z=1;
            bool known=hit[a]==size;
            while(b.code[d+i]<2){
                known&=hit[d]==size;
                length+=z*(b.code[d+i]+1);
                d++;z*=2;
            }
            all+=length;
            if(known&&hit[d]==size){
                closed++;
                raw+=length;
            }
        }
        assert(tail==m&&m<=sites);
        cout<<c<<","<<k<<","<<j<<","<<e<<","<<size<<","<<m<<","<<sites<<","<<ordinal<<","<<regions<<","<<longest<<","<<closed<<","<<moves<<","<<raw<<","<<all<<","<<q.access<<","<<probes<<"\n";
    }
};
int main(int ac,char**av){
 assert(ac==2);
 cout<<"block,kind,budget,events,starts,tail,known,absolute,regions,longest,closed,moves,rows,possible,reverse,forward\n";
 for(int c=0;c<431;c++){
    Block b(av[1],c);
    int n=b.code.size(),t=b.which.size(),pad=t-(n+49)/50;
    if(n<20000)continue;
    Verify z(b);
    vector<In> a;
    for(auto& tr:b.trees)a.emplace_back(tr);
    int eq=t-1;
    while(eq>0&&b.which[eq-1]==b.which.back())--eq;
    assert(eq<t-pad);
    for(int k=0;k<4;k++){
        int h=k==0?n-1:k==1?(t-pad)*50-1:t*50-1;
        int l=k==0?n-1:k==1?(t-pad-1)*50:(k==3?std::max(eq,t-8):t-8)*50;
        run(b,a,l,h,l-1024,[&](int i,const vector<State>& u,int m,const Probe& q){
            int j=l-i;
            if(j!=1024&&j!=256)return false;
            z.test(c,k,j,i,u,m,q);
            return true;
        });
    }
    cout.flush();
 }
}
