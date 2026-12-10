// Count only this translation unit. The mask, descending list of internal
// vertices, initialized ports and output space are all supplied for free.
#include "gap_contract.hpp"

int contract(const unsigned char* inside,const int* order,int count,
             Port* in,Port* out,Batch* sink) {
    int completed=0;
    for (int i=0; i<count; ) {
        int z=order[i];
        Port a=in[z], b=out[z];
        int w=a.width<b.width ? a.width:b.width;
        int x=a.far, y=b.far;
        bool left=inside[x], right=inside[y];
        // Shorten the unmatched prefix and refresh its far port, if any.
        if (a.width>w) {
            in[z-w]={x-w,a.width-w,a.steps,a.bytes};
            if (left) out[x-w]={z-w,a.width-w,a.steps,a.bytes};
        }
        if (b.width>w) {
            out[z-w]={y-w,b.width-w,b.steps,b.bytes};
            if (right) in[y-w]={z-w,b.width-w,b.steps,b.bytes};
        }
        int d=a.steps+b.steps, n=a.bytes+b.bytes;
        if (left) out[x]={y,w,d,n};
        if (right) in[y]={x,w,d,n};
        if (!left && !right) sink[completed++]={x,y,w,d,n};
        i+=w;
    }
    return completed;
}
