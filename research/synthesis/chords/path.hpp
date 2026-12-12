#pragma once
#include "choose.hpp"
namespace chords {
struct Level {
    int up=-1,label=0,h=0;
};
// Nonnegative first coordinate for tree path, negative -1-q
// for A B^q C. The first 256 positive names are single bytes.
struct Label {int a,b,c,d,len;};
struct Words {
    vector<Level> levels;
    vector<Label> names;
    Words(){names.resize(257,{-1,0,0,0,1});names[0].len=0;}
    int len(int a)const{return names[a].len;}
    int word(Label x){
        assert(x.len>0);int i=names.size();names.push_back(x);return i;
    }
    int path(int i,int j,int meet,int last,int& made){
        if(i==j){assert(meet==i);return last;}
        ++made;
        return word({i,j,meet,last,levels[j].h-levels[i].h+len(last)});
    }
    int join(int i,int loop,int q,int j){
        return word({-1-q,i,loop,j,len(i)+q*len(loop)+len(j)});
    }
    void spell(int w,Bytes& output,vector<int>& stack)const{
        stack.push_back(w);
        while(!stack.empty()){
            int j=stack.back();stack.pop_back();
            if(j==0)continue;
            if(j<=256){assert(j>0);output.push_back(Byte(j-1));continue;}
            auto x=names[j];stack.push_back(x.d);
            if(x.a<0){
                stack.insert(stack.end(),-1-x.a,x.c);
                stack.push_back(x.b);
            }else{
                for(int v=x.b;v!=x.c;v=levels[v].up)stack.push_back(levels[v].label);
                int z=stack.size();
                for(int v=x.a;v!=x.c;v=levels[v].up)stack.push_back(levels[v].label);
                std::reverse(stack.begin()+z,stack.end());
            }
        }
    }
};
struct Token {
    int pos,rem; // vertex exported from, remaining width
    int prev=-1,next=-1;
};
struct Boundary {
    List done[2];
    int name,letter;
};
struct Tree {
    const Net& g;
    Choice& p;
    Bill& b;
    Words& w;
    Net h;
    int base,marked=-1;
    vector<int> parent,queue,depth,index;
    vector<List> pass;
    vector<Token> token;
    vector<Boundary> extra;
    explicit Tree(Choice& choice,Words& words):g(choice.g),p(choice),b(p.b),w(words),base(w.levels.size()){}
    void prepare(){
        int n=g.order();
        struct Degree {int count=0,mask=0;};
        vector<Degree> d(n);
        parent.assign(n,-1);depth.resize(n);pass.resize(n);
        index.assign(g.size(),-1);
        for(int i=0;i<g.size();i++)if(p.state[i]==TREE)for(int j:g.e[i].at){
            ++d[j].count;d[j].mask^=i;
        }
        for(int i=0;i<n;i++)if(d[i].count<=1)queue.push_back(i);
        for(int k=0;k<n;k++){
            int i=queue[k];
            if(!d[i].count)continue;
            int a=parent[i]=d[i].mask;
            int v=g.e[a].peer(i);
            d[v].mask^=a;if(--d[v].count==1)queue.push_back(v);
        }
        assert(int(queue.size())==n);
        w.levels.resize(base+n);
        for(int k=n-1;k>=0;k--){
            int i=queue[k],a=parent[i];
            if(a<0)continue;
            int v=g.e[a].peer(i);auto& y=w.levels[base+i];
            y.up=base+v;y.label=g.e[a].label;depth[i]=depth[v]+1;
            y.h=w.levels[y.up].h+(g.e[a].at[IN]==i?1:-1)*w.len(y.label);
            b.height=std::max(b.height,depth[i]);
        }
        b.nodes=n;
        for(auto type:{EXTERIOR,OPEN})
            for(int i=0;i<g.size();i++)if(p.state[i]==type){
                int v=index[i]=h.vertex();if(i==g.mark)marked=v;
                auto e=g.e[i];
                for(int s:{OUT,IN})token.push_back({e.at[s],e.w});
                extra.push_back({{},i,e.label});
            }
        assert(marked>=0&&marked<b.keep);
    }
    void concat(List& a,List b){
        if(a.empty())a=b;
        else if(!b.empty()){
            token[a.b].next=b.a;token[b.a].prev=a.b;a.b=b.b;
        }
    }
    int end(List a,bool tail)const{return tail?a.b:a.a;}
    void close(List& x,int i,int k,bool tail,int s){
        int j=end(x,tail);
        if(tail){
            auto& suffix=extra[j/2].done[s];
            List r{i,i};h.append(r,suffix,s);suffix=r;
        }else h.join(i,s);
        auto& t=token[j];t.rem-=k;
        if(t.rem)return;
        if(x.a==x.b)x={};
        else if(tail){x.b=t.prev;token[x.b].next=-1;}
        else{x.a=t.next;token[x.a].prev=-1;}
    }
    void pair(int u,List& input,List& output,bool tail){
        while(!input.empty()&&!output.empty()){
            int i=end(input,tail),j=end(output,tail);
            assert(i%2==IN&&j%2==OUT);
            auto a=token[i],z=token[j];int k=std::min(a.rem,z.rem);
            int code=w.path(base+a.pos,base+z.pos,base+u,extra[j/2].letter,b.labels);
            int e=h.add(i/2,j/2,k,code);
            ++b.arcs;b.closed+=a.rem==z.rem;
            close(input,e,k,tail,OUT);close(output,e,k,tail,IN);
        }
    }
    void pass_lists(){
        for(int i:queue){
            List x[2][2];
            int missing=-1;
            for(int s:{OUT,IN}){
                int k=0;
                g.each(i,s,[&](int e){
                    if(e==parent[i]){missing=s;k=1;return;}
                    if(index[e]<0)concat(x[s][k],pass[g.e[e].peer(i)]);
                    else{
                        int t=index[e]*2+s;
                        concat(x[s][k],{t,t});
                    }
                });
            }
            pair(i,x[IN][0],x[OUT][0],false);
            if(missing<0){
                assert(x[IN][0].empty()&&x[OUT][0].empty());continue;
            }
            if(missing==OUT)pair(i,x[IN][0],x[OUT][1],true);
            else pair(i,x[IN][1],x[OUT][0],true);
            assert(x[missing][0].empty()&&x[missing][1].empty());
            pass[i]=x[1-missing][0];
            assert(!pass[i].empty());
        }
        for(int i=0;i<h.order();i++){
            for(int s:{OUT,IN})h.append(h.v[i].l[s],extra[i].done[s],s);
            assert(h.v[i].w==g.e[extra[i].name].w);
        }
        h.mark=h.v[marked].l[IN].a;
        assert(h.mark>=0&&h.e[h.mark].w==1);
        assert(h.size()+b.closed==2*h.order()&&b.closed>=g.order()-b.tree);
    }
    void run(){prepare();pass_lists();}
};
}
