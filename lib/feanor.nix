{ lib }:

{
  feanorCommand =
    pkgs: package: name:
    {
      command,
      runtimeInputs ? [ ],
      runtimeEnv ? null,
    }:
    pkgs.writeShellApplication {
      inherit name runtimeEnv;
      runtimeInputs = [ package ] ++ runtimeInputs;
      text = ''exec ${package.meta.mainProgram} ${command} "$@"'';
    };

  wrapFeanor =
    pkgs: feanor:
    {
      commands ? [ ],
      runtimeInputs ? [ ],
      environment ? { },
    }:
    let
      wrapperArgs =
        lib.optionals (commands != [ ]) [
          "--prefix"
          "FEANOR_COMMANDS_PATH"
          ":"
          (lib.makeBinPath commands)
        ]
        ++ lib.optionals (runtimeInputs != [ ]) [
          "--prefix"
          "PATH"
          ":"
          (lib.makeBinPath runtimeInputs)
        ]
        ++ lib.concatLists (
          lib.mapAttrsToList (name: value: [
            "--set-default"
            name
            value
          ]) environment
        );
    in
    if wrapperArgs == [ ] then
      feanor
    else
      pkgs.symlinkJoin {
        name = "feanor";
        paths = [ feanor ];
        nativeBuildInputs = [ pkgs.makeBinaryWrapper ];
        postBuild = ''
          wrapProgram $out/bin/feanor ${lib.escapeShellArgs wrapperArgs}
        '';
        meta.mainProgram = "feanor";
      };
}
