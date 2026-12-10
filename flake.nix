{
  description = "Export tagged Obsidian notes for a Quartz site";

  inputs.nixpkgs.url = "github:nixos/nixpkgs/nixpkgs-unstable";

  outputs =
    { self, nixpkgs }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      forAllSystems = nixpkgs.lib.genAttrs systems;

      quartzVersion = "5.5.0";
      quartzRev = "de7522dad95c28ae7266f6318a1dacf0b0d449e3";
    in
    {
      packages = forAllSystems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
        in
        {
          obsidian_export = pkgs.rustPlatform.buildRustPackage {
            pname = "obsidian_export";
            version = "0.1.0";

            src = nixpkgs.lib.cleanSource ./.;
            cargoLock.lockFile = ./Cargo.lock;

            meta = {
              description = "Export tagged Obsidian notes for a Quartz site";
              mainProgram = "obsidian_export";
            };
          };

          quartz = pkgs.buildNpmPackage {
            pname = "quartz";
            version = quartzVersion;

            src = pkgs.fetchFromGitHub {
              owner = "jackyzha0";
              repo = "quartz";
              rev = quartzRev;
              hash = "sha256-oiwQlJ0NT2s0MC2wAlmrAdJHv/JVYmcgoH4yX8gm6Tg=";
            };

            npmDepsHash = "sha256-uDULbPX76Ig9p0z7D9BQ0ihWNKVXdWyC0+d49gWdNF8=";
            dontNpmBuild = true;

            # Keep the full source tree (including node_modules) so the service
            # can run it from a writable copy without any runtime install.
            installPhase = ''
              runHook preInstall
              mkdir -p $out
              cp -a . $out/
              runHook postInstall
            '';

            meta.mainProgram = "quartz";
          };

          default = self.packages.${system}.obsidian_export;
        }
      );

      overlays.default = final: prev: {
        obsidian_export = self.packages.${final.stdenv.hostPlatform.system}.obsidian_export;
        quartz = self.packages.${final.stdenv.hostPlatform.system}.quartz;
      };

      nixosModules.default = import ./module.nix { inherit self; };
    };
}
