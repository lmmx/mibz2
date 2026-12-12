#pragma once
// AVL sequence of ordinal intervals. No holes or slots are materialized.
// Append one packet. Delete a contiguous prefix of the span at a rank.
#include "branch.hpp"
namespace chains {
using namespace branch;
struct Range{u id,first,width;};
struct AVL{
    struct Node{
        u left,right,height,count;
        Range r;
    };
    V<Node> t{Node{}};
    u root=0,peak=0,used=0,free=0,reads=0;
    u count()const{return t[root].count;}
    u add(Range r){
        u id=free;
        if(!id){id=t.size();t.push_back({});}
        else free=t[free].left;
        t[id]={0,0,1,r.width,r};
        ++used;peak=max(peak,used);
        return id;
    }
    void remove(u i){
        t[i].left=free;free=i;--used;
    }
    void refresh(u i){
        auto&x=t[i];
        x.height=1+max(t[x.left].height,t[x.right].height);
        x.count=x.r.width+t[x.left].count+t[x.right].count;
    }
    int slope(u i)const{return int(t[t[i].left].height)-int(t[t[i].right].height);}
    u right(u i){
        u j=t[i].left;t[i].left=t[j].right;t[j].right=i;
        refresh(i);refresh(j);return j;
    }
    u left(u i){
        u j=t[i].right;t[i].right=t[j].left;t[j].left=i;
        refresh(i);refresh(j);return j;
    }
    u fix(u i){
        refresh(i);
        int d=slope(i);
        assert(d>=-2&&d<=2);
        if(d==2){
            if(slope(t[i].left)<0)t[i].left=left(t[i].left);
            return right(i);
        }
        if(d==-2){
            if(slope(t[i].right)>0)t[i].right=right(t[i].right);
            return left(i);
        }
        return i;
    }
    template<bool front>u put(u i,u j){
        if(!i)return j;
        ++reads;
        if constexpr(front)t[i].left=put<front>(t[i].left,j);
        else t[i].right=put<front>(t[i].right,j);
        return fix(i);
    }
    void append(Range r){
        assert(r.width);u i=add(r);root=put<false>(root,i);
    }
    u pop(u i,Range&x){
        ++reads;
        if(!t[i].left){
            x=t[i].r;u q=t[i].right;remove(i);return q;
        }
        t[i].left=pop(t[i].left,x);
        return fix(i);
    }
    u drop(u i,u p,u width,Range&z){
        ++reads;
        assert(i&&p<t[i].count);
        u h=t[t[i].left].count;
        auto r=t[i].r;
        if(p<h)t[i].left=drop(t[i].left,p,width,z);
        else if(p>=h+r.width)t[i].right=drop(t[i].right,p-h-r.width,width,z);
        else{
            p-=h;
            u cnt=min(width,r.width-p);
            z={r.id,r.first+p,cnt};
            if(cnt==r.width){
                if(!t[i].right){
                    u q=t[i].left;remove(i);return q;
                }
                Range x;
                t[i].right=pop(t[i].right,x);t[i].r=x;
            }else if(!p){
                t[i].r.first+=cnt;t[i].r.width-=cnt;
            }else{
                t[i].r.width=p;
                if(p+cnt<r.width){
                    u j=add({r.id,r.first+p+cnt,r.width-p-cnt});
                    t[i].right=put<true>(t[i].right,j);
                }
            }
        }
        return fix(i);
    }
    Range take(u at,u n){
        assert(n&&at+n<=count());
        Range r;root=drop(root,at,n,r);return r;
    }
    u lookup(u p)const{
        u i=root;
        while(i){
            u h=t[t[i].left].count;
            if(p<h)i=t[i].left;
            else{
                p-=h;
                if(p<t[i].r.width)return t[i].r.first+p;
                p-=t[i].r.width;i=t[i].right;
            }
        }
        assert(false);
    }
};
}
