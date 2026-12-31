{
  lib,
  pkgs,
  numtide,
  repository,
}:

let
  limits = import ./_limits.nix { inherit lib; };

  instructions =
    builtins.replaceStrings
      [ "@repository@" ]
      [ (if repository == null then "the directory you start in" else "`${repository}`") ]
      (builtins.readFile ./instructions.md);

  absolute = directory: if lib.hasPrefix "/" directory then "/${directory}" else directory;

  shared = {
    inherit lib limits instructions;

    instructionsFile = "${pkgs.writeText "agent-instructions.md" instructions}";

    claudeRules =
      map (phrase: "Bash(${phrase} *)") limits.phrases
      ++ map (directory: "Read(${absolute directory}/**)") limits.secretDirectories;

    writeDirectory = name: text: "${pkgs.writeTextDir name text}";
  };
in
{
  inherit instructions;

  packageOf = name: entry: if entry.fromNixpkgs or false then pkgs.${name} else numtide.${name};

  launchOf =
    name: entry:
    {
      arguments = [ ];
      environment = { };
    }
    // entry.launch (shared // { writeFile = file: text: "${pkgs.writeText "${name}-${file}" text}"; });
}
