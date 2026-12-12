#include "weighted.hpp"
#include "ingress.hpp"
#include "toll.hpp"
using namespace weighted;
struct Audit{
    struct Part{u start,stop,last;Summary s;};
    Input in;
    V<u> next,offset;
    Bytes pred,assembled,actual;
    Segments g;Weigh w;
    V<Part> order;
    ingress::Partition plan;
    std::array<wide,256> freq{},kept{},changed{},symbols{},histo{},alarms{};
    wide accepted=0,edits=0;
    void run(u id,const Block&z,const Lap&l){
        in.p=z.p;in.n=z.n;in.r.clear();
        for(const auto&r:z.runs)in.r.push_back((r.w<<8)+z.l[r.x]);
        g.build(in);w.build(in,g);
        assert(w.valid&&w.exact==l.decoded.size());
        for(u j=0;j<256;j++)histo[j]+=g.h[j];
        for(auto&v:w.nodes){
            alarms[v.count]++;
            if(v.accept){kept[v.count]++;symbols[v.label]++;accepted++;}
        }
        // The unplaced pieces are formed from exactly the selected
        // non-primary incidence set. The count certificate is separate
        // and uses all L runs. Show that granting this sparse certificate
        // and F suffices to complete every piece's bytes and CRC.
        plan.make(z,ingress::Partition::N);
        next.assign(z.n,inf);pred.assign(z.n,0);
        auto c=g.c;
        u chosen=0;
        toll::Layout::codes(z,[&](u x,u width,u j){
            auto a=z.l[x];u y=c[a];c[a]+=width;
            if(plan.early[j/50])for(u k=0;k<width;k++)if(x+k!=z.p){
                assert(next[y+k]==inf);next[y+k]=x+k;pred[x+k]=1;chosen++;
            }
        });
        // Local lookup from sparse accepted row, stored in a dense
        // directory for this deliberately separated diagnostic only.
        offset.assign(z.n,inf);
        for(u i=0;i<w.nodes.size();i++)if(w.nodes[i].accept)offset[w.nodes[i].y]=i;
        order.clear();assembled.clear();u roots=0,maxlen=0,longs=0,bulkmass=0,
          corrected=0,changedsize=0,editlong=0,count0=0,count1=0,allpositive=0,actualbulk=0,
          editedmass=0,site0=0,frompaid=0,endpaid=0,needs=0,touched=0,sumpeak=0;
        for(u i=z.n;i>0;i--)if(!pred[i-1]){
            u x=i-1,base=assembled.size();
            Summary h;
            u events=0,positive=0;
            while(true){
                auto k=offset[x];
                if(k!=inf){
                    auto&v=w.nodes[k];assert(v.count==g.f(x)&&v.accept);
                    site0+=!events&&!h.raw;count0+=v.count==0;count1+=v.count==1;
                    freq[v.count]++;edits++;events++;
                    frompaid+=pred[x];endpaid+=next[x]!=inf;
                    positive+=v.count?u(v.count-1):0;
                    h.emit(assembled,v.label,v.count);
                }else h.emit(assembled,g.f(x),1);
                if(next[x]==inf)break;
                x=next[x];
            }
            assert(h.peak<=int(positive));
            u span=h.raw;bool bulk=span>=32;
            maxlen=std::max(maxlen,span);longs+=bulk;
            if(bulk){bulkmass+=span;editlong+=events;actualbulk+=h.count;}
            corrected+=events!=0;changedsize+=h.delta()!=0;
            editedmass+=events?span:0;
            allpositive+=positive;sumpeak+=h.peak;
            if(h.peak){needs++;touched+=span;}
            order.push_back({base,u(assembled.size()),x,h});roots++;
        }
        assert(roots==z.n-chosen&&assembled.size()==w.exact);
        // Relocate the completed pieces. Each new origin is found by a
        // fresh select on the undisclosed break only. No global order or
        // count positions from the checker supplied to either stage.
        u k=0;
        for(u i=z.n;i>0;i--)if(!pred[i-1])offset[i-1]=k++;
        u x=z.p;actual.clear();Summary total;
        for(u j=0;j<roots;j++){
            assert(!pred[x]&&offset[x]<roots);
            auto&r=order[offset[x]];offset[x]=inf;
            actual.insert(actual.end(),assembled.begin()+r.start,assembled.begin()+r.stop);
            total.append(r.s);
            x=g.psi(r.last);
        }
        assert(x==z.p&&total.count==w.exact&&total.raw==z.n&&actual==l.decoded&&
                total.final_crc()==z.crc&&allpositive+z.n==w.allow);
        int peak=0;
        for(u y=0;y<z.n;y++)peak=std::max(peak,int(l.before[y])-int(l.when[y]));
        assert(std::max(peak,total.delta())==total.peak);
        std::cout<<id;
        for(auto v:{z.n,w.exact,w.allow,w.consult,w.starts,w.arcs,w.ignored,w.maxchain,
            w.active,chosen,roots,maxlen,longs,bulkmass,actualbulk,corrected,changedsize,
            editedmass,editlong,count0,count1,site0,frompaid,endpaid,sumpeak,needs,touched,u(total.peak)})
              std::cout<<'\t'<<v;
        std::cout<<'\n';
    }
    void emit(){
        assert(freq==kept&&edits==accepted);
        std::cerr<<"candidate as count: accepted, all occurrences, repeated letter\n";
        for(u a=0;a<256;a++)if(alarms[a]||symbols[a])
            std::cerr<<a<<" "<<alarms[a]<<" "<<kept[a]<<" "<<histo[a]<<" "<<symbols[a]<<'\n';
    }
};
int main(int argc,char**argv){
    assert(argc==2);
    std::cout<<"block\tn\tdecoded\tallow\tlf\tevents\tarcs\tignored\tmaxchain\taccept\tknown\tpieces\tmaxspan\tlong\trawlong\tdonelong\tedited\tresize\teditraw\tcountlong\tzero\tone\tatfront\tincoming\toutgoing\tlocalslack\tneeds\tneedsraw\torderedslack\n";
    Audit a;
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){a.run(i,z,l);});
    a.emit();
}
