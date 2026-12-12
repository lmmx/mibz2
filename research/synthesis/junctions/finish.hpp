#pragma once
#include "peel.hpp"
namespace junctions {
// After the no-split phase, split at one common endpoint's
// first disagreement. Follow only new offers until quiescent.
struct Finish:Peel {
    vector<int> todo;
    int opened=0,initial_live=0,base=0,scanned=0;
    int peak_interval=0,peak_open=0,same=0;
    explicit Finish(const Column& c):Peel(c){}
    void split(int i,int k){
        ++opened;
        int j=e.size();
        Edge v=e[i];int w=v.w;
        assert(k>0&&k<w);
        e[i].w=k;v.w-=k;++live;
        for(int s:{0,1}){
            int l=v.a[s];
            v.a[s]+=k;
            auto& x=b[s][l+k];
            assert(!x.present());x={i,j};
            b[s][l+w].left=j;
        }
        e.push_back(v);
        for(int s:{0,1}){
            int x=e[i].a[s];
            offer(i,s);offer(j,s);
            if(b[1-s][x+k].present()){
                auto t=b[1-s][x+k];offer(t.left,1-s);offer(t.right,1-s);
            }
        }
        todo.push_back(i);todo.push_back(j);
        // At each new common boundary its adjacent arcs are still
        // present by their original names. They will either vanish
        // or be found by the next scan.
    }
    bool finish(int how){
        initial_live=live;base=h.moved;
        for(int i=0;i<int(e.size());i++)if(e[i].w)todo.push_back(i);
        assert(int(todo.size())==live);
        while(live!=1){
            int best=-1,k=0,score=0;
            for(int i:todo)if(e[i].w){
                ++scanned;
                int s=how%2;
                for(int a=0;a<(how>=2?2:1);a++,s=1-s){
                    int l=e[i].a[s];
                    if(!b[1-s][l].present())continue;
                    int j=b[1-s][l].right;
                    assert(j>=0&&e[j].w);
                    if(i==j){assert(i==mark);return false;}
                    int u=e[i].w,v=e[j].w;
                    if(u==v){
                        // A common boundary may start the protected
                        // edge, but then the other edge was eligible.
                        assert(false);
                    }
                    int sc=how==2?std::min(u,v):how==3?-std::abs(u-v):0;
                    if(best==-1||sc>score){
                        best=u>v?i:j;k=std::min(u,v);score=sc;
                    }
                }
                if(best>=0&&how<2)break;
            }
            if(best<0)return false;
            int m=live;
            split(best,k);
            peak_interval=std::max(peak_interval,k);
            while(!q.empty()){
                int a=q.back();q.pop_back();
                int s=a&1,i=a/2;
                if(!can(i,s))continue;
                erase(i,s);
                if(closed)return false;
            }
            assert(live<=m);
            same+=m==live;
            peak_open=std::max(peak_open,m-live);
        }
        assert(e[mark].w==1&&e[mark].a[0]==e[mark].a[1]&&book.len(e[mark].word)==n);
        return true;
    }
    std::optional<Bytes> emit()const{
        Bytes x,out;book.spell(e[mark].word,x);
        std::rotate(x.begin(),x.begin()+phase,x.end());
        int last=-1,k=0;
        for(int c:x){
            if(k==4){out.insert(out.end(),c,Byte(last));last=-1;k=0;}
            else{out.push_back(c);k=c==last?k+1:1;last=c;}
        }
        if(k==4)return {};
        return out;
    }
};
}
