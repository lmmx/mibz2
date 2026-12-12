#include "weighted.hpp"
#include <set>
using namespace weighted;
struct Probe{
    Segments g;Weigh w;
    V<u> order,rows;Bytes raw,want,actual;
    wide tested=0,full=0,bad=0,seams=0,nontrivial=0,ties=0;
    std::set<u> values;
    u mx=0,small=inf;wide broken=0,broken_ok=0,accepted=0;
    void run(const Bytes&column,u marked=inf){
        Input s;s.n=column.size();++tested;
        for(b a:column){
            if(s.r.empty()||b(s.r.back())!=a)s.r.push_back(a);
            s.r.back()+=256;
        }
        g.build(s);u y=0;order.clear();
        do{order.push_back(y);u z=g.psi(y);assert(g.lf(z)==y);y=z;}while(y);
        if(order.size()!=s.n)return;
        full++;
        burst::EndTags t;t.derive(s);u pieces=0;
        t.parts(s,true,[&](u,u,b,bool){pieces++;});
        bool split=pieces>s.r.size();broken+=split;
        for(s.p=0;s.p<s.n;s.p++){
            if(marked!=inf&&marked!=s.p)continue;
            w.build(s,g);
            mx=std::max(mx,w.maxchain);++seams;
            u x=s.p;raw.clear();rows.clear();want.clear();actual.clear();
            for(u i=0;i<s.n;i++){
                rows.push_back(x);raw.push_back(g.f(x));
                x=g.psi(x);assert(column[x]==raw.back());
            }
            u i=0,n=0;int peak=0;bool valid=true;
            while(i<s.n){
                b a=raw[i];u j=i;
                while(i<s.n&&raw[i]==a&&i<j+4){want.push_back(a);i++;}
                if(i-j==4){
                    if(i==s.n){valid=false;break;}
                    u id=w.locate(rows[i]);assert(id!=inf&&w.nodes[id].accept);
                    values.insert(raw[i]);want.insert(want.end(),raw[i++],a);n++;
                    peak=std::max(peak,int(want.size())-int(i));
                }
            }
            assert(w.valid==valid&&w.active==n);accepted+=n;
            Summary h;h.raw=0;
            for(u i=0;i<s.n;i++){
                u id=w.locate(rows[i]);Summary v;
                if(id!=inf&&w.nodes[id].accept)v.emit(actual,w.nodes[id].label,w.nodes[id].count);
                else v.emit(actual,raw[i],1);
                h.append(v);
            }
            u crc=~0u;for(b a:want)crc=feed(crc,a);
            assert(h.peak==peak&&actual==want&&h.count==w.exact&&h.count==want.size()&&
                   h.final_crc()==~crc&&s.n+peak<=w.allow);
            bad+=!valid;nontrivial+=w.arcs!=0;ties+=w.alarm!=inf;
            if(valid&&split){
                broken_ok++;
                if(s.n<small){
                    small=s.n;
                    std::cout<<"partial run at n="<<s.n<<" p="<<s.p<<" L";
                    for(u a:column)std::cout<<" "<<a;
                    std::cout<<" E";for(u j:t.after)std::cout<<" "<<j;
                    std::cout<<" raw";for(u a:raw)std::cout<<" "<<a;
                    std::cout<<" accepted "<<n<<'\n';
                }
            }
        }
    }
    void sample(const Bytes&v){
        V<u> idx(v.size());std::iota(idx.begin(),idx.end(),0u);
        std::stable_sort(idx.begin(),idx.end(),[&](u i,u j){
            for(u k=0;k<v.size();k++){
                auto a=v[(i+k)%v.size()],b=v[(j+k)%v.size()];
                if(a!=b)return a<b;
            }
            return false;
        });
        u p=inf;Bytes l;
        for(u i:idx){if(!i)p=l.size();l.push_back(v[(i+v.size()-1)%v.size()]);}
        run(l,p);
    }
    void show(){
        std::cout<<"tested "<<tested<<" full "<<full<<" starts "<<seams<<" errors "<<bad
             <<" viable conflicts "<<nontrivial<<" alarm "<<ties<<" longest "<<mx
             <<" columns with E split "<<broken<<" valid starts with E split "<<broken_ok
             <<" accepted "<<accepted<<" count values "<<values.size()<<'\n';
    }
};
int main(){
    Probe a;
    for(u m:{2,3})for(u n=1,l=m;n<=(m==2?16:9);n++,l*=m)
        for(u z=0;z<l;z++){
            Bytes t;for(u i=0,v=z;i<n;i++,v/=m)t.push_back(b(v%m));
            a.run(t);
        }
    a.show();
    for(u v=0;v<256;v++)for(u k=0;k<=19;k++){
        Bytes t{5,5,5,5,b(v),0,0,0,0,b(v),1,1,1,1,b(v)};
        t.insert(t.end(),k,b(v));t.push_back(193);a.sample(t);
        std::reverse(t.begin(),t.end());a.sample(t);
    }
    a.show();assert(a.broken_ok&&a.values.size()==256&&a.mx>=10&&a.bad);
}
