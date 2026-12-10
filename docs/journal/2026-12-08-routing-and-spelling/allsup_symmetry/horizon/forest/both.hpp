// Two-ended output on decoded delimiter returns. Only the decoded pool,
// the seam and terminal spans feed this reader. The forward table is an oracle.
#include <memory>
#include <tuple>
struct LRU {
    int sets,ways,store=0,edge=0,word=0,output=0;
    vector<int> line;
    LRU(int s,int w):sets(s),ways(w),line(s*w,-1){}
    int miss(int k) {
        auto p=&line[(k%sets)*ways];
        int v=k;
        for(int j=0;j<ways;j++) {
            bool hit=p[j]==k;swap(v,p[j]);
            if(hit)return 0;
        }
        return 1;
    }
    void span(int& ctr,int area,int off,int len) {
        if(len)for(int j=off/64;j<=(off+len-1)/64;j++)ctr+=miss(area*1048576+j);
    }
    void put(int i) {store+=miss(i/16);}
    void read(int i) {edge+=miss(i/16);}
    void emit(int id,Word w,int pos){
        if(id>=0)word+=miss(1048576+id/8);
        span(word,2,w.offset,w.length);
        span(output,3,pos,w.length);
    }
    void print()const{cerr<<','<<store<<','<<edge<<','<<word<<','<<output;}
};
struct Traffic {
    LRU l2{1024,4},share{2048,16};
    void put(int i) {l2.put(i);share.put(i);}
    void read(int i) {l2.read(i);share.read(i);}
    void emit(int id,Word w,int pos) {l2.emit(id,w,pos);share.emit(id,w,pos);}
    void print()const{l2.print();share.print();}
};
struct Ends {
    int m,bits,mask,id=-1,split=0,pairs=0;
    int64_t total=0;
    vector<uint32_t> slot;
    vector<pair<int,int>> one;
    unique_ptr<Traffic> single,both;
    Ends(int m,int bits,bool trace):m(m),bits(bits),mask((1<<bits)-1),slot(m) {
        if(trace) {
            single=make_unique<Traffic>();both=make_unique<Traffic>();
            for(int x=0;x<m;x+=16)both->put(x);
        }
    }
    uint32_t pack(int row,int code)const{return uint32_t(row)|(uint32_t(code)<<bits);}
    void send(int x,int y,int w,int h,const After& a) {
        auto d=a.table.at(h);
        total+=int64_t(w)*d.length;
        if(x<=a.closed && a.closed<x+w) {
            assert(id<0 && a.start==y+a.closed-x);
            id=h;
            total+=a.prefix.length+a.suffix.length-d.length;
        }
        for(int j=0;j<w;j++) {
            int i=x+j,k=y+j;
            if(d.length==1)one.emplace_back(i,k);
            slot[i]^=pack(k,h);slot[k]^=pack(i,h);
            if(both){single->put(i);both->put(i);both->put(k);}
        }
    }
    bool safe() {
        sort(one.begin(),one.end());
        auto next=[&](int x) {
            auto p=lower_bound(one.begin(),one.end(),make_pair(x,-1));
            return p==one.end()||p->first!=x?-1:p->second;
        };
        for(auto [x,y]:one) if(next(next(y))>=0)return false;
        return true;
    }
    string consume(const After& a,uint32_t expected) {
        assert(safe() && !a.unfinished && id>=0 && total>0 && total<=INT32_MAX);
        unique_ptr<char[]> out(new char[total]);
        int lo=0,hi=int(total),x=a.start,y=a.closed;
        uint32_t prev=pack(y,id),next=pack(x,id);
        static const auto tables=[]{
            array<array<uint32_t,256>,2> t{};array<bool,256> seen{};
            for(uint32_t i=0;i<256;i++){
                uint32_t v=i<<24;
                for(int j=0;j<8;j++)v=v>>31?(v<<1)^0x04c11db7U:v<<1;
                t[0][i]=v;assert(!seen[v&255]);seen[v&255]=true;
                t[1][v&255]=(v>>8)|(i<<24);
            }
            return t;
        }();
        uint32_t f=~0u,r=~expected;
        auto write=[&](Word w,bool rev,int label) {
            int n=w.length;
            assert(n<=hi-lo);
            if(rev)hi-=n;
            int pos=rev?hi:lo;
            if(both)both->emit(label,w,pos);
            auto p=a.pool.data()+w.offset;
            if(rev)for(int j=n-1;j>=0;j--) {
                out[pos+j]=p[j];
                r=(r>>8)^tables[1][r&255]^(uint32_t(Byte(p[j]))<<24);
            }else{
                for(int j=0;j<n;j++) {
                    out[pos+j]=p[j];
                    f=(f<<8)^tables[0][(f>>24)^Byte(p[j])];
                }
                lo+=n;
            }
        };
        write(a.prefix,false,-1);write(a.suffix,true,-1);
        for(int rem=m-1;rem>0;rem-=2) {
            if(both) {both->read(x);if(rem>1)both->read(y);}
            auto left=slot.at(x)^prev,right=rem>1?slot.at(y)^next:0;
            int h=left>>bits;
            prev=pack(x,h);x=left&mask;
            write(a.table.at(h),false,h);
            if(rem>1) {
                int z=right>>bits;
                next=pack(y,z);y=right&mask;
                write(a.table.at(z),true,z);
            }
            ++pairs;
        }
        assert(lo==hi && x==y && f==r && pairs==m/2);
        split=lo;
        return string(out.get(),total); // audit copy only
    }
    void control(const After& a,const vector<uint32_t>& ordinary) {
        if(!single)return;
        int x=a.start,pos=0;
        single->emit(-1,a.prefix,0);pos+=a.prefix.length;
        for(int j=1;j<m;j++){
            single->read(x);
            auto e=ordinary.at(x);int h=e>>bits;
            Word w=a.table.at(h);
            single->emit(h,w,pos);pos+=w.length;x=e&mask;
        }
        single->emit(-1,a.suffix,pos);
        assert(pos+a.suffix.length==total && x==a.closed);
    }
};
