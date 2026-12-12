#pragma once
#include "residue.hpp"
namespace rest {
struct Entry{int word,n;};
struct Program {
    vector<Bytes> book; // forward spelling
    vector<int> arrivals;
    vector<Entry> departures;
    int mark;
    int sources=0,distinct=0,private_count=0;
    size_t local=0,increment=0,raw=0,used=0;
    void build(const Residual& r,bool share,bool direct=false) {
        const auto& u=r.u;
        int size=u.g.size();
        vector<int> names(size);
        for(int j:u.col.L)names[j]=u.col.e[j].word-1;
        vector<Bytes> spell(size);
        std::map<Bytes,int> intern;
        for(int j=0;j<256;++j){book.push_back({Byte(j)});if(share)intern[book.back()]=j;}
        for(int j:u.heads)if(r.built(j)){
            auto& v=spell[j];
            v.reserve(u.g[j].span);
            for(int a=j;a>=0;a=u.g[a].next) {
                v.push_back(u.col.e[a].word-1);
                for(int h=0;h<u.g[a].count;h++){
                    auto& w=spell[u.children[u.g[a].begin+h].id];
                    v.insert(v.end(),w.begin(),w.end());
                }
            }
            assert(int(v.size())==u.g[j].span);
            increment+=v.size();
            if(!r.c[j].n)continue;
            if(direct&&v.size()==1)continue;
            local+=v.size();
            Bytes t(v.rbegin(),v.rend());
            int id=book.size();
            if(share)id=intern.emplace(t,id).first->second;
            if(id==int(book.size())){book.push_back(t);used+=t.size();}
            names[j]=id;
        }
        for(auto x:r.list)if(x.child>=0)increment-=spell[x.k].size();
        int last=-1;
        for(int j:u.col.L)if(r.c[j].n) {
            arrivals.insert(arrivals.end(),r.c[j].n,names[j]);
            sources+=last!=names[j];last=names[j];
        }
        for(auto t:r.parts) {
            int w=names[t.id];
            if(!departures.empty()&&departures.back().word==w)departures.back().n+=t.n;
            else departures.push_back({w,t.n});
        }
        vector<int> freq(book.size());
        for(auto v:arrivals)++freq[v];
        for(int i=0;i<int(freq.size());++i) {
            if(freq[i])++distinct;
            if(freq[i]==1&&i>=256)private_count++;
            raw+=freq[i]*book[i].size();
        }
        assert(raw==unsigned(u.col.n));
        mark=r.mark;
    }
};
// Independent interpreter. No relation to widths, clause offsets,
// reference origin arrays, or the original L, F or orbit.
struct Reader {
    vector<uint32_t> edge;
    Bytes answer;
    int bits=0,n=0;
    bool packed=false;
    vector<int> wide;
    void bind(const Program& a){
        n=a.arrivals.size();assert(n);
        vector<int> head(a.book.size()+1);
        vector<int> queue(n);
        for(int j:a.arrivals)++head[j+1];
        std::partial_sum(head.begin(),head.end(),head.begin());
        auto start=head;
        for(int p=0;p<n;p++)queue[head[a.arrivals[p]]++]=p;
        bits=n==1?1:32-__builtin_clz(unsigned(n-1));
        packed=a.book.size()<=(1u<<(32-bits));
        edge.resize(n);if(!packed)wide.resize(n);
        int z=0;
        for(auto t:a.departures){
            for(int k=0;k<t.n;k++){
                int p=queue[start[t.word]++];
                assert(p<n&&z<n);
                edge[z]=packed?unsigned(p)+(unsigned(t.word)<<bits):unsigned(p);
                if(!packed)wide[z]=t.word;
                ++z;
            }
        }
        assert(head==start&&z==n);
    }
    bool run(const Program& a,int repeat=1){
        int p=a.mark,k=0,last=-1;
        unsigned mask=(1u<<bits)-1;
        for(int lap=0;lap<repeat;lap++)for(int i=0;i<n;i++){
            if(i&&p==a.mark)throw std::runtime_error("short lap");
            unsigned v=edge.at(p);
            int tag=packed?int(v>>bits):wide.at(p);
            for(Byte x:a.book.at(tag)){
                if(k==4){
                    answer.insert(answer.end(),x,Byte(last));
                    k=0;
                }else{
                    k=(last==x?k+1:1);
                    answer.push_back(x);last=x;
                }
            }
            p=v&mask;
            if(i+1==n&&p!=a.mark)throw std::runtime_error("missing closure");
        }
        return k!=4;
    }
    void links(const Residual& r){
        unsigned mask=(1u<<bits)-1;
        assert(r.q.n==n);
        for(auto& t:r.parts)for(int i=0;i<t.n;i++)
            assert((edge[t.right+i]&mask)==unsigned(t.left+i));
    }
    void checked(const Program& a,uint32_t check,const Bytes& y){
        bind(a);
        if(!run(a)||crc(answer)!=check||y.size()!=answer.size()+4||
              !std::equal(answer.begin(),answer.end(),y.begin()+4))throw std::runtime_error("different output");
    }
};
}
