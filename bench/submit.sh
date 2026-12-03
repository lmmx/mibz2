#!/usr/bin/env bash
# Submit one workstation bundle as evidence: archive it on the orphan `evidence` branch and,
# where the repository opts in, publish its evidence receipt there too. Run by the maintainer,
# through `just submit <recipe>` (which runs the recipe and then this) or `just submit-bundle
# <tarball>` (a retry).
#   bash bench/submit.sh target/three-team-policy/20261106T100854Z.tar.gz
#
# Idempotent by run and digest: a bundle already on the branch isn't committed again, a receipt
# already published isn't published again, and a different bundle under the same run is
# refused. A failure keeps the bundle and changes nothing published; run it again to retry.
#
# The run's identity is read from the bundle (its directory, outcome.txt, commits.txt,
# inputs.txt), never typed in. Where it goes is what bench/workstation-queue.txt declares
# (origin's default branch's copy first, else the checkout's): the repository on its
# "# repo: owner/name" line, which origin must be. With "# receipts: evidence", and when the
# run belongs to an attempt (WORKSTATION_ATTEMPT, set by `just submit` and the waiter), the
# bundle's identity and digest are published as receipts/<attempt>/evidence.json beside it
# (bench/receipt.sh). A "# channel: N" line, kept only by repositories that still use an issue
# for notices, also posts the identity on that issue; mibz2 declares none (its #145 is retired).
# Nothing here names a repository: the file is the same in every repository that uses it.
set -euo pipefail
die() { echo "submit: $*" >&2; exit 1; }
remote=${EVIDENCE_REMOTE:-origin}      # (overridable only so the tests can use a scratch
gh=${GH:-gh}                           #  repository; a real run overrides nothing)
branch=evidence
queue_meta() {  # a "# <key>: <value>" line of the queue file
  local top def
  top=$(git rev-parse --show-toplevel) || return 0
  def=$(git symbolic-ref --quiet --short "refs/remotes/$remote/HEAD" 2>/dev/null || echo "$remote/master")
  # origin's default branch's copy when it has one, else the checkout's: never a mix, so a
  # checkout left at an old pin can't revive a setting the repository has retired
  { git show "$def:bench/workstation-queue.txt" 2>/dev/null \
      || cat "$top/bench/workstation-queue.txt" 2>/dev/null || true; } \
    | sed -n "s/^#[[:space:]]*$1:[[:space:]]*\([^[:space:]]*\)[[:space:]]*\$/\1/p" | head -1
}
tarball=$(realpath "${1:?usage: bench/submit.sh BUNDLE.tar.gz}")
[ -f "$tarball" ] || die "no bundle at $tarball"
case "$tarball" in *.tar.gz) ;; *) die "$tarball is not a .tar.gz bundle" ;; esac

# identity: the recipe's directory and the attempt's timestamp, as bundle.sh named them
stamp=$(basename "$tarball" .tar.gz)
recipe=$(basename "$(dirname "$tarball")")
run="$recipe/$stamp"
[[ $run =~ ^[A-Za-z0-9._-]+/[A-Za-z0-9._-]+$ ]] || die "can't name a run from $tarball"
size=$(stat -c %s "$tarball")
[ "$size" -lt $((95 * 1024 * 1024)) ] || die "$tarball is over 95 MB; GitHub refuses files over 100 MB"
digest=$(sha256sum "$tarball" | cut -d' ' -f1)
member() { tar -xzOf "$tarball" "$stamp/$1" 2>/dev/null || true; }
tar -tzf "$tarball" >/dev/null || die "$tarball isn't a readable gzip tarball"
outcome=$(member outcome.txt); outcome=${outcome:-"(no outcome.txt in the bundle)"}
commits=$(member commits.txt)
inputs=$(member inputs.txt | head -4)

# where it is published
repo=${EVIDENCE_REPO:-$(queue_meta repo)}
channel=${EVIDENCE_CHANNEL:-$(queue_meta channel)}
receipts=${EVIDENCE_RECEIPTS-$(queue_meta receipts)}
[[ $repo =~ ^[A-Za-z0-9._-]+/[A-Za-z0-9._-]+$ ]] \
  || die "bench/workstation-queue.txt declares no '# repo: owner/name' line (the bundle is kept)"
[[ -z $channel || $channel =~ ^[0-9]+$ ]] \
  || die "bench/workstation-queue.txt declares a malformed '# channel:' line (the bundle is kept)"
[[ -n $channel || $receipts == evidence ]] \
  || die "bench/workstation-queue.txt declares neither '# receipts: evidence' nor '# channel: N' (the bundle is kept)"
url=$(git remote get-url "$remote") || die "no git remote $remote"
case "$url" in *"$repo"|*"$repo.git"|*"$repo/") ;; *) die "remote $remote is $url, not $repo" ;; esac
if [ -n "$channel" ]; then
  "$gh" auth status >/dev/null 2>&1 || die "gh isn't signed in; run: gh auth login (the bundle is kept)"
