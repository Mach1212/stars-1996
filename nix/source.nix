# What the programs are built from, so that a change to anything else does not build them again.
{ lib }:

lib.fileset.toSource {
  root = ../.;
  fileset = lib.fileset.unions [
    ../Cargo.toml
    ../Cargo.lock
    ../assets
    ../crates
    ../tools/build-web.sh
    ../tools/reference/dosbox.conf
    ../web
  ];
}
