export GIT_CONFIG_GLOBAL=$PWD/gitconfig
git config --global user.name maintainer
git config --global user.email maintainer@example.org
git config --global init.defaultBranch main
git config --global advice.detachedHead false

released_at=1700000000

fail() {
  printf 'sync-develop-test: %s: %s\n' "$scenario" "$*" >&2
  git -C work log --graph --date=unix --format='%h %cd %d %s' --all >&2
  exit 1
}

commit_on() {
  local branch=$1 seconds=$2 file=$3 subject=$4 date
  date="@$((released_at + seconds)) +0000"
  git -C work switch -q "$branch"
  printf '%s\n' "$subject" >"work/$file"
  git -C work add "$file"
  GIT_AUTHOR_DATE=$date GIT_COMMITTER_DATE=$date git -C work commit -q -m "$subject"
  git -C work push -q origin "$branch"
}

tag_release() {
  git -C work tag "$1" "$2"
  git -C work push -q origin "$1"
}

start() {
  scenario=$1
  mkdir "$scenario"
  cd "$scenario"
  git init -q --bare origin.git
  git clone -q origin.git work 2>/dev/null
  git -C work commit -q --allow-empty -m "chore: start"
  git -C work push -q origin main
  git -C work branch develop
  commit_on develop 0 version "chore: release 0.1.0"
}

release_develop() {
  tag_release "$1" develop
  git -C work push -q origin develop:main
  git -C work fetch -q origin main:main
}

sync() {
  git clone -q --branch develop origin.git checkout
  (cd checkout && sync-develop) >sync.log 2>&1
}

finish_sync() {
  rm -r checkout
  git -C work switch -q develop
  git -C work pull -q --ff-only origin develop
}

synced() {
  sync || fail "the sync failed: $(cat sync.log)"
  finish_sync
}

date_of() { git -C work log -1 --format=%ct "$1"; }

expect_bridge() {
  local bridge=develop^2
  [[ $(git -C work rev-parse "$bridge^") == $(git -C work rev-parse origin/main) ]] ||
    fail "the second parent of the sync is not a bridge on top of main"
  [[ $(git -C work rev-parse "$bridge^{tree}") == $(git -C work rev-parse "origin/main^{tree}") ]] ||
    fail "the bridge does not hold the files of main"
  [[ $(date_of "$bridge") -gt $1 ]] || fail "the bridge is not dated after $1"
}

expect_before() {
  [[ $(date_of develop^2) -lt $1 ]] || fail "the bridge is not dated before the pending commit of $1"
}

expect_pending_walked_first() {
  local release=$1 walked subject
  shift
  walked=$(git -C work log --date-order --format='%H %s' develop | sed "/^$(git -C work rev-parse "$release^{commit}") /q")
  for subject in "$@"; do
    grep -q " $subject\$" <<<"$walked" || fail "$subject is hidden behind $release"
  done
}

expect_fast_forward() {
  git -C work push -q origin develop:main || fail "main does not fast-forward to develop"
}

start pending
release_develop v0.1.0
commit_on develop 60 two "feat: add two"
commit_on main 300 hotfix "fix: hotfix a"
commit_on main 400 version "chore: release 0.1.1"
tag_release v0.1.1 main
commit_on develop 500 three "feat: add three"
synced
expect_bridge "$released_at"
expect_before $((released_at + 60))
expect_pending_walked_first v0.1.1 "feat: add two" "feat: add three"
[[ $(cat work/hotfix) == "fix: hotfix a" ]] || fail "develop lacks the hotfix"
first_bridge=$(date_of develop^2)

commit_on main 600 lock "chore: update flake inputs"
synced
expect_bridge "$first_bridge"
expect_before $((released_at + 60))
expect_pending_walked_first v0.1.1 "feat: add two" "feat: add three"
expect_fast_forward
cd ..

start nothing-pending
release_develop v0.1.0
commit_on main 300 hotfix "fix: hotfix a"
synced
expect_bridge "$released_at"
first_bridge=$(date_of develop^2)
commit_on main 400 lock "chore: update flake inputs"
synced
expect_bridge "$first_bridge"
expect_fast_forward
cd ..

start in-sync
release_develop v0.1.0
commit_on develop 60 two "feat: add two"
before=$(git -C origin.git rev-parse develop)
synced
[[ $(git -C origin.git rev-parse develop) == "$before" ]] || fail "develop moved"
grep -qx "develop already contains main" sync.log || fail "it does not say why nothing moved"
cd ..

start no-release-tag
git -C work push -q origin develop:main
git -C work fetch -q origin main:main
commit_on develop 60 two "feat: add two"
commit_on main 300 lock "chore: update flake inputs"
synced
[[ $(git -C work rev-parse develop^2) == $(git -C work rev-parse origin/main) ]] ||
  fail "main is not merged as it is"
expect_fast_forward
cd ..

start conflict
release_develop v0.1.0
commit_on develop 60 shared "feat: add two"
commit_on main 300 shared "fix: hotfix a"
commit_on main 400 version "chore: release 0.1.1"
tag_release v0.1.1 main
before=$(git -C origin.git rev-parse develop)
if sync; then fail "a conflict passed"; fi
[[ $(git -C origin.git rev-parse develop) == "$before" ]] || fail "a conflict moved develop"
printf 'resolved\n' >checkout/shared
git -C checkout add shared
git -C checkout commit -q --no-edit
[[ $(git -C checkout log -1 --format=%cn) == maintainer ]] || fail "the resolution is not the maintainer's"
git -C checkout push -q origin HEAD:develop
finish_sync
expect_bridge "$released_at"
expect_pending_walked_first v0.1.1 "feat: add two"
expect_fast_forward
cd ..
