# where things are; set WORK to build elsewhere
top=$(cd "$here/../../../../.." && pwd)
work=${WORK:-$top/target/cfe-join-meter}
results=${RESULTS:-$here/../results}
mkdir -p "$work" "$results"
results=$(cd "$results" && pwd)
file() { # the compressed file of a set
    case $1 in
        wikidata) echo "$top/corpora/wikidata.bz2" ;;
        x4) echo "$work/in/x4.bz2" ;;
        h06) echo "$top/target/cfe-join/in/h06.bz2" ;;
        *) echo "$top/corpora/other/$1.bz2" ;;
    esac
}
