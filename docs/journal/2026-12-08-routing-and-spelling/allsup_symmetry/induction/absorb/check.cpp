// Read the unmodified rule values observed in a scratch build of Open.
// CHECKS ONLY. Every choice in replay() sees the event prefix alone.
#include <algorithm>
#include <array>
#include <cassert>
#include <cstdint>
#include <fstream>
#include <iostream>
#include <string>
#include <vector>
#ifdef NDEBUG
#error Keep the assertions
#endif
using namespace std;
using U=uint32_t;
using Bits=__uint128_t;
constexpr U mark=1u<<21, mask=(1u<<22)-1;
constexpr Bits low=(Bits(1)<<120)-1;
struct Step {
    U x,y,a,b,l,r,z;
    bool birth()const{return l && r;}
    U holder()const{return a<=b?x:y;}
    bool dies(U side)const{return side==0?a<=b:b<=a;}
};
struct Rule {
    U length=0,l=0,r=0,born=0;
    Bits data=0;
};
struct Root {U node,id,letter,width,code;};
struct Block {
    U rows=0,m=0,nodes=0,shorts=0,ties=0;
    vector<Rule> rules=vector<Rule>(257);
    vector<Step> steps;
    vector<Root> roots;
    void read(istream& in) {
        auto get=[&](){U x=0;in.read(reinterpret_cast<char*>(&x),4);assert(in);return x;};
        assert(get()==0xfeed0071);
        rows=get();m=get();nodes=get();
        vector<U> nm(nodes,~0U),width(nodes,~0U);
        for(U j=1;j<=256;++j)rules[j]={1,0,0,0,j-1};
        auto check=[&](U h){
            U id=h&mask;
            assert(id<rules.size() && (h>>22)==min(1023u,rules[id].length));
            return id;
        };
        U x;
        while((x=get())) {
            U y=get(),a=get(),b=get(),l=check(get()),r=check(get()),zh=get(),z=zh&mask;
            assert(x!=y && a && b && a<=32768 && b<=32768);
            for(auto [i,d,w]:{array<U,3>{x,a,l},array<U,3>{y,b,r}}) {
                assert((nm.at(i)==~0U && w<=256) || (nm[i]==w && width[i]==d));
                nm[i]=w;width[i]=d;
            }
            Step s{x,y,a,b,l,r,z};steps.push_back(s);
            nm[s.holder()]=z;
            if(a<=b)width[y]-=a;else width[x]-=b;
            ties+=a==b;
            if(!s.birth()){assert(l+r==check(zh));continue;}
            U len=rules[l].length+rules[r].length;
            U p=get(),q=get(),t=get(),u=get();
            Bits val=Bits(p)|(Bits(q)<<32)|(Bits(t)<<64)|(Bits(u)<<96);
            assert(z==rules.size() && z<mark);
            if(len<16) {
                ++shorts;
                Bits bytes=rules[l].data|(rules[r].data<<(8*rules[l].length));
                assert(val==(bytes|(Bits(len)<<120)));
            }else assert(p==l && q==r && t==len && u==~0U);
            rules.push_back({len,l,r,U(steps.size()),val&low});
            assert(check(zh)==z);
        }
        assert(get()==steps.size());
        U emitted=0,written=0;
        while((x=get())) {
            U z=check(get()),letter=get(),w=get(),code=get();
            assert(letter<256 && w && (nm.at(x)==z || (nm[x]==~0U && z<=256)));
            roots.push_back({x,z,letter,w,code});
            emitted+=w;written+=w*(rules[z].length+1);
        }
        assert(emitted==m && written==rows);
    }
};
enum Mode { Tail, Join, Forward, Pair, PairTriple };
struct Token {U word=0,width=0;};
// Preserve the original id number on fallback. The marker is free in
// ordinary handles. Pair needs no width bits, PairTriple borrows the
// upper 16 of the *existing* width only while this node owns the token.
Token encode(Mode mode,U id,const Rule& v,U w) {
    if(mode==Pair && v.length==2 && id<32768)
        return {U(v.data)|mark|((id&31)<<16)|((id>>5)<<22),w};
    if(mode==PairTriple && id<65536 && w<=32768 && (v.length==2 || v.length==3)) {
        U x=U(v.data);
        if(v.length==3) {
            if(x&0x808080)return {};
            x=(x&127)|((x>>1)&(127<<7))|((x>>2)&(127<<14));
        }
        return {U((v.length<<22)|mark|x),w|(id<<16)};
    }
    return {};
}
pair<U,Bits> unpack(Mode mode,Token t) {
    assert(t.word&mark);
    if(mode==Pair)return {((t.word>>16)&31)|((t.word>>22)<<5),t.word&65535};
    U x=t.word&(mark-1);
    if(t.word>>22==3)x=(x&127)|((x&(127<<7))<<1)|((x&(127<<14))<<2);
    return {t.width>>16,x};
}
struct Result {
    vector<bool> skipped;
    U attempts=0,absorbed=0,sinks=0,peak=0;
};
Result replay(const Block& b,Mode mode) {
    const auto& v=b.rules;
    Result ans;
    ans.skipped.resize(v.size());
    vector<bool> stored(v.size(),false);
    fill_n(stored.begin(),257,true);
    // token[] represents the two existing node fields, for checking only.
    vector<Token> token(b.nodes);
    U pending=0,owner=0,left=0,right=0,live=0;
    Bits acc=0;
    auto commit=[&](U id) {
        assert(id>256 && !stored[id] && !ans.skipped[id]);
        if(v[id].length>=16)assert(stored[v[id].l] && stored[v[id].r]);
        stored[id]=true;
    };
    auto omit=[&](U id) {
        assert(!stored[id] && !ans.skipped[id]);
        ans.skipped[id]=true;++ans.absorbed;
    };
    for(auto s:b.steps) {
        U length=v[s.l].length+v[s.r].length;
        Bits part[2]={};
        bool fused=false;
        if(mode<=Forward && pending) {
            int side=s.x==owner?0:s.y==owner?1:-1;
            if(side>=0) {
                assert((side?s.r:s.l)==pending);
                if(s.birth() && s.dies(side) && length<=15) {
                    if(mode==Forward)part[side]=acc;
                    else {
                        assert(stored[left] && stored[right]);
                        part[side]=v[left].data|(v[right].data<<(8*v[left].length));
                    }
                    assert(part[side]==v[pending].data);
                    omit(pending);pending=0;fused=true;
                }else if(!s.birth() && s.dies(side) && mode!=Tail) {
                    // Identity transfer, no duplicate owner.
                    owner=s.holder();
                }else {commit(pending);pending=0;}
            }else if(s.birth() || mode==Tail){commit(pending);pending=0;}
        }
        for(U side=0;side<2;++side) {
            U node=side?s.y:s.x,id=side?s.r:s.l;
            if(mode>=Pair && token[node].word) {
                Token t=token[node];
                auto [original,bytes]=unpack(mode,t);
                assert(original==id && bytes==v[id].data && (t.width&65535)==(side?s.b:s.a));
                token[node]={};--live;
                if(!s.birth() && s.dies(side)) {
                    assert(!token[s.holder()].word);
                    token[s.holder()]=t;++live;
                    // If moved to the other tail it is the empty input in
                    // a tie. The only such transfer goes from y to x.
                }else if(s.birth() && s.dies(side) && length<=15 &&
                         (mode==Pair || length>=4)) {
                    omit(id);fused=true;part[side]=bytes;
                }else commit(id);
            }
            if(s.birth()) {
                if(stored[id])part[side]=v[id].data;
                else assert(ans.skipped[id] && length<=15 && part[side]==v[id].data);
            }
        }
        if(!s.birth())continue;
        if(length<=15)assert((part[0]|(part[1]<<(8*v[s.l].length)))==v[s.z].data);
        if(mode==Forward && length<15) {
            assert(!pending);
            pending=s.z;owner=s.holder();
            acc=part[0]|(part[1]<<(8*v[s.l].length));
            assert(acc==v[pending].data);
            ++ans.attempts;ans.peak=1;
        }else if(fused){commit(s.z);++ans.sinks;continue;}
        else if(mode<=Join && length<15) {
            assert(!pending && stored[s.l] && stored[s.r]);
            pending=s.z;owner=s.holder();left=s.l;right=s.r;
            ++ans.attempts;ans.peak=1;
        }else if(auto t=encode(mode,s.z,v[s.z],min(s.a,s.b));t.word) {
            token[s.holder()]=t;++ans.attempts;++live;
            ans.peak=max(ans.peak,live);
        }else commit(s.z);
    }
    if(pending)commit(pending);
    for(Token t:token)if(t.word){commit(unpack(mode,t).first);--live;}
    assert(!live);
    for(auto r:b.roots)assert(stored[r.id]);
    for(U j=257;j<v.size();j++)assert(stored[j]!=ans.skipped[j]);
    // Count *written* absorbing parents, including those flushed later.
    ans.sinks=0;
    for(U j=257;j<v.size();++j)
        if(stored[j] && (ans.skipped[v[j].l] || ans.skipped[v[j].r]))++ans.sinks;
    return ans;
}

