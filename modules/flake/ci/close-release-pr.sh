target=${1:?usage: close-release-pr <target branch>}

gh pr list --repo "$GITHUB_REPOSITORY" --state open \
  --base "$target" --head "release-please--branches--$target" \
  --json number,isCrossRepository --jq '.[] | select(.isCrossRepository | not) | .number' |
  xargs -r -n1 gh pr close --repo "$GITHUB_REPOSITORY"
