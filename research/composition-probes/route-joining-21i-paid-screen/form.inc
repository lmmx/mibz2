#ifdef SPLIT_PHASES
#define PHASE __attribute__((noinline))
#else
#define PHASE inline __attribute__((always_inline))
#endif
// Supplied live band segmentation; all copying, coordinates and metadata paid.
extern "C" void labels_ir(BlockIR* b,Form* f) {
 for(U a=0;a<257;++a)f->next[a]=0;
 U x=0;for(U r=0;r<f->nr;++r){auto q=f->runs[r];f->next[q.ch+1]+=q.n;for(U j=0;j<q.n;++j)f->labels[x++]=q.ch;}
 for(U a=1;a<257;++a)f->next[a]+=f->next[a-1];
 (void)b;
}
extern "C" bool bands_ir(BlockIR* b,Form* f) {
 if(b->m>=262144 || f->codes>2048)return false;
 U p=0,i=0,terminal=0;
 for(U a=0;a<256;++a)f->incoming[a]=0;
 if(!f->route){U x=0;for(U j=0;j<f->nn;++j){U node=f->node_order[j];f->first[node]=x;x+=f->widths[node];}}
 for(U node=0;node<f->nn;++node){U w=f->widths[node],off=0;
  if(f->route){f->first[node]=i;f->many[node]=0;}
  while(off<w){while(p==f->next[terminal+1])++terminal;
   U n=f->next[terminal+1]-p;if(n>w-off)n=w-off;if(n>f->max_width)return false;
   U h=f->source[i];
   f->band[i]={f->route?0:f->first[node]+off,n,h};f->pos[i]=p;
   if(p==f->next[terminal])f->incoming[terminal]=i;
   if(f->route)++f->many[node];++i;p+=n;off+=n;
  }
 }
 return i==f->nb;
}
extern "C" void bottom_ir(BlockIR*,Form* f){
 U x=0,j=0;for(U k=0;k<f->nn;++k){U node=f->node_order[k],first=f->first[node],many=f->many[node];
  for(U a=0;a<many;++a){U i=first+a;f->bottom[j++]=i;f->band[i].z=x;x+=f->band[i].n;}
 }
}
extern "C" void ordinary_ir(BlockIR* b,Form* f){
 for(U a=0;a<1024;++a)f->ends[a]=0;
 for(U x=0;x<b->m;++x){U c=f->labels[x];f->queue[f->next[c]++]=std::uint16_t(x);++f->ends[c*4+(x>>16)];}
 U z=0;for(U a=0;a<1024;++a){z+=f->ends[a];f->ends[a]=z;}
 U k=0,epoch=0,last=256;
 for(U i=0;i<f->nb;++i){auto q=f->band[i];U t=b->terminal[q.h];
  if(t!=last){last=t;epoch=0;}
  for(U j=0;j<q.n;++j){while(k>=f->ends[t*4+epoch])++epoch;U x=U(f->queue[k++])+(epoch<<16);b->e[q.z+j]=(q.h<<b->bits)|x;}
 }
}
struct Frag {U id,n,h[4];};
inline Frag take21(U v){return {v&262143,(v>>18)&3,{v>>20,0,0,0}};}
inline U send21(Frag a){return a.id|(a.n<<18)|(a.h[0]<<20);}
PHASE void seal21(Form* f,Frag a,U end){std::uint64_t v=end|((a.n&3)<<18);for(U j=0;j<a.n;++j)v|=std::uint64_t(a.h[j])<<(20+11*j);f->records[a.id]=v;}
struct Coord21 {U d,k,last;bool up,down;};
PHASE Coord21 coords21(Form* f,BlockIR* b,Band q,U i,U x){
 U ch=f->labels[x],d=f->next[ch],k=f->pos[i]+x-q.z;
 U& incoming=f->incoming[ch];auto v=f->band[incoming];U rel=d-f->pos[incoming];
 bool up=v.z+rel<x,down=k<f->next[b->terminal[q.h]];
 if(rel+1==v.n)++incoming;++f->next[ch];
 return {d,k,v.h,up,down};
}
extern "C" void join_ir(BlockIR* b,Form* f){
 f->used=16;U ai=0;for(U a=1;a<16;++a)if(b->anchors[a]<b->anchors[ai])ai=a;
 // Anchors have their original rank order rotated at the primary; scan all 16.
 for(U j=0;j<f->nb;++j){U i=f->bottom[j];auto q=f->band[i];
  for(U x=q.z;x<q.z+q.n;++x){auto c=coords21(f,b,q,i,x);U d=c.d,k=c.k;bool up=c.up,down=c.down;
   Frag l{},r{};if(up){l=take21(f->pending[d]);l.h[l.n++]=c.last;}if(down)r=take21(f->pending[k]);
   U mark=~0u;if(b->anchors[ai]==x){mark=ai;ai=(ai+1)%16;}
   if(mark!=~0u || (!up&&!down)){
    if(mark==~0u)mark=f->used++;
    if(up)seal21(f,l,mark);else f->pending[d]=mark;
    l={mark,1,{q.h,0,0,0}};
    if(down){for(U z=0;z<r.n;++z)l.h[l.n++]=r.h[z];seal21(f,l,r.id);}
    else {--l.n;l.h[l.n]=0;f->pending[k]=send21(l);}
   }else if(up&&down){l.h[l.n++]=q.h;for(U z=0;z<r.n;++z)l.h[l.n++]=r.h[z];seal21(f,l,r.id);}
   else if(up){if(l.n==2){U cut=f->used++;seal21(f,l,cut);l={cut,0,{0,0,0,0}};}
    // The implicit final h is omitted on send.
    f->pending[k]=send21(l);
   }else{for(U z=r.n;z;--z)r.h[z]=r.h[z-1];r.h[0]=q.h;++r.n;
    if(r.n>1){U cut=f->used++,end=r.id;r.id=cut;seal21(f,r,end);r={cut,0,{0,0,0,0}};}
    f->pending[d]=send21(r);
   }
  }
 }
 for(U a=0;a<16;++a)b->anchors[a]=a;b->packets=f->records;(void)ai;
}
