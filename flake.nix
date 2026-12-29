{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };
  outputs = { self, nixpkgs, flake-utils, rust-overlay }:
    flake-utils.lib.eachDefaultSystem
      (system:
        let
          overlays = [ (import rust-overlay) ];
          pkgs = import nixpkgs {
            inherit system overlays;
          };
          rustToolchain = pkgs.pkgsBuildHost.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;
          # utoipa-swagger-ui's build script downloads Swagger UI over the
          # network by default, which fails in the Nix sandbox. Pre-fetch it
          # and hand it to the build script via a file:// URL.
          swaggerUiZip = pkgs.fetchurl {
            url = "https://github.com/swagger-api/swagger-ui/archive/refs/tags/v5.17.14.zip";
            hash = "sha256-SBJE0IEgl7Efuu73n3HZQrFxYX+cn5UU5jrL4T5xzNw=";
          };
          rustPackage = pname:
            pkgs.rustPlatform.buildRustPackage {
              inherit pname;
              version = "0.1.0";
              src = self;
              cargoLock.lockFile = ./Cargo.lock;
              cargoBuildFlags = [ "-p" pname ];
              doCheck = false;
              SWAGGER_UI_DOWNLOAD_URL = "file://${swaggerUiZip}";
            };
        in
        with pkgs;
        {
          devShells.default = mkShell {
            buildInputs = [
              rustToolchain
              # sqlx (tls-native-tls -> openssl-sys) needs these on Linux
              openssl
              pkg-config
            ];
            SWAGGER_UI_DOWNLOAD_URL = "file://${swaggerUiZip}";
          };

          packages = {
            api = rustPackage "api";
            workers = rustPackage "workers";
          };

          packages.oscillator-api-image =
            let
              api = self.packages.${system}.api;
            in
            dockerTools.streamLayeredImage {
              name = "ghcr.io/oatmilkcat/oscillator/api";
              tag = "latest";
              contents = [ api cacert ];
              config = {
                Cmd = [ "${api}/bin/api" ];
                ExposedPorts = { "3000/tcp" = { }; };
                Env = [
                  "SSL_CERT_FILE=${cacert}/etc/ssl/certs/ca-bundle.crt"
                ];
              };
            };

          packages.oscillator-workers-image =
            let
              workers = self.packages.${system}.workers;
            in
            dockerTools.streamLayeredImage {
              name = "ghcr.io/oatmilkcat/oscillator/workers";
              tag = "latest";
              contents = [ workers cacert ];
              config = {
                Cmd = [ "${workers}/bin/workers" ];
                Env = [
                  "SSL_CERT_FILE=${cacert}/etc/ssl/certs/ca-bundle.crt"
                ];
              };
            };
        }
      );
}
