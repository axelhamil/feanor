set -euo pipefail

settings=$1

field() {
  jq -r --arg name "$name" ".agents[] | select(.name == \$name) | $1" "$settings"
}

run() {
  env "${environment[@]}" timeout 120 "$program" "$@" </dev/null 2>&1
}

limits_of() {
  case $name in
  opencode) run debug config | grep -c '"ask"' ;;
  kilocode-cli) run debug config | grep -c '"ask"' ;;
  droid)
    jq .permissionRules "$(field '.arguments[3]')" >rules.json
    run rules check --file rules.json | grep -c '^ok '
    ;;
  *) echo unread ;;
  esac
}

failed=()
for name in $(jq -r '.agents[].name' "$settings"); do
  export HOME=$PWD/home/$name
  mkdir -p "$HOME"
  program=$(field .program)
  eval "arguments=($(field '.arguments | @sh'))"
  eval "environment=($(field '.environment | to_entries | map("\(.key)=\(.value)") | @sh'))"

  if version=$(run --version) && help=$(run "${arguments[@]}" --help) && [[ -n $help ]] && limits=$(limits_of); then
    echo "$name: $(head -n 1 <<<"$version") (limits: $limits)"
  else
    echo "$name does not start: ${version:-} ${help:-} ${limits:-}" >&2
    failed+=("$name")
  fi
done

[[ ${#failed[@]} -eq 0 ]] || {
  echo "agents that do not start: ${failed[*]}" >&2
  exit 1
}
