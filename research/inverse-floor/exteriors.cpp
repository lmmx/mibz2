#define TRACE_MASS
#define RECORD_AR
#define INCLUDE_TINY_COPIES
#include "firstwrite.hpp"
#include "halos.hpp"
using namespace burst;
using namespace std;
using Clock=chrono::steady_clock;
wide ns(Clock::duration x){return chrono::duration_cast<chrono::nanoseconds>(x).count();}
void put(ostream&o,u x){o.write(reinterpret_cast<char*>(&x),4);}
struct Verify {
    Ink a;
    Halos h;
    V<u> lf,psi,rank,after,par,weight;
    V<Halos::Edge> e;
    Bytes f,bad,raw;
    V<Ink::Copy> plain;
    wide tested=0,all=0,tinywrap=0,full=0,points=0,checked=0,ns0=0,ns1=0;
    bool initialise(const Input&s){
        psi.resize(s.n);lf.resize(s.n);f.resize(s.n);
        array<u,256> next{};
        for(u v:s.r)next[v&255]+=v>>8;
        exclusive_scan(next.begin(),next.end(),next.begin(),0u);
        u i=0;
        for(u v:s.r)for(u j=0;j<v>>8;j++){
            auto y=next[v&255]++;
            psi[y]=i;lf[i++]=y;f[y]=b(v);
        }
        u count=0,at=s.p;
        do{at=psi[at];++count;}while(at!=s.p);
        return count==s.n;
    }
    void marks(const Input&s,bool finite){
        auto t=Clock::now();h.build(s,finite);ns0=ns(Clock::now()-t);
        array<V<u>,4> expected;
        for(u i=0;i<s.n;i++){
            auto x=i;
            array<u,4> r{};
            bool keep=!finite||s.n>=4;
            for(u k=0;k<4;k++){
                if(f[x]!=f[i]){keep=false;break;}
                x=psi[x];r[k]=x;
                if(finite&&k<3&&x==s.p)keep=false;
            }
            if(keep)for(u k=0;k<4;k++)if(!finite||r[k]!=s.p)
                expected[k].push_back(r[k]);
        }
        for(auto&v:expected)sort(v.begin(),v.end());
        assert(h.cut==expected);++all;
        if(finite)tinywrap+=h.crossing;
    }
    void order(const Input&s){
        rank.resize(s.n);raw.resize(s.n);bad.assign(s.n,0);
        u x=s.p;
        for(u i=0;i<s.n;i++){rank[x]=i;raw[i]=f[x];x=psi[x];}
        assert(x==s.p);
        if(!s.truth.empty())assert(s.truth==raw);
        for(u i=0;i+3<s.n;i++)if(raw[i]==raw[i+1]&&raw[i]==raw[i+2]&&raw[i]==raw[i+3])
            fill(bad.begin()+i,bad.begin()+min(s.n,i+5),1);
    }
    void make(const Input&s){
        a.diary.clear();a.setup<false>(s,0);
        a.producer.assign(s.n,inf);a.donor.assign(s.n,inf);
        a.write<true>();assert(!a.end);
        assert(!memcmp(a.output.data(),raw.data(),s.n));
        after.assign(s.n,inf);
        auto t=Clock::now();
        e.assign(a.p.size(),{});
        for(u id=0;id<a.p.size();id++){
            auto z=a.p[id];
            if(!z.len)continue;
            e[id]=h.edge(z.from,z.to,z.w,z.len);
        }
        ns1=ns(Clock::now()-t);
    }
    // The dense comparison sets no bits from geometric data.
    // Outside the first and last four positions every hazard is internal,
    // hence common in all occurrences. Check both fringes independently.
    void edges(){
        for(u id=0;id<a.p.size();id++){
            auto z=a.p[id];if(!z.len)continue;
            assert(z.start+z.len<=a.n&&after[z.start+z.len-1]==inf);
            after[z.start+z.len-1]=id;
            auto c=e[id];
            auto n=z.len,check=min(4u,n);
            array<b,8> actual{},unioned{};
            for(u i=0;i<check;i++){
                actual[i]=(i<c.prefix||i+c.suffix>=n||bad[z.start+i]);
                u j=n-i-1;
                actual[i+4]=(j<c.prefix||j+c.suffix>=n||bad[z.start+j]);
            }
            bool centre=false;
            for(u j=0;j<z.w;j++){
                u l=rank[z.to+j],r=rank[z.from+j];
                assert(l+n==r);
                centre|=l==z.start;
                if(a.n<50)assert(!memcmp(raw.data()+l,raw.data()+z.start,n));
                for(u i=0;i<check;i++){
                    unioned[i]|=bad[l+i];
                    unioned[i+4]|=bad[r-1-i];
                }
            }
            assert(centre&&unioned==actual);
            checked+=z.w;tested++;
        }
    }
    void inspect(const Input&s,u m,bool pin,u block,ostream*out){
        par.assign(s.n,inf);weight.assign(s.n,1);plain.clear();
        u units=0,paid=0,as=0,changed=0,lost=0,events=0;
        auto feed=[&](Ink::Copy z,Halos::Edge c,bool pair){
            u sum=0;
            auto ok=[&](u j){
                return j>=c.prefix&&j+c.suffix<z.len&&!bad[z.src+j]&&(!pair||!bad[z.dst+j]);
            };
            for(u i=0;i<z.len;){
                if(!ok(i)){i++;continue;}
                u b=i++;while(i<z.len&&ok(i))i++;
                if(i-b<m)continue;
                sum+=i-b;
                if(!pair){
                    units++;
                    for(u j=b;j<i;j++){
                        assert(!bad[z.dst+j]&&!bad[z.src+j]);
                        par[z.dst+j]=z.src+j;
                    }
                    if(out)plain.push_back({z.dst+b,z.src+b,i-b});
                }
            }
            return sum;
        };
        for(auto z:a.diary)if(z.len>=m){
            auto j=after[z.src+z.len-1];assert(j!=inf);
            auto t=a.p[j];assert(t.start==z.src&&t.len==z.len);
            auto c=e[j];
            u at=plain.size();
            u regular=feed(z,{},true),common=feed(z,c,false);
            // Within each invocation the fragments were emitted forwards.
            // Keep them in backward order until the whole archive reverses.
            if(out)reverse(plain.begin()+at,plain.end());
            assert(regular>=common);
            as+=regular;paid+=common;changed+=regular!=common;
            events+=(c.prefix||c.suffix);
        }
        for(u i=0;i<s.n;i++)if(par[i]!=inf)weight[par[i]]+=weight[i];
        for(u i=0;i<s.n;i++){
            u p=a.producer[i],w=p==inf?1:a.p[p].w;
            assert(weight[i]<=w);
            if(weight[i]!=w){++lost;assert(par[i]==inf);}
            if(par[i]!=inf)assert(weight[i]<weight[par[i]]);
        }
        if(out){
            reverse(plain.begin(),plain.end());
            u end=0;
            for(auto z:plain){assert(end<=z.dst&&z.len>=m);end=z.dst+z.len;}
            put(*out,s.n);put(*out,plain.size());
            out->write(reinterpret_cast<char*>(raw.data()),s.n);
            static_assert(sizeof(Ink::Copy)==12);
            out->write(reinterpret_cast<char*>(plain.data()),plain.size()*12);
            put(*out,s.n);put(*out,0);assert(*out);
        }
        if(pin)cout<<block<<'\t'<<s.n<<'\t'<<m<<'\t'<<s.r.size()<<'\t'<<h.d.size()<<'\t'<<h.mass<<'\t'
            <<h.cyclic<<'\t'<<h.crossing<<'\t'<<h.lastcut<<'\t'<<events<<'\t'<<changed<<'\t'
            <<as<<'\t'<<paid<<'\t'<<units<<'\t'<<lost<<'\t'<<ns0<<'\t'<<ns1<<'\n';
    }
    void run(const Input&s,bool pin,u block,ostream*out){
        bool single=initialise(s);
        marks(s,false);
        if(pin)assert(single);
        if(!single)return;
        ++full;points+=s.n;
        marks(s,true);order(s);make(s);edges();
        if(pin){
            for(u m:{4,8,16})inspect(s,m,true,block,m==4?out:nullptr);
        }else for(u m=1;m<=8;m++)inspect(s,m,false,0,nullptr);
    }
    void report(){
        cerr<<"mark_checks "<<all<<" full "<<full<<" positions "<<points<<" definitions "<<tested
            <<" occurrences "<<checked<<" removed "<<tinywrap<<"\n";
    }
};
void tiny(){
    Verify v;
    for(u z:{2,3})for(u n=1,top=z;n<=(z==2?16:9);n++,top*=z)for(u k=0;k<top;k++){
        Input s;s.n=n;
        for(u i=0,y=k;i<n;i++,y/=z){
            u a=y%z;
            if(i&&b(s.r.back())==a)s.r.back()+=256;
            else s.r.push_back(256+a);
        }
        // Cycle decomposition does not depend on the mark.
        u count=v.initialise(s)?n:1;
        for(u p=0;p<count;p++){s.p=p;v.run(s,false,0,nullptr);}
    }
    v.report();
}
int main(int argc,char**argv){
    assert(argc==4);tiny();
    ifstream in(argv[1],ios::binary),ref(argv[2],ios::binary);
    ofstream out(argv[3],ios::binary);
    assert(in&&ref&&out);
    Input s;u id=0;Verify v;
    cout<<"block\tn\tmin\truns\tself\tselfmass\tcyc\twrap\tlast\tevents\tchanged\tregular\ttight\tunits\tlost\tmarks_ns\tquery_ns\n";
    while(s.read(in,ref))v.run(s,true,id++,&out);
    v.report();assert(id==431);
}
