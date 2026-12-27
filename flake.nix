{
  description = "Stars!: the server, what it sends to browsers, and both as a container image";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";

  outputs =
    { self, nixpkgs }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "aarch64-darwin"
      ];
      forEachSystem = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
    in
    {
      packages = forEachSystem (
        pkgs:
        let
          server = pkgs.callPackage ./nix/server.nix { };
          web = pkgs.callPackage ./nix/web.nix { };
        in
        {
          inherit server web;
          default = server;
        }
        // nixpkgs.lib.optionalAttrs pkgs.stdenv.hostPlatform.isLinux {
          image = pkgs.callPackage ./nix/image.nix { inherit server web; };
        }
        // nixpkgs.lib.optionalAttrs (pkgs.stdenv.hostPlatform.system == "x86_64-linux") {
          dosbox-image = pkgs.callPackage ./nix/dosbox.nix { };
        }
      );

      devShells = forEachSystem (pkgs: {
        default = pkgs.mkShell {
          packages = [
            pkgs.cargo
            pkgs.clippy
            pkgs.rustc
            pkgs.rustfmt
            pkgs.lld
            pkgs.wasm-bindgen-cli
            pkgs.binaryen
            pkgs.kubernetes-helm
          ];
        };
      });
    };
}
