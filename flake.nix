{
  inputs.fenix = {
    url = "github:nix-community/fenix";
    inputs.nixpkgs.follows = "nixpkgs";
  };
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { fenix, nixpkgs, ... }:
    let
      systems = [ "aarch64-darwin" "aarch64-linux" "x86_64-linux" ];
      forAllSystems = nixpkgs.lib.genAttrs systems;
      env = system:
        let pkgs = nixpkgs.legacyPackages.${system};
        in {
          packages = [
            (fenix.packages.${system}.complete.withComponents [ "cargo" "clippy" "rust-src" "rustc" "rustfmt" ])
            fenix.packages.${system}.rust-analyzer
            pkgs.stdenv.cc
          ] ++ pkgs.lib.optionals pkgs.stdenv.hostPlatform.isLinux [
            pkgs.pkg-config
            pkgs.fontconfig
          ];
          vars = {
            BLIT_DEMO_FONTS = "${pkgs.mononoki}/share/fonts/opentype";
          } // pkgs.lib.optionalAttrs pkgs.stdenv.hostPlatform.isLinux {
            PKG_CONFIG_PATH =
              let pc = with pkgs; [ fontconfig freetype expat zlib bzip2 brotli libpng ];
              in "${pkgs.lib.makeSearchPathOutput "dev" "lib/pkgconfig" pc}:${pkgs.lib.makeSearchPathOutput "dev" "share/pkgconfig" pc}";
            LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath (with pkgs; [ fontconfig libxkbcommon wayland ]);
          };
        };
    in {
      devShells = forAllSystems (system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          shell = env system;
        in { default = pkgs.mkShell ({ inherit (shell) packages; } // shell.vars); });

      # run from a checkout, extra arguments go to the program or to divan as a bench filter
      apps = forAllSystems (system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          shell = env system;
          app = name: command: {
            type = "app";
            program = pkgs.lib.getExe (pkgs.writeShellApplication {
              name = "blit-demo-${name}";
              runtimeInputs = shell.packages;
              runtimeEnv = shell.vars;
              text = ''exec ${command} "$@"'';
            });
          };
        in {
          # the dashboard in this terminal, best in kitty or ghostty
          tui = app "tui" "cargo run --release --bin tui --";
          # the dashboard in a window, drawn by the software renderer
          gui = app "gui" "cargo run --release --bin gui --";
          # frame timings for both platforms, `nix run .#bench -- tui` runs only the terminal
          bench = app "bench" "cargo bench --bench frame --";
        });
    };
}
