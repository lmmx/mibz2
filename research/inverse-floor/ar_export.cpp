// Unpruned grammar-free first-use tape. The emitted raw scratch is a
// constructor input for AS only and is never part of an evaluator's supply.
#define RECORD_AR
#include "firstwrite.hpp"
using namespace burst;using namespace std;
using Clock=chrono::steady_clock;
void psi(Ink&q,const Input&s,V<Part>&sorted){
    q.n=q.end=s.n;q.m=1;q.mark=0;
    if(q.output.size()<s.n)q.output.resize(s.n);
    q.p.clear();q.stack.clear();q.page.clear();q.bands.clear();q.c={};
    for(auto&z:q.entrances)z.clear();
    array<u,256> freq{},pos{},buckets{},start{};
    for(u x:s.r){freq[x&255]+=x>>8;buckets[x&255]++;}
    exclusive_scan(freq.begin(),freq.end(),pos.begin(),0u);
    exclusive_scan(buckets.begin(),buckets.end(),start.begin(),0u);
    u i=0;
    sorted.resize(s.r.size());
    for(u x:s.r){
        auto a=x&255,w=x>>8;
        sorted[start[a]++]={pos[a],i,w,a};pos[a]+=w;i+=w;
    }
    for(auto t:sorted){
        u k=s.p-t.from;
        if(k<t.w){
            if(k)q.p.push_back({t.from,t.to,k,t.a,0,0});
            q.p.push_back({s.p,0,1,256,0,0});
            q.entrances[t.a].push_back({t.to+k,1});
            if(k+1<t.w)q.p.push_back({s.p+1,t.to+k+1,t.w-k-1,t.a,0,0});
        }else q.p.push_back({t.from,t.to,t.w,t.a,0,0});
    }
    u j=0;
    for(u i=0;i<s.n;i+=16){
        while(i>=q.p[j].from+q.p[j].w)j++;
        q.page.push_back(j);
    }
}
void put(ostream&o,u x){o.write(reinterpret_cast<char*>(&x),4);}
int main(int argc,char**argv){
    assert(argc==4);ifstream in(argv[1],ios::binary),ref(argv[2],ios::binary);
    ofstream out(argv[3],ios::binary);assert(in&&ref&&out);
    Input s;u block=0;Ink q[2];V<Part>sorted;
    cout<<"block\tforward\tn\tliteral\tcopies\tsaved\tsetup_ns\twrite_ns\treflect_ns\tcapacity\n";
    while(s.read(in,ref)){
        for(u d=0;d<=1;d++){
            auto&a=q[d];a.diary.clear();
            auto t=Clock::now();
            if(d)psi(a,s,sorted);else a.setup<false>(s,0);
            auto ready=Clock::now();
            a.write<true>();
            assert(a.end==0);
            auto done=Clock::now();
            if(d){
                reverse(a.output.begin(),a.output.begin()+s.n);
                for(auto&z:a.diary){z.dst=s.n-z.dst-z.len;z.src=s.n-z.src-z.len;}
            }else reverse(a.diary.begin(),a.diary.end());
            auto end=Clock::now();
            assert(!memcmp(a.output.data(),s.truth.data(),s.n));
            u x=0;
            for(auto z:a.diary){
                assert(z.dst>=x&&z.dst+z.len<=s.n&&z.src+z.len<=s.n);
                assert(d?z.src+z.len<=z.dst:z.dst+z.len<=z.src);
                assert(!memcmp(s.truth.data()+z.dst,s.truth.data()+z.src,z.len));
                x=z.dst+z.len;
            }
            put(out,s.n);put(out,a.diary.size());
            if(!d)out.write(reinterpret_cast<char*>(a.output.data()),s.n);
            static_assert(sizeof(Ink::Copy)==12);
            out.write(reinterpret_cast<char*>(a.diary.data()),a.diary.size()*12);
            assert(out);
            auto ns=[](Clock::duration t){return chrono::duration_cast<chrono::nanoseconds>(t).count();};
            cout<<block<<'\t'<<d<<'\t'<<s.n<<'\t'<<a.c.symbols+1<<'\t'<<a.c.copies<<'\t'<<a.diary.size()<<'\t'
                <<ns(ready-t)<<'\t'<<ns(done-ready)<<'\t'<<ns(end-done)<<'\t'
                <<a.capacity()+a.diary.capacity()*12+(d?16*sorted.capacity():0)<<'\n';
        }
        block++;
    }
    cerr<<block<<" raw histories checked\n";
}
