#pragma once
#include "geometry.hpp"
namespace adjacent {
// Each low name determines the phase of the following occurrence and a
// spelling. A column gets the same name range in every incoming phase.
struct Named{
    int r,g,width;
    vector<int> names; // low bits of first name at a part
    vector<int> label; // -1 holes
    vector<int> prefix;
    int used=0;
    static constexpr int U16=65536;
    int phase(int x)const{return x/width;}
    int next(int prior,int low)const{return phase(prior&65535)*U16+low;}
    int decode(int x)const{return label[(x&65535)/g];}
    bool assign(const AtlasPlan&a,int granule,bool sort){
        r=a.R;g=granule;width=U16/r;
        assert(width*r==U16);
        names.resize(a.u.size());
        label.assign(U16/g,-1);
        prefix.resize(a.R);
        vector<int> offset(a.hist.size(),0),d;
        vector<int> mode(a.D);
        for(int q=0;q<r;q++){
            d.clear();
            for(int w=0;w<a.D;w++)if(a.need[a.id(q,w)]){
                d.push_back(w);auto i=a.id(q,w)*r;
                mode[w]=std::max_element(a.hist.begin()+i,a.hist.begin()+i+r)-a.hist.begin()-i;
            }
            if(sort){
                std::sort(d.begin(),d.end(),[&](int x,int y){
                    if(mode[x]!=mode[y])return mode[x]<mode[y];
                    int i=a.need[a.id(q,x)],j=a.need[a.id(q,y)];
                    return i==j?x<y:i>j;
                });
            }
            int n=q*width;
            for(int w:d){
                int i=a.id(q,w),count=(a.need[i]+g-1)/g;
                if(n+count*g>(q+1)*width)return false;
                std::fill_n(label.begin()+n/g,count,w);
                std::fill_n(offset.begin()+i*r,r,n);
                n+=count*g;
            }
            prefix[q]=n-q*width;
        }
        used=std::accumulate(prefix.begin(),prefix.end(),0);
        int k=0;
        for(auto z:a.u){
            int &v=offset[a.key(z)];
            names[k++]=v;v+=z.n;
        }
        return true;
    }
};
struct Range {int low,limit;};
struct Reader {
    vector<H> links;
    int start=-1,area=0;
    vector<H> chron;
    int moves=0,lines=0,codeLines=0;
    template<class T>void assemble(const Data&d,const AtlasPlan&a,const T&b) {
        std::array<vector<Range>,256> q;
        int i=0;
        for(auto z:a.u){
            int l=b.names[i++];
            assert(l>=0&&l+z.n<=(z.q+1)*b.width&&b.phase(l)==z.q);
            assert(z.a==d.dict[z.w].back());
            q[z.a].push_back({l,z.n});
        }
        // Chronological per-letter demand. No point map has been supplied.
        chron.resize(d.m);
        std::array<int,256> head{};
        moves=0;
        for(int j=0;j<d.m;){
            int c=d.letters[j],k=j+1;
            while(k<d.m&&d.letters[k]==c)k++;
            while(j<k){
                ++moves;
                auto &x=q[c].at(head[c]);
                int h=std::min(x.limit,k-j);
                std::iota(chron.begin()+j,chron.begin()+j+h,x.low);
                j+=h;x.low+=h;x.limit-=h;
                if(!x.limit)head[c]++;
            }
        }
        links.resize(a.R*65536);
        area=0;
        i=0;
        for(auto z:a.u){
            int x=z.p*65536+b.names[i++];
            std::copy_n(chron.begin()+z.s,z.n,links.begin()+x);
            if(z.s<=d.mark&&d.mark<z.s+z.n){
                // Here q(z) supplies the high bits, and the original
                // marked chronological address supplies the low ones.
                start=z.q*65536+chron[d.mark];
            }
            area+=z.n;
        }
        assert(area==d.m&&start>=0);
    }
    template<class T>void verify(const Data&d,Colour f,const AtlasPlan&a,const T&b){
        // Independent dense stable selection and transition at every state.
        std::array<int,256> freq{};
        for(int c:d.letters)freq[c]++;
        int total=0;
        for(int&h:freq){int i=h;h=total;total+=i;}
        vector<int> inv(d.m),row(d.m);
        vector<Byte> used(links.size(),0);
        for(int i=0;i<d.m;i++){
            int t=freq[d.letters[i]]++;
            int u=f(i)*65536+chron[i];
            assert(!used[u]);used[u]=1;
            row[t]=u;inv[i]=t;
        }
        lines=0;
        for(size_t j=0;j<used.size();j+=32)lines+=std::count(used.begin()+j,used.begin()+j+32,1)>0;
        codeLines=0;
        for(size_t j=0;j<b.label.size();j+=32)codeLines+=std::count(b.label.begin()+j,b.label.begin()+j+32,-1)<32;
        int k=0;
        for(auto z:d.bands){
            int s=z.source;
            for(;k<z.end;k++,s++){
                int x=row[k];
                assert(b.decode(x)==z.code);
                assert(b.next(x,links.at(x))==row[inv.at(s)]);
            }
        }
        assert(k==a.n&&row[inv[d.mark]]==start);
    }
    template<class T>Bytes decode(const Data&d,const T&b){
        // A minimal semantic interpreter. Each transition returns a u16.
        vector<H> tape;int x=start;
        do{
            tape.push_back(x&65535);
            x=b.next(x,links[x]);
        }while(x!=start&&tape.size()<=size_t(d.m));
        assert(int(tape.size())==d.m);
        Bytes raw;
        for(auto it=tape.rbegin();it!=tape.rend();++it){
            int i=tape.rend()-it-1;
            int previous=tape[i?i-1:d.m-1];
            auto &v=d.dict[b.decode(b.next(previous,*it))];
            raw.insert(raw.end(),v.begin(),v.end());
        }
        assert(int(raw.size())==d.n);
        Bytes out;
        int prev=-1,reps=0;
        for(int c:raw){
            if(reps==4){out.insert(out.end(),c,Byte(prev));prev=-1;reps=0;continue;}
            reps=c==prev?reps+1:1;prev=c;out.push_back(c);
        }
        assert(reps!=4);
        return out;
    }
};
}
