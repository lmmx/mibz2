set pagination off
set breakpoint pending on
break __memset_avx512_unaligned_erms if $rdx > 65536
break __memset_evex_unaligned_erms if $rdx > 65536
break __memset_avx2_unaligned_erms if $rdx > 65536
commands 1-3
silent
printf "SIZE %lu\n", $rdx
bt 6
continue
end
run corpora/wikidata.bz2 1 > /dev/null
quit
