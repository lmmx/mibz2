#pragma once
#include "../pull/pull.hpp"
namespace physical{
using namespace pull;
using U=uint32_t;
constexpr U private_tag=0xfffc0000,mask=(1u<<18)-1;
struct Unfit{};
inline void need(bool condition){if(!condition)throw Unfit{};}
struct Fields{
    U words[4]{},slots[4]{};
    vector<U> location,span;
    Bytes pool;
    Index head;
    int count=0,opened=0,entries=0;
    Fields():location(1u<<18,~0u),span(1u<<16),head(1u<<18){}
    int assign(U w){
        U b=std::min_element(slots,slots+4)-slots;
        U x=(b<<16)+slots[b];
        need(slots[b]+w<=65536);
        slots[b]+=w;
        count+=w;opened++;
        return int(x);
    }
    void name(U x,U word){
        assert(location[x]==~0u);need(word<mask);
        location[x]=private_tag|word;
        head.mark(int(x));
    }
    int missing(U x){
        U w=location[x];
        if(w<private_tag)return -1;
        if(w==~0u)w=location[head.previous(x)];
        assert(w>=private_tag&&w!=~0u);
        return int(w&mask);
    }
    void deposit(U x,U w,U y,const Bytes&text){
        U b=y>>16;
        assert(((x+w-1)>>16)==(x>>16)&&((y+w-1)>>16)==b);
        U q=words[b]++;
        need(q<16383&&pool.size()+text.size()<=(1u<<21)&&text.size()<2048);
        U value=(q<<18)|y;
        span[value>>16]=U(text.size()<<21)|U(pool.size());
        pool.insert(pool.end(),text.begin(),text.end());
        for(U j=0;j<w;j++){
            assert(location[x+j]>=private_tag);
            location[x+j]=value+j;
        }
        entries++;
    }
    U read(U x,Bytes&out,U left)const{
        U a=location[x];
        assert(a<private_tag);
        U op=span[a>>16],w=std::min(left,op>>21);
        auto first=pool.begin()+(op&0x1fffff);
        assert(w>0);
        out.insert(out.end(),first,first+w);
        return a&mask;
    }
};
struct Machine{
    const GraphInput&a;
    Graph g;
    vector<Edge> wire;
    vector<Block> word;
    VI idle;
    Bytes done;
    Fields p;
    int moves=0,probes=0,cleared=0,nodes=0,splits=0;
    explicit Machine(const GraphInput&in):
        a(in),g(a),wire(g.arcs.size()),done(g.r){
        int mark=0;while(a.e[mark].l!=a.p)mark++;
        bind(g.mark[mark].in.first);
    }
    int make(int at,int w,int waiting){
        int id;
        if(!idle.empty()){
            id=idle.back();idle.pop_back();auto&t=word[id];
            t.base=at;t.width=w;t.waiting=waiting;t.next=-1;t.text.clear();
        }else{
            id=word.size();word.push_back({at,w,waiting,-1,{}});
        }
        p.name(at,id);return id;
    }
    void bind(int k){
        auto&v=wire[k];auto e=g.arcs[k];
        assert(v.ticket<0&&v.first<0);
        v.ticket=p.assign(e.len);
        v.first=make(v.ticket,e.len,e.tail);
    }
    void execute(int v){
        assert(!done[v]);done[v]=1;nodes++;
        auto &u=g.mark[v];int start=-1,tail=-1;
        g.each(u.out,[&](Port,int k){
            auto&z=wire[k];if(z.first<0)bind(k);
            if(start<0)start=z.first;else word[tail].next=z.first;
            for(int id=z.first;id>=0;id=word[id].next){
                assert(word[id].waiting==v);
                word[id].text.push_back(a.e[v].word-1);
                tail=id;moves++;
            }
            z.first=-1;
        });
        g.each(u.in,[&](Port h,int k){
            auto&z=wire[k];
            int target=z.ticket,left=h.len;
            if(target<0){assert(!done[h.tail]);z.first=start;}
            while(left){
                int i=start;assert(i>=0);
                if(word[i].width>left){
                    int j=make(word[i].base+left,word[i].width-left,v);
                    word[j].next=word[i].next;
                    word[j].text=word[i].text;
                    word[i].width=left;word[i].next=j;
                    splits++;
                }
                auto&t=word[i];
                start=t.next;left-=t.width;
                if(!left)t.next=-1;
                if(target<0)t.waiting=h.tail;
                else{
                    p.deposit(t.base,t.width,target,t.text);
                    target+=t.width;
                    idle.push_back(i);cleared+=t.width;
                }
            }
        });
        assert(start<0);
    }
    Bytes run(){
        Bytes out;out.reserve(g.n);
        U x=0;
        while(out.size()<U(g.n)){
            int id=p.missing(x);
            if(id>=0){
                assert(U(word[id].base)<=x&&x<U(word[id].base+word[id].width));
                execute(word[id].waiting);
            }else{x=p.read(x,out,g.n-out.size());probes++;}
        }
        for(int v=0;v<g.r;v++)if(!done[v])execute(v);
        assert(p.count==cleared&&nodes==g.r&&idle.size()==word.size());
        assert(p.entries==p.opened+splits);
        return out;
    }
};
} // namespace physical
