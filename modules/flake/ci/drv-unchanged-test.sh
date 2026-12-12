fail() {
  echo "FAIL: $*" >&2
  exit 1
}

export HOME=$PWD/home FAKE=$PWD/fake NIX_NO_HOST='' NIX_FAIL_BASE='' GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@example.com GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@example.com
mkdir -p "$HOME" "$FAKE"
git config --global init.defaultBranch main

repo() {
  rm -rf repo
  git init -q repo
  echo a >repo/file
  git -C repo add file
  git -C repo commit -q -m base
  echo b >repo/file
  git -C repo commit -q -am "$@"
}

run() {
  local out=$1 status=0
  shift
  (cd repo && "$DRV_UNCHANGED" "$@") >"$out" 2>"$out.err" || status=$?
  echo "$status"
}

tokens() {
  echo "$1" >"$FAKE/base"
  echo "$2" >"$FAKE/head"
}

repo change
tokens same same
status=$(run same.out HEAD~1)
[ "$status" -eq 0 ] || fail "equal derivations exit with $status: $(cat same.out same.out.err)"
grep -qxF "### Derivations (x86_64-linux)" same.out || fail "no header: $(cat same.out)"
grep -qxF -- "- example: unchanged" same.out || fail "example is not unchanged: $(cat same.out)"
grep -qxF -- "- example-server: unchanged" same.out || fail "example-server is not unchanged: $(cat same.out)"

tokens before after
status=$(run changed.out HEAD~1)
[ "$status" -eq 1 ] || fail "an undeclared change exits with $status: $(cat changed.out)"
grep -qxF -- "- example: changed" changed.out || fail "example is not changed: $(cat changed.out)"
grep -qF "Drv-change:" changed.out || fail "an undeclared change does not tell how to declare it: $(cat changed.out)"

tokens same same
NIX_NO_HOST=example-server
status=$(run new.out HEAD~1)
[ "$status" -eq 1 ] || fail "an undeclared new host exits with $status: $(cat new.out)"
grep -qxF -- "- example-server: new host" new.out || fail "example-server is not a new host: $(cat new.out)"
grep -qxF -- "- example: unchanged" new.out || fail "example is not unchanged beside a new host: $(cat new.out)"
NIX_NO_HOST=

repo change -m "Drv-change: moves the host files"
tokens before after
status=$(run declared.out HEAD~1)
[ "$status" -eq 0 ] || fail "a declared change exits with $status: $(cat declared.out)"
grep -qxF -- "- example: changed" declared.out || fail "a declared change is not listed: $(cat declared.out)"
grep -qxF "Declared: moves the host files" declared.out || fail "the reason is not shown: $(cat declared.out)"

tokens same same
NIX_FAIL_BASE=1
status=$(run broken.out HEAD~1)
[ "$status" -eq 1 ] || fail "a base that does not evaluate exits with $status: $(cat broken.out)"
! grep -qF "unchanged" broken.out || fail "a host that does not evaluate is reported unchanged: $(cat broken.out)"
NIX_FAIL_BASE=

status=$(run usage.out)
[ "$status" -eq 2 ] || fail "no argument exits with $status instead of 2"
grep -qF "usage: drv-unchanged <base rev or branch>" usage.out.err || fail "no argument prints no usage: $(cat usage.out.err)"

echo "drv-unchanged: all scenarios passed"
