# The page and the client as WebAssembly.
{
  lib,
  rustPlatform,
  lld,
  wasm-bindgen-cli,
  binaryen,
}:

rustPlatform.buildRustPackage {
  pname = "stars-web";
  version = (lib.importTOML ../Cargo.toml).workspace.package.version;
  src = import ./source.nix { inherit lib; };
  cargoLock.lockFile = ../Cargo.lock;
  nativeBuildInputs = [
    lld
    wasm-bindgen-cli
    binaryen
  ];
  buildPhase = "bash tools/build-web.sh $out";
  dontInstall = true;
  doCheck = false;
}
