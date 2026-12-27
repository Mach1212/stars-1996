# The image of the pods that the chatbot tries out the original in: DOSBox-X on a screen nobody sees, and
# the program that works both. Neither the original nor Windows is in it: they are on a volume.
{
  lib,
  rustPlatform,
  runCommand,
  dockerTools,
  dosbox-x,
  tini,
  xvfb,
}:

let
  version = (lib.importTOML ../Cargo.toml).workspace.package.version;

  program = rustPlatform.buildRustPackage {
    pname = "stars-dosbox";
    inherit version;
    src = import ./source.nix { inherit lib; };
    cargoLock.lockFile = ../Cargo.lock;
    cargoBuildFlags = [ "--package=stars-dosbox" ];
    doCheck = false;
    meta.mainProgram = "stars-dosbox";
  };

  # nixpkgs wraps it in a script with yad, to ask on the desktop whether to quit, and yad brings two
  # desktop toolkits and a browser engine along. The name is as long as before, so that the paths in the
  # program can be changed.
  dosbox = runCommand dosbox-x.name { } ''
    mkdir -p $out/bin $out/share
    cp -R ${dosbox-x}/share/dosbox-x $out/share/
    sed "s|${dosbox-x}|$out|g" ${dosbox-x}/bin/.dosbox-x-wrapped >$out/bin/dosbox-x
    chmod +x $out/bin/dosbox-x
  '';
in
dockerTools.buildLayeredImage {
  name = "ghcr.io/mach1212/stars-1996";
  tag = "${version}-dosbox";
  # The screen compiles its keyboard with a program that it starts through /bin/sh.
  contents = [ dockerTools.binSh ];
  config = {
    Entrypoint = [
      "${tini}/bin/tini"
      "--"
      (lib.getExe program)
    ];
    Env = [
      "LISTEN=0.0.0.0:8080"
      "ORIGINAL_DIR=/original"
      "WORK_DIR=/work"
      "PATH=${
        lib.makeBinPath [
          dosbox
          xvfb
        ]
      }"
    ];
    ExposedPorts."8080/tcp" = { };
    User = "65532:65532";
    Labels = {
      "org.opencontainers.image.source" = "https://github.com/Mach1212/stars-1996";
      "org.opencontainers.image.licenses" = "MIT";
      "org.opencontainers.image.version" = version;
    };
  };
}
