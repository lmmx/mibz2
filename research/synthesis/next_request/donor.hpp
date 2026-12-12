#pragma once
#include "seek.hpp"
namespace exposed{
struct DonorCost{
    int disjoint=0,left=0,right=0,atomic=0,pair=0,triple=0;
    int copies=0,longCopies=0,cover=0,reuse=0,used=0,alias=0;
    int longest=0,both=0,direct=0,source=0,peak=0,hot=0;
    int64_t leftWords=0,rightWords=0,extra=0;
};
struct Piece{
    int a,start,width,b;
};
struct Match{
    int i,j,x,y,l,r;
};
struct Frame{int u,start;};
struct Donors{
    DonorCost z;
    const vector<Half>*incidence=nullptr;
    vector<Piece> part{{0,0,0,0}};
    VI code;
    vector<Match> section;
    vector<Frame> stack;
    std::map<int,int> book;
    Bytes out;
    int focus=-1;
    void init(const vector<Half>&cells,int n){
        code.resize(cells.size());incidence=&cells;out.reserve(n);
    }
    int add(int a,int start,int width,int b){
        assert(width>0&&start>=0&&start+width<=int(out.size()));
        part.push_back({a,start,width,b});
        return int(part.size())-1;
    }
    void copy(int start,int width){
        int k=out.size();
        assert(start>=0&&width>0&&start+width<=k);
        z.copies++;z.longCopies+=width>=16;
        if(width>=16)z.cover+=width;
        z.longest=max(z.longest,width);
        out.resize(k+width);std::memcpy(out.data()+k,out.data()+start,width);
    }
    void give(int v){
        if(v)stack.push_back({v,-1});
        while(!stack.empty()){
            z.peak=max(z.peak,int(stack.size()));
            auto [w,k]=stack.back();stack.pop_back();
            if(w<0){
                auto&f=part[~w];
                if(k>=0){f={0,k,int(out.size())-k,0};z.used++;}
                else copy(f.start,f.width);
            }else{
                auto&f=part[w];
                if(!f.a&&!f.b){copy(f.start,f.width);z.reuse++;continue;}
                stack.push_back({~w,int(out.size())});
                if(f.b)stack.push_back({f.b,-1});
                stack.push_back({~w,-1});
                if(f.a)stack.push_back({f.a,-1});
            }
        }
    }
    void begin(int,int,int key){section.clear();focus=key<0?-2:-1;}
    void on(int i,int j,int x,int y,int l,int r,int w,bool p,bool q,bool demand){
        if(focus==-2)return;
        assert(bool(code[i])==bool(l)&&bool(code[j])==bool(r));
        if(demand){focus=section.size();z.source+=w;}
        section.push_back({i,j,x,y,code[i],code[j]});
        if(p&&x>=0)code[j]=code[i];
        if(q&&y>=0)code[i]=code[j];
    }
    void ends(int,int c,int at,int key){
        if(key<0)return;
        assert(focus>=0);
        auto h=section[focus];
        if(int(out.size())==at)give(h.r);
        int pos=out.size();
        out.push_back(c);z.direct++;
        give(h.l);
        int end=out.size();
        for(int k=0;k<int(section.size());k++){
            auto a=section[k];int idx;
            if(k==focus)idx=add(0,at,end-at,0);
            else{
                int start=pos,len=1,x=a.r,y=a.l;
                if(a.j==h.j){
                    assert(x==h.r);
                    start=at;len=pos-at+1;
                    z.left++;z.leftWords+=len-1;x=0;
                }else if(a.i==h.i){
                    assert(y==h.l);
                    len=end-pos;z.right++;z.rightWords+=len-1;y=0;
                }else z.disjoint++;
                if(x&&y)z.triple++;
                else if(x||y)z.pair++;
                else z.atomic++;
                idx=add(x,start,len,y);
            }
            if(a.x>=0){
                bool opened=a.y>=0&&(*incidence)[a.x].peer<0;
                code[a.x]=opened?0:idx;
            }
            if(a.y>=0)code[a.y]=idx;
            if(a.x<0&&a.y<0)book[~a.y]=idx;
        }
    }
    void used(int head,int at,int span){
        if(int(out.size())==at)give(book.at(head));
        assert(int(out.size())==at+span);
    }
};
} // exposed
