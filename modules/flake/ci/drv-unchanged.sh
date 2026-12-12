if [ "$#" -ne 1 ]; then
  echo "usage: drv-unchanged <base rev or branch>" >&2
  echo "Compares the toplevel derivation of each host with the base's. Nix only sees tracked files: git add new ones first." >&2
  exit 2
fi

base_rev=$(git rev-parse "$1")
base_flake="git+file://$PWD?rev=$base_rev"
system=$(nix eval --impure --raw --expr builtins.currentSystem)
pinned='host: (host.extendModules { modules = [ ({ lib, ... }: { system.configurationRevision = lib.mkForce "pinned"; }) ]; }).config.system.build.toplevel.drvPath'
status=0
changed=false

drv() {
  nix eval --raw "$1#nixosConfigurations.$2" --apply "$pinned"
}

report() {
  echo "- $1: $2"
  [ "$2" = unchanged ] || changed=true
}

echo "### Derivations ($system)"
echo

for host in $(nix eval --raw ".#ci.hosts.$system" --apply 'builtins.concatStringsSep " "'); do
  after=$(drv . "$host") || { status=1; continue; }
  present=$(nix eval --json "$base_flake#nixosConfigurations" --apply "hosts: hosts ? \"$host\"") || { status=1; continue; }
  [ "$present" = true ] || { report "$host" "new host"; continue; }
  before=$(drv "$base_flake" "$host") || { status=1; continue; }
  if [ "$before" = "$after" ]; then report "$host" unchanged; else report "$host" changed; fi
done

[ "$changed" = true ] || exit "$status"

reason=$(git log --format='%(trailers:key=Drv-change,valueonly)' "$base_rev..HEAD" | grep -m1 . || true)
echo

if [ -n "$reason" ]; then
  echo "Declared: $reason"
  exit "$status"
fi

echo "A host derivation changed and no commit declares it. If the change is intended, add a \`Drv-change: <reason>\` trailer to a commit of this branch."
exit 1
