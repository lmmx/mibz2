#!/usr/bin/env bash
# Memory only. This launcher never reads a corpus into its address space.
# Keep the order of screen.py. No new wall or CPU observations for scoring.
set -euo pipefail
[[ $# == 4 ]]
bins=("$@")
names=(wikidata wikidata-x4 wikidata-h06 text records random runs pattern onebyte wikidata-distinct)
echo 'pair name t layout arm rss_kb hash out'
for pair in {0..7}; do
    for i in "${!names[@]}"; do
        name=${names[i]}
        threads=(10 2)
        if [[ $name == wikidata-distinct ]]; then
            if (( pair >= 4 )); then continue; fi
            threads=(10)
        fi
        for t in "${threads[@]}"; do
            for offset in 0 1; do
                which=$(( (pair+i+offset)%2 ))
                layout=D
                if (( which )); then layout=J; fi
                for side in 0 1; do
                    arm=$(( (pair+i+which+side)%2 ))
                    exe=${bins[2*which+arm]}
                    line=$(timeout 180 "$exe" child mibz2 "$t" "corpora/$name.bz2")
                    [[ $line == *'"err":""'* ]]
                    [[ $line =~ \"rss_kb\":([0-9]+) ]]
                    rss=${BASH_REMATCH[1]}
                    [[ $line =~ \"hash\":\"([0-9a-f]+)\" ]]
                    hash=${BASH_REMATCH[1]}
                    [[ $line =~ \"out\":([0-9]+) ]]
                    echo "$pair" "$name" "$t" "$layout" "$arm" "$rss" "$hash" "${BASH_REMATCH[1]}"
                done
            done
        done
        if (( pair == 0 )); then grep -E '^(VmHWM|VmRSS):' /proc/$$/status >&2; fi
    done
    echo "finished $pair" >&2
done