fi

# 1. the archive: one commit on the orphan branch adding $run.tar.gz and $run.tar.gz.sha256,
#    made with git's plumbing, so neither the checkout nor its index is touched
path="$run.tar.gz"
blob=$(git hash-object -w "$tarball")
for attempt in 1 2 3; do
  git fetch -q "$remote" "+refs/heads/$branch:refs/remotes/$remote/$branch" 2>/dev/null || true
  parent=$(git rev-parse -q --verify "refs/remotes/$remote/$branch^{commit}" || true)
  if [ -n "$parent" ] && have=$(git rev-parse -q --verify "$parent:$path" 2>/dev/null); then
    [ "$have" = "$blob" ] || die "$path is already published with different contents; a run is published once"
    commit=$(git log -1 --format=%H "$parent" -- "$path")
    echo "submit: $path is already archived at $commit"
    break
  fi
  index=$(mktemp -u)
  export GIT_INDEX_FILE=$index
  [ -n "$parent" ] && git read-tree "$parent"
  git update-index --add --cacheinfo "100644,$blob,$path"
  sum=$(printf '%s  %s\n' "$digest" "$stamp.tar.gz" | git hash-object -w --stdin)
  git update-index --add --cacheinfo "100644,$sum,$path.sha256"
  tree=$(git write-tree)
  unset GIT_INDEX_FILE; rm -f "$index"
  commit=$(git commit-tree "$tree" ${parent:+-p "$parent"} -m "evidence: $run" -m "sha256 $digest")
  if git push -q "$remote" "$commit:refs/heads/$branch"; then
    echo "submit: archived $path at $commit"
    break
  fi
  # (refused: someone else published first, so build again on theirs; never a forced push)
  commit=""
  sleep $((attempt * 2))
done
[ -n "${commit:-}" ] || die "couldn't push to $branch (the bundle is kept; run the same command again)"

head=$(awk '$1 == "head" || $1 == "candidate" {print $2; exit}' <<<"$commits")

# 2. the evidence receipt, once, where the repository keeps receipts and the run has an attempt
if [[ $receipts == evidence && -n ${WORKSTATION_ATTEMPT:-} ]]; then
  here=$(dirname "$(realpath "${BASH_SOURCE[0]}")")
  receipt_sh=${WORKSTATION_RECEIPT_SH:-$here/receipt.sh}
  rec=$(mktemp)
  bash "$receipt_sh" json schema:int=1 event=evidence attempt="$WORKSTATION_ATTEMPT" run="$run" \
    bundle="$path" evidence_commit="$commit" sha256="$digest" size:int="$size" \
    outcome="$(head -1 <<<"$outcome")" head="$head" repo="$repo" > "$rec" \
    && EVIDENCE_REMOTE=$remote bash "$receipt_sh" publish "$WORKSTATION_ATTEMPT" evidence "$rec" \
    || { rm -f "$rec"; die "the bundle is archived at $commit, but its evidence receipt was not published; run the same command again (with WORKSTATION_ATTEMPT=$WORKSTATION_ATTEMPT)"; }
  rm -f "$rec"
fi
[ -n "$channel" ] || exit 0

# 3. the notice on a repository's own notice issue, once (only where it declares one)
marker="<!-- evidence: $run sha256:$digest -->"
posted=$("$gh" api --paginate "repos/$repo/issues/$channel/comments?per_page=100" \
  --jq ".[] | select(.body | contains(\"$marker\")) | .html_url" | head -1)
if [ -n "$posted" ]; then
  echo "submit: already posted: $posted"
  exit 0
fi
body=$(mktemp)
{
  echo "FROM: workstation"
  echo "RE: $run${head:+ @ $head}"
  echo "TYPE: LOG"
  echo
  echo "$marker"
  echo "A workstation run submitted with \`just submit\`."
  echo
  echo "- **Run:** \`$run\`"
  echo "- **Outcome:** $outcome"
  echo "- **Bundle:** [\`$path\`](https://github.com/$repo/blob/$commit/$path) at $commit, $size bytes"
  echo "- **SHA-256:** \`$digest\`"
  echo
  if [ -n "$commits$inputs" ]; then
    echo '```'
    [ -n "$commits" ] && echo "$commits"
    [ -n "$inputs" ] && echo "$inputs"
    echo '```'
    echo
  fi
  echo "Fetch and check: \`git fetch origin $branch && git show $commit:$path > b.tar.gz && sha256sum b.tar.gz\`"
} > "$body"
posted=$("$gh" api "repos/$repo/issues/$channel/comments" -F "body=@$body" --jq .html_url)
rm -f "$body"
echo "submit: posted $posted"
