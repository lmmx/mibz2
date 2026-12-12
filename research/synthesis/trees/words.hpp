#pragma once
#include "select.hpp"
namespace trees {
// A path is stored by endpoints and their meeting point.
// Absolute word length and number of old names are independent
// potentials, evaluated even when no spelling has been read.
struct Node {
    int up=-1,label=0,h=0,d=0;
};
struct Term {
    int first,last,at,len;
};
struct Grammar {
    vector<Node> nodes;
    vector<Term> terms;
    Grammar(){terms.resize(257,{-1,-1,-1,1});}
    int len(int w)const{return terms[w].len;}
    int record(int i,int j,int v,Bill& b){
        int h=nodes[j].h+len(nodes[j].label)-nodes[i].h;
        int d=nodes[j].d+1-nodes[i].d;
        assert(h>=d&&d>0);
        b.vol+=h;b.items+=d;b.maxlen=std::max(b.maxlen,h);
        if(i==j){assert(v==i&&d==1);++b.aliases;return nodes[i].label;}
        assert(d>=2);
        int id=terms.size();terms.push_back({i,j,v,h});return id;
    }
    template<class F> void list(int id,F send,vector<int>& tmp)const{
        auto x=terms[id];assert(id>256);
        int i=x.first;
        while(i!=x.at){send(nodes[i].label);i=nodes[i].up;}
        send(nodes[i].label);
        int j=x.last;
        while(j!=x.at){tmp.push_back(nodes[j].label);j=nodes[j].up;}
        while(!tmp.empty()){send(tmp.back());tmp.pop_back();}
    }
    void spell(int id,Bytes& v,vector<int>& stack)const{
        stack.push_back(id);
        while(!stack.empty()){
            int w=stack.back();stack.pop_back();
            if(w<=256){assert(w);v.push_back(Byte(w-1));continue;}
            auto x=terms[w];
            for(int j=x.last;j!=x.at;j=nodes[j].up)stack.push_back(nodes[j].label);
            stack.push_back(nodes[x.at].label);
            int first=stack.size();
            for(int i=x.first;i!=x.at;i=nodes[i].up)stack.push_back(nodes[i].label);
            std::reverse(stack.begin()+first,stack.end());
        }
    }
};
}
