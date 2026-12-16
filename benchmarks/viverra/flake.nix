{
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
  outputs = { self, nixpkgs }: {
    packages = nixpkgs.lib.genAttrs [ "aarch64-darwin" "x86_64-darwin" "x86_64-linux" "aarch64-linux" ] (system:
      let pkgs = nixpkgs.legacyPackages.${system}; in {
        default = pkgs.buildEnv {
          name = "endo-viverra";
          paths = [ pkgs.cbmc pkgs.clang pkgs.gcc ];
          pathsToLink = [ "/bin" ];
          ignoreCollisions = true;
        };
      });
  };
}
