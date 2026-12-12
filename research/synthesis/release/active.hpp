#pragma once
#include "cert.hpp"
namespace release {
struct Source {
    Tallies c;
    vector<Band> b;
    vector<Bytes> words;
    int n,mark,m;
private:
    vector<int> queue;
public:
    int reads=0;
    explicit Source(const Data&d):c(count(d.letters,{8,4096})),b(d.bands),words(d.dict),
            n(d.n),mark(d.mark),m(d.m),queue(m){
        std::array<int,256> hist{};
        for(auto&h:c)hist[h.a]+=h.n;
        int i=0;for(auto&x:hist){int z=x;x=i;i+=z;}
        for(int s=0;s<m;s++)queue[hist[d.letters[s]]++]=s;
    }
    int read(int t){reads++;return queue.at(t);}
};
struct Sink{
    Bytes output;
    int count=0,raw=0;
    U crc=0xffffffff;
    void put(Byte a){
        output.push_back(a);
        // Ordinary CRC-32/BZIP2, most significant bit first.
        static const auto table=[](){
            std::array<U,256> values{};
            for(unsigned i=0;i<256;i++){
                U v=i<<24;
                for(int r=0;r<8;r++)v=(v<<1)^(v>>31?0x04c11db7u:0);
                values[i]=v;
            }
            return values;
        }();
        crc=(crc<<8)^table[(crc>>24)^a];
    }
    void append(const Bytes&word){
        for(Byte a:word){
            if(count==4){Byte b=output.back();for(int i=0;i<a;i++)put(b);count=0;}
            else{count=count&&output.back()==a?count+1:1;put(a);}
            raw++;
        }
    }
};
struct Run{
    int x,t,n;
};
struct Result{
    int first=0,initial=0,kb=-1,block=-1,half=-1,all=-1,ranges=0,reads=0,serial=0;
    Sink sink;
};
struct Interpreter{
    // Auxiliary inverses included here to make buying by part or T easy.
    // Do not count only 16-bit names when assessing this acquisition.
    vector<U> T,E,owner;
    vector<Run> runs;
    vector<H> link,labels,N;
    vector<Byte> present;
    int start=0;
    static int step(int x,H y){return (x&57344)*8+y;}
    void name(Source&q){
        runs.clear();
        T.resize(8*65536);E.resize(q.m);N.resize(q.m);
        owner.resize(q.m);
        link.resize(8*65536);labels.resize(8*65536/8);
        present.resize(q.m);
        int t=0,n=0;
        auto put=[&](int x,int s,int h,int a,int w){
            assert(a==q.words[w].back());
            n+=int(q.words[w].size())*h;
            std::iota(T.begin()+x,T.begin()+x+h,t);
            std::iota(N.begin()+s,N.begin()+s+h,x);
            std::iota(E.begin()+t,E.begin()+t+h,x);
            std::fill_n(owner.begin()+t,h,runs.size());
            std::fill(labels.begin()+x/8,labels.begin()+(x+h+7)/8,w);
            runs.push_back({x,t,h});t+=h;
        };
        if(!allocate(q.b,q.c,{8,4096},8,96,true,put)||t!=q.m||n!=q.n)throw std::runtime_error("unsupported");
        start=N[q.mark]+q.mark/4096%8*65536;
        assert(q.reads==0);
    }
    Result execute(Source&q,int mode){
        Result r;int x=start;
        q.reads=0;
        std::fill(present.begin(),present.end(),0);
        for(int i=0;i<q.m;i++){
            if(i&&x==start)throw std::runtime_error("short");
            int t=T.at(x);
            auto &w=q.words[labels.at(x/8)];
            r.sink.append(w);
            int k=r.sink.output.size();
            if(!i){r.first=k;r.initial=q.reads;}
            if(r.kb<0&&k>=1024)r.kb=q.reads;
            if(r.block<0&&k>=65536)r.block=q.reads;
            if(r.half<0&&k>=q.n/2)r.half=q.reads;
            if(i+1==q.m)break;
            if(!present[t]){
                int l,h;
                if(mode==0){
                    auto a=runs.at(owner[t]);l=a.t;h=l+a.n;
                }else{
                    assert(mode>0);
                    l=t/mode*mode;h=std::min(l+mode,q.m);
                }
                r.ranges++;
                for(int u=l;u<h;u++){
                    assert(!present[u]);int s=q.read(u);
                    link[E[u]]=N[s];present[u]=1;
                }
            }
            x=step(x,link[x]);r.serial++;
        }
        if(r.sink.raw!=q.n||r.sink.count==4)throw std::runtime_error("wrong length");
        r.all=q.reads;r.reads=q.reads;return r;
    }
};
}
