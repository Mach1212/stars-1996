{ lib, rustPlatform }:

rustPlatform.buildRustPackage {
  pname = "stars-server";
  version = (lib.importTOML ../Cargo.toml).workspace.package.version;
  src = import ./source.nix { inherit lib; };
  cargoLock.lockFile = ../Cargo.lock;
  cargoBuildFlags = [ "--package=stars-server" ];
  # nixpkgs asks for the system's TLS library. The one inside its crate is what the tests run with.
  preBuild = "unset AWS_LC_SYS_USE_SYSTEM";
  # The workflow "Check" runs the tests.
  doCheck = false;
  meta.mainProgram = "stars-server";
}
