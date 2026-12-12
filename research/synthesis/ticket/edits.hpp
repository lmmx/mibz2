#pragma once
// Included from ticket.hpp, inside namespace ticket.
struct Revision{
    U slot=none,pos=0,index=0,rank=0;
};
struct Annotation{
    U first=0,past=0,rank=0;
};
struct Edits{
    diag::Plan plan;
    V<Annotation> blocks;
    V<Revision> where;
    U ix=0,literals=0,packed=0,altered=0;
    void prepare(const Column&c){
        auto counts=diag::counts(c);
        plan=diag::project(c,counts);
        if(plan.unfinished)throw Result::broken;
        blocks.clear();blocks.push_back({});
        where.clear();where.resize(plan.edits.size());
        ix=0;literals=packed=altered=0;
    }
    U stamp(U rank,U width){
        U first=ix;
        while(ix<plan.edits.size()&&U(plan.edits[ix].row)<rank+width){
            inspect(U(plan.edits[ix].row)>=rank);
            ix++;
        }
        if(first==ix)return 0;
        U id=blocks.size();insist(id<=255);
        blocks.push_back({first,ix,rank});
        return id<<20;
    }
    template<class Widths>void project(const Program&p,const Widths&width,U first,U ref){
        auto z=blocks[ref];
        U slot=first,rank=z.rank;
        for(U i=z.first;i<z.past;i++){
            U x=plan.edits[i].row;
            for(;;){
                inspect(slot!=none);
                U w=p.route[slot],id=w>>word,n=width[id].w;
                if(x<rank+n){
                    U len=p.span[id]>>21;
                    inspect(len&&x>=rank&&p.raw[(p.span[id]&0x1fffff)+len-1]==plan.edits[i].copies);
                    where[i]={slot+x-rank,len-1,i,slot};
                    break;
                }
                rank+=n;slot=w&none;
            }
        }
    }
    void apply(Program&p){
        assert(ix==where.size());
        std::sort(where.begin(),where.end(),[](Revision a,Revision b){
            return std::tie(a.slot,a.pos)<std::tie(b.slot,b.pos);
        });
        for(U i=0;i<where.size();){
            U j=i,slot=where[i].slot;
            auto &e=p.route[slot];U s=p.span[e>>word],at=s&0x1fffff,old=s>>21;
            U len=old;
            while(j<where.size()&&where[j].slot==slot){
                auto u=where[j];auto z=plan.edits[u.index];
                inspect(u.pos<old&&p.raw[at+u.pos]==z.copies);
                len+=z.copies-1;
                j++;
            }
            insist(len<2048);
            auto id=p.new_id(),base=p.space(len);
            U t=0,w=base;
            for(U k=i;k<j;k++){
                auto u=where[k];auto z=plan.edits[u.index];inspect(t<=u.pos);
                auto d=u.pos-t;
                std::memcpy(p.raw.data()+w,p.raw.data()+at+t,d);
                w+=d;t=u.pos+1;
                std::memset(p.raw.data()+w,z.value,z.copies);
                w+=z.copies;
            }
            std::memcpy(p.raw.data()+w,p.raw.data()+at+t,old-t);
            inspect(w+old-t==base+len);
            p.span[id]=(len<<21)|base;
            e=(e&none)|(id<<word);
            packed+=len;literals+=old;altered++;
            i=j;
        }
        p.chars=U(plan.output);
    }
};
