#pragma once
#include "../recency/local.hpp"
namespace sew {
using namespace recency;
struct Port {int mate,width,word;};
struct Letter {int before,after,len,c,mark;};
struct Stats {
    int runs=0,step=0,unit=0,open=0,prefix=0,suffix=0,join=0,close=0;
    int cap=0,left=0,right=0,split=0,rows=0,peak=0,live=0,maxlive=0;
    int depth=0,closed=0,carry=0,maxword=0;
};
// Joining [i,i+k) to the corresponding [f,f+k). All active starts
// are at or above i and all active ends below i. Slots are in F order.
template<bool Words> struct Scan {
    int mark,n,result=-1,start=-1;
    vector<Port> slots;
    vector<Letter> grammar;
    Stats b;
    Cuts at;
    Scan(int p,Cuts c):mark(p),n(c.back()),slots(n),at(c){
        if constexpr(Words)grammar.push_back({0,0,0,0,-1});
    }
    void place(int s,int t,int k,int z){
        assert(s>t&&s<n&&t>=0&&k>0&&s+k<=n&&t+k<=n);
        slots[s]={t,k,z};slots[t]={s,k,z};++b.live;
    }
    void eat(int s,int k){
        Port p=slots[s];
        assert(k<=p.width);--b.live;
        if(p.width>k){
            ++b.split;
            place(std::max(s,p.mate)+k,std::min(s,p.mate)+k,p.width-k,p.word);
        }
    }
    int spell(int l,int c,int r,bool special){
        if constexpr(Words){
            Letter a=grammar[l],z=grammar[r];
            int p=special?a.len:a.mark>=0?a.mark:z.mark<0?-1:a.len+1+z.mark;
            int len=a.len+1+z.len;
            assert((a.mark>=0)+(z.mark>=0)+special<=1);
            b.maxword=std::max(b.maxword,len);
            grammar.push_back({l,r,len,c,p});return int(grammar.size())-1;
        }
        return 0;
    }
    void finish(int k,int w){
        ++b.close;b.closed+=k;
        if constexpr(Words)if(grammar[w].mark>=0){
            assert(k==1&&result<0);result=w;start=grammar[w].mark;
        }
    }
    int i=0,a=0;
    void event(int c,int w){
        ++b.runs;
        int& f=at[c];
        while(w){
            while(a<256&&i>=cuts[a+1])++a;
            assert(a<256);
            int k=std::min(w,cuts[a+1]-i);
            if(i<mark)k=std::min(k,mark-i);else if(i==mark)k=1;
            if(f!=i){
                int q=std::abs(f-i);
                if(q<k){++b.cap;k=q;}
            }
            bool old=f<i,known=i<at[a];
            if(f==i){
                assert(a==c&&!known);
                finish(k,spell(0,c,0,i==mark));
            }else{
                Port x{f,k,0},y{i,k,0};
                if(old){x=slots[f];k=std::min(k,x.width);++b.left;}
                if(known){y=slots[i];k=std::min(k,y.width);++b.right;}
                assert(x.mate>=i&&y.mate<=i&&k>0);
                if(old&&known&&x.mate==i){
                    assert(y.mate==f&&x.width==y.width);
                    eat(f,k);
                    b.rows-=k;
                    finish(k,spell(x.word,c,0,i==mark));
                }else{
                    if(old&&known){
                        assert(x.mate>i&&y.mate!=f);
                        assert(i+k<=x.mate&&(f+k<=y.mate||y.mate+k<=f));
                        ++b.join;b.rows-=k;
                    }else if(old){++b.suffix;}
                    else if(known){++b.prefix;}
                    else{++b.open;b.rows+=k;}
                    if(old)eat(f,k);
                    if(known)eat(i,k);
                    int z=spell(x.word,c,y.word,i==mark);
                    assert(x.mate>=i+k&&y.mate+k<=i+k);
                    place(x.mate,y.mate,k,z);
                }
            }
            ++b.step;b.unit+=k==1;
            b.peak=std::max(b.peak,b.rows);b.maxlive=std::max(b.maxlive,b.live);
            f+=k;i+=k;w-=k;
        }
    }
    Cuts cuts=at;
    // Test harness handoff is ranked widths and a paid histogram.
    // No dense P, sorted run list or absolute output coordinates.
    static Cuts acquire(const Raw& r,Bytes abc){
        Cuts c{};
        for(int j=0;j<int(r.rank.size());j++){
            int d=r.rank[j],a=abc[d];
            std::memmove(abc.data()+1,abc.data(),d);abc[0]=a;c[a+1]+=r.width[j];
        }
        std::partial_sum(c.begin(),c.end(),c.begin());return c;
    }
    void run(const Raw& r,Bytes abc){
        for(int j=0;j<int(r.rank.size());j++){
            int d=r.rank[j],a=abc[d];
            std::memmove(abc.data()+1,abc.data(),d);abc[0]=a;
            event(a,r.width[j]);
        }
        assert(i==n&&!b.live&&!b.rows);
        for(int j=0;j<256;j++)assert(at[j]==cuts[j+1]);
    }
    // Read the final expression at its mark, in order. Negative
    // indices are singleton byte instructions. A scalar decoder here
    // is a delivery control, not a proposed high-performance emitter.
    std::optional<Bytes> emit(){
        if(b.closed!=1)return {};
        assert(result>0&&grammar[result].len==n&&start>=0);
        Bytes raw;raw.reserve(n);
        vector<int> todo{result};
        while(!todo.empty()){
            b.depth=std::max(b.depth,int(todo.size()));
            int j=todo.back();todo.pop_back();
            if(j<0){raw.push_back(Byte(~j));continue;}
            auto u=grammar.at(j);
            if(u.after)todo.push_back(u.after);
            todo.push_back(~u.c);
            if(u.before)todo.push_back(u.before);
        }
        assert(int(raw.size())==n);
        // The mark is on the claim *into* the primary. Start after it.
        std::rotate(raw.begin(),raw.begin()+start+1,raw.end());
        Bytes z;
        int last=-1,k=0;
        for(int c:raw){
            if(k==4){z.insert(z.end(),c,Byte(last));last=-1;k=0;}
            else{k=last==c?k+1:1;last=c;z.push_back(c);}
        }
        if(k==4)return {};
        return z;
    }
};
}
