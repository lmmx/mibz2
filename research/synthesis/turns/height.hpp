#pragma once
#include "../suffix/sweep.hpp"
namespace turns {
using namespace suffix;
struct Digit {int rank,w,height;};
struct Band {int n,w,k;};
struct Measures {
    int sides=0,rot=0,ends=0,digits=0,wraps=0,powers=0,settled=0,mark=0,special=0;
    int groups=0,orders=0,pieces=0,names=0,changed=0,newruns=0,assign=0;
    int top=0,depth=0,visits=0,splits=0,births=0,total=0,rises=0;
    long long work=0;
};
struct Side {
    int entries=0,origin=0;
    bool reversed=false;
    vector<Digit> code;
    // Positive spans are rotations, negative spans deaths. The vector
    // covers the current side of one bucket, in physical rank order.
    void record(const vector<int>& spans,int count,bool reverse,int base,int p,int& root,int& offset,Measures& b){
        reversed=reverse;entries=count;origin=base;
        if(!count)return;
        ++b.sides;
        int q=count,front=0,h=0,t=0,e=0;
        int mark=-1,age=0;
        auto emit=[&](int w){
            assert(w>0&&w<=q-front);
            if(mark>=front&&mark<front+w){
                int j=e+mark-front;
                root=base+(reverse?count-1-j:j);offset=h-age;
                mark=-1;++b.mark;
            }else if(mark>=front+w)mark-=w;
            if(!code.empty()&&code.back().rank==front&&code.back().height==h+1)code.back().w+=w;
            else{code.push_back({front,w,h+1});++b.digits;}
            e+=w;q-=w;
            if(front==q){front=0;++h;}
        };
        auto rotate=[&](int w){
            if(!w)return;
            assert(q);
            int s=front+w;
            h+=s/q;front=s%q;
        };
        for(int j=0;j<int(spans.size());j++){
            int v=spans[reverse?spans.size()-1-j:j],w=std::abs(v);
            if(v>0){
                ++b.rot;
                if(t<=p&&p<t+w){
                    rotate(p-t);age=h;mark=front;rotate(w-p+t);
                }else rotate(w);
            }else{
                ++b.ends;
                if(t<=p&&p<t+w){
                    int x=e+p-t;root=base+(reverse?count-1-x:x);offset=0;++b.mark;
                }
                if(w>q-front){int z=q-front;emit(z);w-=z;++b.wraps;}
                emit(w);
            }
            t+=std::abs(v);
        }
        assert(mark<0&&e==count&&!q);
        b.depth=std::max(b.depth,int(code.size()));
        int last=-1;
        for(auto x:code){
            assert(x.height>=last);
            if(x.height!=last){++b.groups;last=x.height;}
            b.powers+=x.height>1;b.special+=(x.height>=4)*x.w;
            if(reverse)b.rises+=(x.height>=4)*x.w;
            b.top=std::max(b.top,x.height);
        }
    }
};
struct Plateau {
    struct Bucket {
        Side left,right;
        int base=0,letter=0;
    };
    vector<Bucket> z;
    vector<suffix::Run> external;
    int m=0,root=-1,offset=-1;
    Measures b;
    // First observation: only self/mismatch pieces within each F bucket,
    // and its number of earlier arrivals. Record the unequal subsequence
    // separately for use if reconstructing the actual derived column.
    bool acquire(const ColumnWord& u){
        vector<int> count(u.size.size());
        int at=0,r=0,used=0;
        for(int a=0;a<int(count.size());a++){
            int C=at,H=C+u.size[a],down=count[a],d=down,up=0;
            vector<int> l,h;
            auto add=[](vector<int>& v,int w){
                if(!w)return;
                if(!v.empty()&&(v.back()<0)==(w<0))v.back()+=w;
                else v.push_back(w);
            };
            int mid=C;
            while(at<H){
                auto t=u.runs.at(r);
                int k=std::min(H-at,t.w-used);
                if(a==t.a){
                    if(!d)return false;
                    if(d>0){add(l,k);mid+=k;}else add(h,k);
                }else{
                    if(!external.empty()&&external.back().a==t.a)external.back().w+=k;
                    else external.push_back({t.a,k});
                    int w=std::min(k,std::max(0,d));
                    add(l,-w);add(h,w-k);
                    mid+=w;up+=k-w;d-=k;
                }
                count[t.a]+=k;used+=k;at+=k;
                if(used==t.w){used=0;++r;}
            }
            z.emplace_back();auto& y=z.back();y.base=m;y.letter=a;
            y.left.record(l,down,false,m,C<=u.p&&u.p<mid?u.p-C:-1,root,offset,b);
            m+=down;
            y.right.record(h,up,true,m,mid<=u.p&&u.p<H?H-1-u.p:-1,root,offset,b);
            m+=up;
        }
        assert(b.mark==1&&offset>=0&&root>=0&&root<m);
        return true;
    }
};
}
