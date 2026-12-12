#define RECORD_STRICT
#include "descent.hpp"
using namespace burst;using namespace std;
using Clock=chrono::steady_clock;
wide ns(Clock::duration d){return chrono::duration_cast<chrono::nanoseconds>(d).count();}
struct Audit{
    Ink a,q;Descent z;
    wide runs=0,calls=0,failed=0,full=0;
    void run(const Input&s,u h,bool pin,u blk,bool single){
        auto t=Clock::now();q.setup<false>(s,h);auto ready=Clock::now();
        u lo=h?1:2;
        z.order(q,lo);
        auto order=Clock::now();bool ok=z.compile<true>(q);
        auto done=Clock::now();
        ++runs;full+=single;
        if(!ok){failed++;assert(!single);return;}
        a.setup<false>(s,h);
        if(h)a.write<false>();else a.write<true>();
        u symbols=0,total=0,active=0,maxword=0;
        wide expanded=0;
        for(u i=0;i<a.p.size();i++){
            auto b=a.p[i];
            if(b.a==256||b.w<lo)continue;
            auto d=q.p[i];
            assert(d.len&&d.start+d.len<=z.pool.size());
            if(b.len){
                assert(a.prior[i]==z.links[i].prior);
                assert(b.to==d.to&&b.len==d.len);
                assert(!memcmp(z.pool.data()+d.start,a.output.data()+b.start,d.len));
                ++calls;
            }else assert(!single);
            if(z.links[i].prior==inf){
                total+=d.len;maxword=max(maxword,d.len);
                if(b.len)active++;
            }
            expanded+=d.len;
            symbols+=b.w;
        }
        auto c=z.c;
        assert(expanded==c.full&&total==z.pool.size()&&total==c.rendered);
        if(single){
            assert(total-c.unit+c.pieces<=symbols&&active==c.strict);
            // Establish d_i by an independently expanded raw lap, plus
            // the actual forward call counts. Children tiling is also
            // checked against their landing and shared chain geometry.
            V<u> used(q.p.size()),multiplicity(q.p.size());
            auto trace=[&](u i,u w,u x,u remain){
                while(remain){
                    auto id=q.find(x);auto&k=q.p[id];
                    assert(k.a!=256&&k.w>=w&&k.len&&k.len<=remain);
                    u off=x-k.from;assert(off+w<=k.w);
                    used[id]+=i==inf?w:1;multiplicity[id]+=w;
                    x=k.to+off;remain-=k.len;
                }
                return x;
            };
            for(u i=0;i<q.p.size();i++){
                auto b=q.p[i];if(!b.len)continue;
                assert(trace(i,b.w,initial[i],b.len-1)==b.to);
            }
            // Direct unit arrivals come from a complete marked orbit,
            // and include the implicit h=0 singleton leaves.
            if(h){
                u j=0;
                for(u letter=0;letter<256;letter++)for(auto v:a.entrances[letter]){
                    for(u x=v.x;x<v.x+v.w;){
                        auto b=a.bands[j++];
                        auto y=trace(inf,b.w,x,b.len-1);
                        auto d=q.p[q.find(y)];
                        assert(d.a==256&&d.to+y-d.from==b.dst);
                        x+=b.w;
                    }
                }
                assert(j==a.bands.size());
            }else{
                assert(a.bands.size()==1&&a.end==0);
                u x=a.entrances[b(s.truth.back())][0].x;
                for(u j=1;j<q.n;){
                    auto id=q.find(x);auto b=q.p[id];
                    assert(b.a!=256);
                    u left=b.len?b.len:1;
                    if(b.len){
                        used[id]++;multiplicity[id]++;
                        assert(!memcmp(s.truth.data()+s.n-j-left,z.pool.data()+b.start,left));
                    }else assert(b.a==s.truth[s.n-j-1]);
                    x=b.to+(x-b.from);j+=left;
                }
                assert(x==s.p);
            }
            wide proof=c.pieces;
            for(u i=0;i<q.p.size();i++)if(q.p[i].len){
                auto&k=q.p[i];
                assert(used[i]>0&&multiplicity[i]==k.w);
                if(k.w>=2)assert((used[i]>1)==(z.links[i].prior==inf));
                proof+=wide(used[i]-1)*k.len;
            }
            assert(proof==symbols);
        }
        if(pin)cout<<blk<<'\t'<<h<<'\t'<<s.n<<'\t'<<symbols<<'\t'<<c.pieces<<'\t'<<c.classes<<'\t'
            <<c.max_class<<'\t'<<c.strict<<'\t'<<c.equal<<'\t'<<c.wide<<'\t'<<c.probe<<'\t'
            <<c.advance<<'\t'<<c.max_fan<<'\t'<<c.max_links<<'\t'<<c.chain<<'\t'<<maxword<<'\t'
            <<c.rendered<<'\t'<<c.unit<<'\t'<<c.full<<'\t'<<z.capacity()<<'\t'
            <<ns(ready-t)<<'\t'<<ns(order-ready)<<'\t'<<ns(done-order)<<'\n';
    }
    V<u>initial;
    void go(const Input&s,u h,bool pin,u i,bool single){
        a.setup<false>(s,h);initial.clear();
        for(auto z:a.p)initial.push_back(z.to);
        run(s,h,pin,i,single);
    }
    void report(){cerr<<"layouts "<<runs<<" full "<<full<<" verified "<<calls<<" fallback "<<failed<<"\n";}
};
void tiny(){
    Audit v;
    for(u z:{2,3})for(u n=1,top=z;n<=(z==2?11:7);n++,top*=z)for(u k=0;k<top;k++){
        Input s;s.n=n;Bytes l(n);V<u>psi(n);iota(psi.begin(),psi.end(),0u);
        for(u i=0,t=k;i<n;i++,t/=z){
            auto a=t%z;l[i]=b(a);
            if(i&&l[i]==l[i-1])s.r.back()+=256;
            else s.r.push_back(256+a);
        }
        stable_sort(psi.begin(),psi.end(),[&](u x,u y){return l[x]<l[y];});
        u x=0,period=0;do{x=psi[x];period++;}while(x);
        for(u p=0;p<n;p++){
            s.p=p;s.truth.clear();x=p;
            for(u j=0;j<n;j++){x=psi[x];s.truth.push_back(l[x]);}
            for(u h:{0,1,2,4})v.go(s,h,false,0,period==n);
        }
    }
    v.report();
}
int main(int argc,char**argv){
    assert(argc==3);tiny();
    ifstream in(argv[1],ios::binary),ref(argv[2],ios::binary);assert(in&&ref);
    Audit v;u i=0;Input s;
    cout<<"block\th\tn\tvolume\tH\tclasses\tmax_class\tstrict\tequal\twider\tprobe\tadvance\tfan\tlinks\tchain\tlongest\tstored\tunit\tfull\tcapacity\tsetup_ns\torder_ns\twork_ns\n";
    while(s.read(in,ref)){
        for(u h:{0,4,8,16,32})v.go(s,h,true,i,true);
        i++;
    }
    v.report();assert(i==431);
}
