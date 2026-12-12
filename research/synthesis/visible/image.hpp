#pragma once
#include "force.hpp"
namespace exposed {
struct Entry32 {uint32_t at,n;};
static_assert(sizeof(Entry32)==8);
struct Image {
    int bits=0,mark=-1;
    vector<uint32_t> route;
    vector<Entry32> book;
    Bytes data;
    int head=0,hidden=0,interior=0,shortest=0;
    Price img()const{return Price(route.size())*4+Price(book.size())*8+data.size();}
    void compile(const Builder& u,const Mesh& t,const Bytes& use,const Outcome& z){
        // A private implementation of every visible word. The closure of
        // visible names also determines a valid induced permutation.
        Bytes closure=use;
        for(int i=t.size();i-->0;)if(closure[i])for(int j:t.v[i].children)closure[j]=1;
        Residual r(u,1);t.use(closure,r);
        std::vector<Bytes> words(u.g.size());
        std::vector<vector<int>> expansions(u.g.size());
        int i=-1;
        for(int j:u.heads){
            ++i;
            if(!closure[i])continue;
            auto& v=words[j];auto& a=expansions[j];
            v.reserve(t.v[i].span);
            for(int h=j;h>=0;h=u.g[h].next){
                int b=u.col.e[h].word-1;v.push_back(b);a.push_back(b);
                for(int l=0;l<u.g[h].count;l++){
                    int k=u.children[u.g[h].begin+l].id;
                    auto& w=words[k];auto& e=expansions[k];
                    v.insert(v.end(),w.begin(),w.end());
                    a.insert(a.end(),e.begin(),e.end());
                }
            }
            assert(int(v.size())==t.v[i].span&&int(a.size())==z.extra[i]+1);
            if(use[i]){
                if(v.size()==1)continue;
                assert(z.reach[i]>0);
                a.assign(1,int(book.size()+256));
                book.push_back({uint32_t(data.size()),uint32_t(v.size())});
                data.insert(data.end(),v.rbegin(),v.rend());
            }else if(v.size()>1&&r.c[j].n)++hidden;
        }
        assert(Price(book.size())==z.tags&&Price(data.size())==z.bank);
        mark=r.mark;head=r.q.n;
        bits=z.n==1?1:32-__builtin_clz(unsigned(z.n-1));
        assert(book.size()+256<=(1u<<(32-bits)));
        route.resize(z.n);
        // Source and target ranks of the induced permutation keep their
        // old numbers. A word lacking a name may insert interior visits.
        int cursor=head;
        vector<int> count(book.size());
        auto put=[&](int a,int b,int tag){
            assert(a>=0&&a<z.n&&b>=0&&b<z.n);
            if(tag>=256)++count.at(tag-256);
            route[a]=(unsigned(tag)<<bits)|unsigned(b);
        };
        for(auto a:r.parts) {
            auto& x=expansions[a.id];
            for(int off=0;off<a.n;off++){
                int start=a.right+off,target=a.left+off;
                if(x.empty())put(start,target,u.col.e[a.id].word-1);
                for(int j=int(x.size());j-->0;){
                    int end=j?cursor++:target;
                    put(start,end,x[j]);start=end;
                }
            }
        }
        assert(cursor==z.n&&img()==z.cost);
        int id=0;
        for(int j=0;j<t.size();j++)if(use[j]&&t.v[j].span>1)assert(count[id++]==z.reach[j]);
        interior=cursor-head;
        if(!count.empty())shortest=*std::min_element(count.begin(),count.end());
    }
    std::optional<Bytes> read()const {
        int p=mark,last=-1,k=0;
        Bytes answer;
        auto emit=[&](int b){
            if(k==4){answer.insert(answer.end(),b,Byte(last));k=0;last=-1;}
            else{k=b==last?k+1:1;last=b;answer.push_back(b);}
        };
        unsigned mask=(1u<<bits)-1;
        for(size_t i=0;i<route.size();++i){
            uint32_t a=route.at(p);
            unsigned t=a>>bits;
            if(t<256)emit(t);
            else{
                auto row=book.at(t-256);
                for(unsigned j=0;j<row.n;j++)emit(data.at(row.at+j));
            }
            p=a&mask;
            if((p==mark)!=(i+1==route.size()))throw std::runtime_error("orbit");
        }
        if(k==4)return {};
        return answer;
    }
};
}
