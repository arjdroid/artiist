{
  description = "Artiist - ASCII Art Generator";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = { self, nixpkgs, flake-utils, rust-overlay }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        overlays = [ (import rust-overlay) ];
        pkgs = import nixpkgs {
          inherit system overlays;
        };

        rustToolchain = pkgs.rust-bin.stable.latest.default.override {
          extensions = [ "rust-src" "rust-analyzer" ];
          targets = [ "wasm32-unknown-unknown" ];
        };
      in
      {
        devShells.default = pkgs.mkShell {
          buildInputs = with pkgs; [
            # Rust
            rustToolchain

            # WASM
            wasm-pack
            wasm-bindgen-cli

            # Typst for PDF/SVG output
            typst

            # Elm for web frontend
            elmPackages.elm
            elmPackages.elm-format

            # Image libraries
            pkg-config

            # Build dependencies
            openssl
          ];

          shellHook = ''
            echo "Artiist dev environment ready"
            echo "Rust: $(rustc --version)"
          '';

          RUST_BACKTRACE = "1";
        };
      }
    );
}
