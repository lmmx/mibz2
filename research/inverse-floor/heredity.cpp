#define TRACE_MASS
#define RECORD_AR
#define INCLUDE_TINY_COPIES
#include "firstwrite.hpp"
using namespace burst;using namespace std;
// Possible five-byte windows. Restrict to starts inside for the actual
// tape, and include every intersecting start for arbitrary exteriors.
Bytes mask(const b*x,u n,bool exterior){
    Bytes out(n);
    int len=int(n);
    for(int i=exterior?-4:0;i<=(exterior?len-1:len-4);i++){
        int lo=max(i,0),hi=min(i+4,len);bool equal=true;
        for(int k=lo+1;k<hi;k++)if(x[k]!=x[lo]){equal=false;break;}
        if(equal)fill(out.begin()+lo,out.begin()+min(i+5,len),1);
    }
    return out;
}
bool parses(const Bytes&x,u n){
    for(u i=0;i+3<n;i++)if(x[i]==x[i+1]&&x[i]==x[i+2]&&x[i]==x[i+3]){
        i+=4;if(i==n)return false;
    }
    return true;
}
struct Inspector{
    Ink a;
    wide total=0,exceptions=0,wrong=0,first=0;
    u first_min=0;
    bool prepare(const Input&s){
        a.diary.clear();a.setup<false>(s,0);
        a.producer.assign(s.n,inf);a.donor.assign(s.n,inf);a.write<true>();
        assert(!a.end);
        if(!parses(a.output,a.n))return false;
        ++total;return true;
    }
    void inspect(const Input&s,u m,bool ext,bool pin,u block){
        auto bad=mask(a.output.data(),a.n,false);
        V<u> parent(a.n,inf),mass(a.n,1);
        u emitted=0,units=0;
        for(auto z:a.diary){
            if(z.len<m)continue;
            Bytes local;
            if(ext)local=mask(a.output.data()+z.dst,z.len,true);
            auto allow=[&](u j){return ext?!local[j]:(!bad[z.dst+j]&&!bad[z.src+j]);};
            for(u j=0;j<z.len;){
                if(!allow(j)){++j;continue;}
                u b=j++;
                while(j<z.len&&allow(j))j++;
                if(j-b<m)continue;
                units++;emitted+=j-b;
                for(u i=b;i<j;i++){
                    assert(!bad[z.src+i]&&!bad[z.dst+i]);
                    parent[z.dst+i]=z.src+i;
                }
            }
        }
        for(u i=0;i<a.n;i++)if(parent[i]!=inf)mass[parent[i]]+=mass[i];
        u lost=0,conflict=0,at=inf;
        for(u i=0;i<a.n;i++){
            u k=a.producer[i],expected=k==inf?1:a.p[k].w;
            assert(expected>=mass[i]);
            if(expected>mass[i]){
                lost++;
                if(parent[i]!=inf){at=i;conflict++;}
            }
        }
        if(ext)assert(!conflict);
        if(conflict){
            exceptions++;wrong+=conflict;
            if(!pin&&(!first||m>first_min)){
                first=total;first_min=m;
                cerr<<"witness n "<<s.n<<" mark "<<s.p<<" min "<<m<<" L ";
                for(auto v:s.r)for(u j=0;j<v>>8;j++)cerr<<int(b(v));
                cerr<<" raw ";for(u j=0;j<s.n;j++)cerr<<int(a.output[j]);
                cerr<<" x "<<at<<" m "<<mass[at]<<" W "<<a.p[a.producer[at]].w<<" copies";
                for(auto z:a.diary)cerr<<" ("<<z.dst<<","<<z.src<<","<<z.len<<")";
                cerr<<"\n";
            }
        }
        if(pin)cout<<block<<'\t'<<s.n<<'\t'<<m<<'\t'<<ext<<'\t'<<emitted<<'\t'<<units<<'\t'<<lost<<'\t'<<conflict<<'\n';
    }
};
void tiny(u z,u end){
    Inspector check;
    for(u n=1,top=z;n<=end;n++,top*=z)for(u k=0;k<top;k++){
        array<u,3> count{},next{};
        Input s;s.n=n;
        for(u i=0,y=k;i<n;i++,y/=z){
            u a=y%z;count[a]++;
            if(i&&b(s.r.back())==a)s.r.back()+=256;
            else s.r.push_back(256+a);
        }
        exclusive_scan(count.begin(),count.end(),next.begin(),0u);
        V<u>lf;
        for(u v:s.r)for(u j=0;j<v>>8;j++)lf.push_back(next[b(v)]++);
        u l=0,x=0;do{x=lf[x];l++;}while(x);
        if(l<n)continue;
        for(u p=0;p<n;p++){
            s.p=p;
            if(!check.prepare(s))continue;
            for(u m:{1,2,3,4,5,6,7,8})for(bool ext:{false,true})
                check.inspect(s,m,ext,false,0);
        }
    }
    cerr<<z<<" alphabet through "<<end<<" valid primitive marks "<<check.total<<" actual conflicting layouts "<<check.exceptions<<" points "<<check.wrong<<'\n';
}
int main(int argc,char**argv){
    assert(argc==3);
    tiny(2,18);tiny(3,10);
    ifstream in(argv[1],ios::binary),ref(argv[2],ios::binary);
    assert(in&&ref);
    Input s;Inspector check;u id=0;
    cout<<"block\tn\tmin\text\temitted\tunits\tlost\tconflict\n";
    while(s.read(in,ref)){
        assert(check.prepare(s));
        assert(!memcmp(s.truth.data(),check.a.output.data(),s.n));
        for(u m:{4,8,16})for(bool ext:{false,true})check.inspect(s,m,ext,true,id);
        ++id;
    }
    cerr<<id<<" pin actual-mask conflicting layouts "<<check.exceptions<<" points "<<check.wrong<<'\n';
}
