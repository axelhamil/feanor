# A fork

The commented [`example`](hosts/example/default.nix) host lists every profile, feature, hardware module and app Fëanor ships, one line each to uncomment.

1. Run `nix run .#init`, which:
   - writes `hosts/<host>/default.nix` from the [example host](hosts/example/default.nix) and `users/<login>/default.nix` from the [example person](users/alice/default.nix);
   - removes the examples.
