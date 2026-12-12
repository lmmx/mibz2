#pragma once
#include "pair.hpp"
#include "../diagonal/test.hpp"
namespace address {
using namespace stacks;
struct Symbol {int value,len;};
struct Piece {int shift,w,id;};
struct Input {
    Graph g;
    Book book;
    vector<Symbol> edit;
    vector<Report> reports;
    Stats stats;
    vector<int> terminal;
    int mark=-1,final=0,raw=0;
    bool unfinished=false;
    Input()=default;
    int first()const{return 257+edit.size();}
    Symbol symbol(int id)const{return id<=256?Symbol{id-1,1}:edit[id-257];}
    // A marked exterior entry carries the first LF action.
    // Decorate L[x] using the edit at its image, F[LF(x)].
    explicit Input(const Column& c,int t){
        g.V=1;raw=c.n;
        auto pos=diag::counts(c);
        auto plan=diag::project(c,pos);
        unfinished=plan.unfinished;final=plan.output;
        array<vector<Piece>,256> q;
        array<int,257> it{};
        for(auto x:plan.edits){
            int a=int(upper_bound(pos.begin(),pos.end(),x.row)-pos.begin())-1;
            ++it[a+1];
        }
        partial_sum(it.begin(),it.end(),it.begin());
        int x=0,m=0;
        for(auto z:c.runs){
            int a=z.symbol,end=x+z.len,y=pos[a];pos[a]+=z.len;
            auto post=[&](int w,int id,bool cut){
                if(!w)return;
                if(cut){
                    if(x<=c.primary&&c.primary<x+w)mark=m+c.primary-x;
                    q[a].push_back({~m,w,id});
                    if(!g.X.empty()&&g.a[g.X.back()].v<0)g.a[g.X.back()].w+=w;
                    else g.X.push_back(g.add(0,~m,w,0));
                    m+=w;
                }else{
                    int j=g.add(0,0,w,id);
                    g.X.push_back(j);q[a].push_back({j,w,id});
                }
                x+=w;
            };
            auto emit=[&](int e){
                assert(e>=x);
                if(z.len<=t)post(e-x,a+1,true);
                else if(x<=c.primary&&c.primary<e){
                    post(c.primary-x,a+1,false);post(1,a+1,true);post(e-x,a+1,false);
                }else post(e-x,a+1,false);
            };
            int& j=it[a];
            while(j<int(plan.edits.size())&&plan.edits[j].row<y+z.len){
                auto v=plan.edits[j++];
                assert(v.row>=y&&v.copies==a);
                emit(z.source+v.row-y);
                int id=book.r.size();book.r.push_back({{-1,1,unit+v.copies},{}});
                edit.push_back({v.value,v.copies});
                post(1,id,z.len<=t||x==c.primary);
            }
            emit(end);
        }
        assert(x==c.n&&m>0&&mark>=0&&int(book.r.size())==first());
        terminal.resize(m);int h=0;
        for(auto& list:q){
            int last=-1;
            for(auto v:list){
                if(v.shift>=0){g.Y.push_back(v.shift);last=-1;continue;}
                int local=~v.shift;
                if(last==v.id)g.a[g.Y.back()].w+=v.w;
                else g.Y.push_back(g.add(~h,0,v.w,v.id));
                last=v.id;
                for(int i=0;i<v.w;i++)terminal[local+i]=h++;
            }
        }
        assert(h==m&&g.verify()==c.n);
    }
    void solve(){
        while(g.V){
            Round r(g,book,stats,reports);
            g=r.next();
        }
    }
};
}
