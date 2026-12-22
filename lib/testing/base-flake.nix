{ inputs }:

let
  source = inputs.migration-base;
in
{
  baseFlake = builtins.getFlake "path:${builtins.unsafeDiscardStringContext source.outPath}?narHash=${source.narHash}";
}
