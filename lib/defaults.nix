{ lib }:

{
  mkDefaults = lib.mapAttrsRecursiveCond (attrs: !lib.isDerivation attrs) (_: lib.mkDefault);
}