// Audit by hindsight only AFTER each causal simulation has made its choices.
void report(U block,const Block& b) {
    const auto& v=b.rules;
    auto forward=replay(b,Forward);
    auto tail=replay(b,Tail),join=replay(b,Join),pair=replay(b,Pair),both=replay(b,PairTriple);
    vector<U> refs(v.size()),roots(v.size()),parent(v.size());
    for(auto r:b.roots)++roots[r.id];
    for(U i=257;i<v.size();++i)for(U x:{v[i].l,v[i].r}) {
        ++refs[x];parent[x]=i;
    }
    U zero=0,single=0,alone=0,short_child=0,eligible=0,adj=0,next=0,parents=0;
    uint64_t gaps=0;
    U eligible2=0,eligible3=0,distinct=0,dead_after=0;
    vector<bool> kept(v.size());
    vector<U> earliest(v.size());
    U finish=0,free_choice=0,adjacent_pairs=0,next_pairs=0,last_adj=0,last_next=0;
    for(U i=257;i<v.size();++i)if(v[i].length>=16)
        kept[v[i].l]=kept[v[i].r]=true;
    vector<bool> visits(v.size());
    vector<int> delta(v.size()+1);
    for(U j=257;j<v.size();++j) {
        assert(refs[j]+roots[j]>0);
        zero+=roots[j]==0;
        dead_after+=!roots[j] && !kept[j];
        single+=refs[j]==1;
        bool only=refs[j]==1 && !roots[j];
        alone+=only;short_child+=only && v[j].length<=15;
        U p=parent[j];
        if(only && v[p].length<=15) {
            ++eligible; if(p>j+1)gaps+=p-j-1;
            earliest[p]=max(earliest[p],j);
            if(!visits[p])++parents;
            visits[p]=true;
            eligible2+=v[j].length==2;eligible3+=v[j].length==3;
            adj+=v[p].born==v[j].born+1;next+=p==j+1;
            ++delta[j];--delta[p];
        }
        for(auto result:{&tail,&join,&forward,&pair,&both})if(result->skipped[j]) {
            assert(only && v[p].length<=15);
            if(result!=&forward)assert(!result->skipped[p]);
            if(result==&tail)assert(v[p].born==v[j].born+1);
            if(result==&join || result==&forward)assert(p==j+1);
            if(result==&pair)assert(v[j].length==2);
            if(result==&both)assert(v[j].length<=3 && v[p].length>=4);
        }
        if(!block && (j==4425 || j==274 || j==378)) {
            for(U id:{j,p}) {
                auto s=b.steps[v[id].born-1];
                cerr<<"id "<<id<<" step "<<v[id].born<<" tails "<<s.x<<"/"<<s.y
                    <<" widths "<<s.a<<"/"<<s.b<<" L "<<s.l<<" R "<<s.r<<" refs "
                    <<refs[id]<<" bands "<<roots[id]<<" bytes";
                for(U k=0;k<v[id].length;k++)cerr<<" "<<hex<<unsigned((v[id].data>>(8*k))&255)<<dec;
                cerr<<" successes "<<tail.skipped[id]<<join.skipped[id]<<forward.skipped[id]<<pair.skipped[id]<<both.skipped[id]<<"\n";
            }
        }
    }
    // Oracle: maximum nonoverlapping intervals with room for one pending
    // child across intervening joins. Parent commits immediately.
    for(U p=257;p<v.size();++p)if(U j=earliest[p]){
        if(j>finish){++free_choice;finish=p;}
        if(j>last_next && j+1==p){++next_pairs;last_next=p;}
        if(j>last_adj && v[j].born+1==v[p].born){++adjacent_pairs;last_adj=p;}
    }
    assert(tail.absorbed==adjacent_pairs && join.absorbed==next_pairs);
    assert(eligible2==pair.absorbed);
    assert(forward.absorbed==next);
    int peak=0,current=0;
    for(int change:delta){current+=change;peak=max(peak,current);}
    assert(current==0);
    for(U i=257;i<v.size();++i)distinct+=v[i].length==2 && !roots[i] && refs[i]==1 && v[parent[i]].length==3;
    cout<<block<<','<<b.rows<<','<<b.m<<','<<b.steps.size()<<','<<b.ties<<','<<v.size()-257
        <<','<<b.shorts<<','<<b.roots.size()<<','<<zero<<','<<single<<','<<alone<<','<<short_child
        <<','<<eligible<<','<<parents<<','<<peak<<','<<adj<<','<<next<<','<<eligible2<<','<<eligible3<<','<<distinct<<','<<dead_after<<','<<free_choice<<','<<gaps;
    for(auto r:{&tail,&join,&forward,&pair,&both})cout<<','<<r->attempts<<','<<r->absorbed<<','<<r->sinks<<','<<r->peak;
    cout<<'\n';
}
int main(int argc,char** argv) {
    assert(argc==2 || argc==3);
    ifstream in(argv[1],ios::binary);assert(in);
    cout<<"block,n,m,steps,ties,rules,short_rules,bands,no_band,one_operand,only_parent,short_child,short_parent,parents,peak_hindsight,adjacent,next_birth,two,three,two_to_three,gone_by_bands,one_slot_oracle,intervening";
    for(string x:{"step","join","forward","pair","token"})for(string y:{"tries","omitted","written_parents","peak"})cout<<','<<x<<'_'<<y;
    cout<<'\n';
    for(U i=0;i<233;++i) {
        Block b;b.read(in);report(i,b);
        if(argc==3) {
            ofstream out(string(argv[2])+"/block-"+to_string(i)+".L.bin",ios::binary);
            auto event=[&](U t,U id,U l,U r,U n){
                U data[]={t,id,l,r,n};
                out.write(reinterpret_cast<const char*>(data),sizeof(data));assert(out);
            };
            for(U j=257;j<b.rules.size();j++){
                auto r=b.rules[j];
                event(0,j,r.l,r.r,r.length);
            }
            for(auto r:b.roots)event(1,r.id,0,0,0);
        }
    }
    assert(in.peek()==EOF);
}
