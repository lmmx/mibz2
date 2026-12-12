#include "endtags.hpp"
#include <chrono>
using namespace burst;using namespace std;
using Clock=chrono::steady_clock;
wide ns(Clock::duration d){return chrono::duration_cast<chrono::nanoseconds>(d).count();}
struct Audit{
    EndTags e;
    V<u> psi,lf,thin,period;
    Bytes l,raw,want,got,starts;
    V<u> sites,recovered;
    wide sets=0,laps=0,partial=0,wrapped=0,candidates=0,accepted=0,broken=0,firstwrong=0;
    array<bool,256> counts{};
    void derive(Input&s,bool pin,u id){
        auto t=Clock::now();e.derive(s);auto ready=Clock::now();
        auto&v=e.diagonal.cut[3];
        assert(v.size()==e.after.size());
        u d[2]{},f[2]{},h[2]{},runs[2]{},m[2]{};
        wide emit[2]{};
        for(u k=0;k<2;k++){
            auto begin=Clock::now();u at=0,idx=0,stop=0;
            e.parts(s,k,[&](u x,u w,b a,bool yes){
                if(at==stop){
                    assert(idx<s.r.size());
                    stop+=s.r[idx++]>>8;
                }
                assert(x==at&&w&&x+w<=stop&&b(s.r[idx-1])==a);
                if(yes){
                    ++f[k];d[k]+=w;
                    if((s.r[idx-1]>>8)>8)h[k]+=w-u(s.p-at<w);
                    if((s.r[idx-1]>>8)>16)m[k]+=w-u(s.p-at<w);
                }
                ++runs[k];at+=w;
            });
            emit[k]=ns(Clock::now()-begin);
            assert(idx==s.r.size()&&at==s.n&&d[k]==v.size());
        }
        if(pin)cout<<id<<'\t'<<s.n<<'\t'<<s.r.size()<<'\t'<<e.diagonal.d.size()<<'\t'<<v.size()
            <<'\t'<<f[0]<<'\t'<<f[1]<<'\t'<<runs[0]-s.r.size()<<'\t'<<runs[1]-s.r.size()
            <<'\t'<<h[0]<<'\t'<<h[1]<<'\t'<<m[0]<<'\t'<<m[1]
            <<'\t'<<ns(ready-t)<<'\t'<<emit[0]<<'\t'<<emit[1]<<'\n';
        ++sets;
        l.clear();array<u,256> hist{};
        for(auto a:s.r){l.insert(l.end(),a>>8,b(a));hist[b(a)]+=a>>8;}
        exclusive_scan(hist.begin(),hist.end(),hist.begin(),0u);
        psi.resize(s.n);lf.resize(s.n);starts.assign(s.n,0);
        for(u i=0;i<s.n;i++)psi[lf[i]=hist[l[i]]++]=i;
        for(auto x:v){assert(!starts[x]);starts[x]=1;}
        for(auto x:e.after){assert(starts[lf[x]]==1);starts[lf[x]]=2;}
        for(u i=0;i<s.n;i++){
            u j=i;bool expected=true;
            for(u k=0;k<3;k++,j=lf[j])expected&=l[j]==l[lf[j]];
            assert(expected==(starts[i]==2));
        }
    }
    void lap(const Input&s,u p,bool pin){
        ++laps;u x=p;raw.clear();u period=0;
        for(u i=0;i<s.n;i++){x=psi[x];raw.push_back(l[x]);if(x==p&&!period)period=i+1;}
        assert(period);
        partial+=s.n%period!=0;wrapped+=period<s.n;
        if(pin)assert(raw==s.truth&&period==s.n);
        // Greedy independent dense parser, emitting and then consuming
        // four raw bytes at once when equal. Test every count value.
        want.clear();sites.clear();
        u i=0;bool trunc=false;
        while(i<s.n){
            b a=raw[i];u j=i+1;
            while(j<s.n&&j<i+4&&raw[j]==a)j++;
            want.insert(want.end(),j-i,a);
            if(j==i+4){
                if(j==s.n){trunc=true;break;}
                sites.push_back(j);counts[raw[j]]=true;
                want.insert(want.end(),raw[j++],a);
            }
            i=j;
        }
        accepted+=sites.size();broken+=trunc;
        if(pin)assert(!trunc);
        for(bool after:{false,true}){
            Threshold g;
            got.clear();recovered.clear();
            const auto&v=after?e.after:e.diagonal.cut[3];
            auto flag=[&](u y){return binary_search(v.begin(),v.end(),after?psi[y]:y);};
            x=p;
            for(i=0;i<s.n;i++){
                bool marked=flag(x);x=psi[x];got.push_back(l[x]);
                if(marked){
                    candidates+=after;
                    if(g.accept(i)){
                        recovered.push_back(i);b count=got.back();got.pop_back();
                        assert(!got.empty());b a=got.back();got.insert(got.end(),count,a);
                    }
                }
            }
            if(after)firstwrong+=(g.missing(s.n,flag(p))!=trunc);
            assert(g.missing(s.n,flag(x))==trunc&&recovered==sites&&got==want);
        }
    }
    void test(const Bytes&data,u p=inf){
        Input s;s.n=data.size();
        for(auto a:data){
            if(s.r.empty()||b(s.r.back())!=a)s.r.push_back(256+a);
            else s.r.back()+=256;
        }
        s.p=p==inf?0:p;derive(s,false,0);
        if(p==inf)for(u x=0;x<s.n;x++)lap(s,x,false);
        else lap(s,p,false);
    }
    void sample(const Bytes&w){
        V<u> order(w.size());iota(order.begin(),order.end(),0u);
        stable_sort(order.begin(),order.end(),[&](u x,u y){
            for(u j=0;j<w.size();j++){
                b a=w[(x+j)%w.size()],c=w[(y+j)%w.size()];
                if(a!=c)return a<c;
            }
            return false;
        });
        Bytes t;u p=inf;
        for(u x:order){if(!x)p=t.size();t.push_back(w[(x+w.size()-1)%w.size()]);}
        test(t,p);assert(raw==w);
    }
    void report(){
        cerr<<"sets "<<sets<<" laps "<<laps<<" short "<<wrapped<<" nondividing "<<partial
            <<" candidates "<<candidates<<" accepted "<<accepted<<" truncations "<<broken
            <<" errors_if_primary "<<firstwrong<<" counts "<<count(counts.begin(),counts.end(),true)<<'\n';
    }
};
int main(int argc,char**argv){
    assert(argc==3);
    Audit a;
    for(u z:{2,3})for(u n=1,end=z;n<=(z==2?13:8);n++,end*=z)for(u k=0;k<end;k++){
        Bytes t(n);for(u j=0,y=k;j<n;j++,y/=z)t[j]=b(y%z);
        a.test(t);
    }
    for(u c=0;c<256;c++)for(u k=0;k<=10;k++){
        Bytes t{5,5,5,5,b(c),0,0,0,0,b(c),1,1,1,1,b(c)};
        t.insert(t.end(),k,b(c));a.sample(t);reverse(t.begin(),t.end());a.sample(t);
    }
    a.report();assert(a.firstwrong&&count(a.counts.begin(),a.counts.end(),true)==256);
    ifstream in(argv[1],ios::binary),ref(argv[2],ios::binary);assert(in&&ref);Audit z;Input s;u id=0;
    cout<<"block\tn\truns\tdiagonal\tflags\tbefore_groups\tafter_groups\tbefore_extra\tafter_extra\tbefore8\tafter8\tbefore16\tafter16\tderive_ns\tbefore_ns\tafter_ns\n";
    while(s.read(in,ref)){z.derive(s,true,id++);z.lap(s,s.p,true);}
    z.report();assert(id==431&&z.accepted==12029);
}
