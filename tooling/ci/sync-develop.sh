export GIT_AUTHOR_NAME="github-actions[bot]"
export GIT_AUTHOR_EMAIL="41898282+github-actions[bot]@users.noreply.github.com"
export GIT_COMMITTER_NAME=$GIT_AUTHOR_NAME
export GIT_COMMITTER_EMAIL=$GIT_AUTHOR_EMAIL

git fetch --tags origin main

if git merge-base --is-ancestor origin/main HEAD; then
  echo "develop already contains main"
  exit 0
fi

source=origin/main
last_release=$(git describe --tags --first-parent --match 'v*' --abbrev=0 HEAD 2>/dev/null || true)

if [ -n "$last_release" ]; then
  released_at=$(git log -1 --format=%ct "$last_release^{commit}")
  synced=$(git rev-list --count --merges "$last_release..HEAD")
  bridge_date="@$((released_at + synced + 1)) +0000"
  source=$(GIT_AUTHOR_DATE="$bridge_date" GIT_COMMITTER_DATE="$bridge_date" \
    git commit-tree "origin/main^{tree}" -p origin/main -m "chore: bridge main into develop")
fi

git merge --no-ff -m "chore: merge main into develop" "$source"
git push origin HEAD:develop
