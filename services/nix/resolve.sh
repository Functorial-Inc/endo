#!/bin/sh
# Only the resolver can use the network or write the store. No user input.
set -eu
case "$1" in z3|coq|dafny) ;; *) exit 64 ;; esac
image=debian@sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e
revision=ac62194c3917d5f474c1a844b6fd6da2db95077d
case "$(docker info --format '{{.OSType}}/{{.Architecture}}')" in
    linux/aarch64|linux/arm64) arch=aarch64; digest=af41d8defdb9fa17ee361220ee05a0c758d3e6231384a3f969a314f9133744ea ;;
    linux/x86_64|linux/amd64) arch=x86_64; digest=b409c55904c909ac3aeda3fb1253319f86a89ddd1ba31a5dec33d4a06414c72a ;;
    *) exit 69 ;;
esac
resolve() {
    docker run --rm --cpus=2 --memory=3g --pids-limit=256 -v endo-nix-v012:/root \
      -e NP_RUNTIME=proot -e NP_GIT=/bin/false "$@"
}
resolve "$image" sh -ec '
  test "$(df -Pk /root | awk "NR==2 {print \$4}")" -gt 6291456
  test "$(awk "/MemAvailable/ {print \$2}" /proc/meminfo)" -gt 4194304
'
if ! resolve "$image" sh -c 'echo "$1  /root/nix-portable" | sha256sum -c --status' check "$digest"; then
    if [ -n "${ENDO_NIX_PORTABLE:-}" ]; then
        cat "$ENDO_NIX_PORTABLE"
    else
        curl --max-time 120 -fsSL "https://github.com/DavHau/nix-portable/releases/download/v012/nix-portable-$arch"
    fi | resolve -i "$image" sh -ec '
      cat >/root/nix-portable
      echo "$1  /root/nix-portable" | sha256sum -c --status
      chmod 755 /root/nix-portable
    ' install "$digest"
fi
resolve "$image" timeout 60 /root/nix-portable nix --version >/dev/null
resolve -e NP_RUN=env --mount type=volume,src=endo-nix-v012,dst=/nix,volume-subpath=.nix-portable/nix \
  "$image" timeout -k 5 420 /root/nix-portable nix build --print-out-paths --no-link --max-jobs 0 "github:NixOS/nixpkgs/$revision#$1"
