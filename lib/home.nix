{ lib }:

let
  relativeToHome = home: path: lib.removePrefix "${home.home.homeDirectory}/" path;
in
{
  inherit relativeToHome;

  persistInEveryHome =
    pathIn:
    { options, ... }:
    {
      config = lib.optionalAttrs (options ? home-manager) {
        home-manager.sharedModules = [
          (home: {
            home.persistence."/persist".directories = [
              (relativeToHome home.config (pathIn home.config))
            ];
          })
        ];
      };
    };
}
