#include "payload.hpp"
#include <chrono>
using namespace std;using namespace payload;
using Clock=chrono::steady_clock;
wide ns(chrono::steady_clock::duration d){return chrono::duration_cast<chrono::nanoseconds>(d).count();}
constexpr u budgets[]={32,128,512,2048,8192};
constexpr u lengths[]={4,8,16,32,64,256,4096,65536};
constexpr u permilles[]={0,100,250,500,600,700,750,800,850,900,950,980,990,995,999,1000};
// A local update at x changes two outside endpoints. No final order
// or string is passed in. The very large arrays are an audit price.
struct Live{
    u n,p,x,joins,active,peak,adjacent,runboth,simple,one,both,maximum;
    V<u> origin,endpoint,length,hist;
    array<u,256> f;
    void reset(u rows,u primary,const array<u,256>&freq){
        n=rows;p=primary;joins=x=active=peak=adjacent=runboth=simple=one=both=0;maximum=1;
        origin.resize(n);iota(origin.begin(),origin.end(),0u);endpoint=origin;
        length.assign(n,1);hist.assign(n+1,0);hist[1]=n;
        exclusive_scan(freq.begin(),freq.end(),f.begin(),0u);
    }
    void disclose(u w,b a){
        u lastx=inf,lasty=inf,bulk=0;
        for(u i=0;i<w;i++,x++){
            u y=f[a]++;
            if(x==p){lastx=lasty=inf;continue;}
            u l=origin[y],r=endpoint[x];
            assert(l!=x&&(l>x||l==p));
            u A=length[l],B=length[x];
            assert(A+B<=n&&hist[A]>0&&hist[B]>0);
            if(A==1&&B==1){++simple;++active;peak=max(peak,active);}
            else if(A>1&&B>1){++both;--active;}
            else ++one;
            hist[A]--;hist[B]--;hist[A+B]++;
            length[l]=A+B;maximum=max(maximum,A+B);
            origin[r]=l;endpoint[l]=r;joins++;
            if(i&&lastx!=inf&&l==lastx+1&&r==lasty+1){++adjacent;bulk++;}
            lastx=l;lasty=r;
        }
        if(w>=2&&bulk==w-1)runboth+=w;
    }
    void verify(const V<u>&order,const Lap&oracle,V<u>&check){
        u begin=0,m=0,seen=0,live=0;
        check.assign(maximum+1,0);
        for(u i=1;i<=n;i++){
            if(i<n&&order[i]<x)continue;
            u j=order[begin],k=order[i-1],w=i-begin;
            assert((j==p||j>=x)&&endpoint[j]==k&&origin[k]==j&&length[j]==w&&w<=maximum);
            m++;++check[w];seen+=w;live+=w>1;
            assert(oracle.when[j]==begin&&oracle.when[k]+1==i);begin=i;
        }
        assert(seen==n&&m==n-joins&&m==n-x+(p<x)&&live==active&&simple+one+both==joins);
        assert(equal(check.begin(),check.end(),hist.begin()));
    }
    void show(){
        cout<<'\t'<<x<<'\t'<<n-joins<<'\t'<<length[p]<<'\t'<<maximum<<'\t'<<active<<'\t'<<peak
            <<'\t'<<simple<<'\t'<<one<<'\t'<<both<<'\t'<<adjacent<<'\t'<<runboth;
        u cnt=0,mass=0;
        array<u,size(lengths)> amount{},count{};
        array<u,size(budgets)> top{};
        u bgt=0,len=size(lengths);
        while(len&&lengths[len-1]>maximum)--len;
        for(u j=maximum;j;j--){
            u c=hist[j];
            while(bgt<size(budgets)&&cnt+c>=budgets[bgt]){
                top[bgt]=mass+j*(budgets[bgt]-cnt);++bgt;
            }
            cnt+=c;mass+=j*c;
            if(len&&lengths[len-1]==j){--len;amount[len]=mass;count[len]=cnt;}
        }
        while(bgt<size(budgets))top[bgt++]=mass;
        assert(cnt==n-joins&&mass==n);
        for(u k=0;k<size(lengths);k++)assert((amount[k]>0)==(maximum>=lengths[k])&&count[k]*lengths[k]<=amount[k]);
        for(u k=0;k<size(lengths);k++)cout<<'\t'<<amount[k]<<'\t'<<count[k];
        for(auto v:top)cout<<'\t'<<v;
        cout<<'\n';
    }
};
int main(int argc,char**argv){
    assert(argc==2);
    Live a;V<u> order,check;
    cout<<"block\tpermille\tn\tbytes\tbits\tbound\tseen_runs\tseen_codes\tspent\tgrant_ns\tinit_ns\tjoin_ns\tx\tfrags\tprefix\tmax\tlive\tpeak\tsimple\tone\tboth\tadjacent\tbulk";
    for(auto l:lengths)cout<<"\tbytes"<<l<<"\tpieces"<<l;
    for(auto k:budgets)cout<<"\ttop"<<k;
    cout<<'\n';
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){
        order.resize(z.n);
        for(u x=0;x<z.n;x++)order[l.when[x]]=x;
        auto begin=Clock::now();
        array<u,256> freq{};
        for(auto&r:z.runs)freq[z.l[r.x]]+=r.w;
        auto grant=Clock::now();a.reset(z.n,z.p,freq);
        auto init=Clock::now();u j=0,known=0;wide time=0;
        for(auto t:permilles){
            u b=wide(z.end-z.beg)*t/1000;
            auto before=Clock::now();
            while(j<z.runs.size()){
                // Next nonzero MTF move or EOB discloses the final
                // width. No run past that point is touched by Live.
                u end=j+1<z.runs.size()?z.runs[j+1].s+1:z.symbol.size();
                if(z.bits[end]>z.beg+b)break;
                auto r=z.runs[j++];assert(a.x==r.x);a.disclose(r.w,z.l[r.x]);known=end;
            }
            time+=ns(Clock::now()-before);
            a.verify(order,l,check);
            cout<<i<<'\t'<<t<<'\t'<<z.n<<'\t'<<l.decoded.size()<<'\t'<<z.end-z.beg<<'\t'<<b<<'\t'
                <<j<<'\t'<<known<<'\t'<<z.bits[known]-z.beg<<'\t'<<ns(grant-begin)<<'\t'<<ns(init-grant)<<'\t'<<time;
            a.show();
        }
        assert(a.joins+1==z.n&&a.length[z.p]==z.n);
    });
}
