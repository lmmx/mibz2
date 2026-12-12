#define RECORD_STRICT
#include "firstwrite.hpp"
using namespace burst;using namespace std;
struct Audit{
    Ink a;
    V<u> backwards,next,depth,prior,delta,first;
    wide tests=0,checks=0,caught=0,steps=0;
    void run(const Input&s,u h,bool pin,u block){
        a.setup<false>(s,h);
        backwards.assign(s.n,inf);
        prior.assign(a.p.size(),inf);delta.assign(a.p.size(),0);
        next.assign(a.p.size(),inf);depth.assign(a.p.size(),0);
        first.assign(a.p.size(),inf);
        for(u j=0;j<a.p.size();j++){
            auto t=a.p[j];if(t.a==256)continue;
            fill_n(backwards.begin()+t.to,t.w,j);
        }
        // All conclusions before write. The dense table prices *pulls*
        // only. It does not count as a construction speed measurement.
        wide calls=0,equal=0,later=0,cost=0,yes=0,no=0,peak=0,immediate=0,one=0;
        for(u k=0;k<a.p.size();k++){
            auto z=a.p[k];
            if(z.w==1||z.a==256)continue;
            calls++;
            auto x=z.from,w=z.w;
            u n=0;
            for(;;){
                auto i=backwards[x];cost++;assert(++n<=s.n);
                if(i==inf)break;
                auto q=a.p[i];
                assert(x>=q.to&&x<q.to+q.w&&q.a<256);
                if(x+w>q.to+q.w)break;
                if(q.w==w){
                    assert(x==q.to&&i!=k&&next[i]==inf);
                    next[i]=k;
                    prior[k]=i;delta[k]=n;
                    equal++;later+=n>1;yes+=n;
                    break;
                }
                x=q.from+(x-q.to);
            }
            if(prior[k]==inf){no+=n;immediate+=n==1;}
            one+=n==1;peak=max<wide>(peak,n);
        }
        u longest=0,maxspan=0,single=0,renamed=0,seen=0;
        for(u i=0;i<a.p.size();i++)if(a.p[i].a<256&&a.p[i].w>1&&prior[i]==inf){
            u d=0,len=0;
            for(u j=i;j!=inf;j=next[j]){
                assert(depth[j]==0);depth[j]=++d;first[j]=i;
                assert(a.p[j].w==a.p[i].w);
                len+=delta[j];seen++;
            }
            longest=max(longest,d);maxspan=max(maxspan,len+1);
            if(d==1)single++;
        }
        assert(seen==calls&&yes+no==cost);
        a.write<true>();
        if(!h){
            assert(a.end==0);
            assert(!memcmp(a.output.data(),s.truth.data(),s.n));
        }
        assert(a.prior==prior&&a.delta==delta);
        for(u k=0;k<a.p.size();k++){
            auto z=a.p[k];if(z.w==1||z.a==256)continue;
            assert(z.len);
            auto j=prior[k];
            if(j!=inf){
                // A whole chain shares one landing, and a suffix of the
                // root's LF emission (prefix of the forward spelling).
                auto y=a.p[j],r=a.p[first[k]];
                assert(y.start==z.start&&z.start==r.start&&y.to==z.to&&z.to==r.to);
                assert(y.len==z.len+delta[k]);
                renamed++;
            }
        }
        assert(equal==renamed);tests++;checks+=calls;caught+=equal;steps+=cost;
        if(pin)cout<<block<<'\t'<<h<<'\t'<<calls<<'\t'<<calls-equal<<'\t'<<equal<<'\t'<<later<<'\t'
            <<immediate<<'\t'<<one<<'\t'<<cost<<'\t'<<yes<<'\t'<<no<<'\t'<<peak<<'\t'
            <<longest<<'\t'<<maxspan<<'\t'<<single<<'\t'<<a.c.definitions<<'\t'<<a.c.copies<<'\n';
    }
    void report(){cerr<<"layouts "<<tests<<" decisions "<<checks<<" equal "<<caught<<" total pulls "<<steps<<"\n";}
};
void tiny(){
    Audit v;
    for(u z:{2,3})for(u n=1,top=z;n<=(z==2?15:9);n++,top*=z)for(u k=0;k<top;k++){
        Input s;s.n=n;Bytes l(n);V<u>psi(n);iota(psi.begin(),psi.end(),0u);
        for(u i=0,t=k;i<n;i++,t/=z){
            auto a=t%z;l[i]=b(a);
            if(i&&l[i]==l[i-1])s.r.back()+=256;
            else s.r.push_back(256+a);
        }
        stable_sort(psi.begin(),psi.end(),[&](u x,u y){return l[x]<l[y];});
        u x=0,period=0;do{x=psi[x];period++;}while(x);
        if(period!=n)continue;
        for(u p=0;p<n;p++){
            s.p=p;s.truth.clear();x=p;
            for(u j=0;j<n;j++){x=psi[x];s.truth.push_back(l[x]);}
            for(u h:{0,2,4})v.run(s,h,false,0);
        }
    }
    v.report();
}
int main(int argc,char**argv){
    assert(argc==3);tiny();
    ifstream in(argv[1],ios::binary),ref(argv[2],ios::binary);assert(in&&ref);
    Audit v;u i=0;Input s;
    cout<<"block\th\teligible\tstrict\tequal\tdelayed\timm_strict\tone\tpulls\tyes\tno\tpeak\tlongest\tspan\tsingle\tdefs\tcopies\n";
    while(s.read(in,ref)){
        for(u h:{0,16})v.run(s,h,true,i);
        i++;
    }
    v.report();assert(i==431);
}
