#!/bin/sh
# Bounded compatibility matrix: download pinned zellij release binaries and
# run the dedicated explicit-layout/default-layout smoke cells against each.
set -e

: "${ZVT_ZELLIJ_VERSIONS:=0.46.1 0.46.2}"

arch=$(uname -m)
case "$arch" in
    arm64|aarch64) arch=aarch64 ;;
    x86_64|amd64) arch=x86_64 ;;
    *) echo "unsupported architecture for zellij releases: $arch" >&2; exit 1 ;;
esac

os=$(uname -s)
case "$os" in
    Darwin) platform=apple-darwin ;;
    Linux) platform=unknown-linux-musl ;;
    *) echo "unsupported OS for zellij releases: $os" >&2; exit 1 ;;
esac

asset="zellij-no-web-${arch}-${platform}"
out_root=".e2e/zellij-bin"
mkdir -p "$out_root"

sha256() {
    if command -v shasum >/dev/null 2>&1; then
        shasum -a 256 "$1" | awk '{print $1}'
    else
        sha256sum "$1" | awk '{print $1}'
    fi
}

host_target=$(rustc -vV | sed -n 's/^host: //p')

for version in $ZVT_ZELLIJ_VERSIONS; do
    dir="$out_root/v$version"
    bin="$dir/zellij"
    tarball="$dir/$asset.tar.gz"
    checksum="$dir/$asset.sha256sum"
    mkdir -p "$dir"

    url_base="https://github.com/zellij-org/zellij/releases/download/v$version"
    echo "==> zellij v$version ($asset)"
    if [ ! -f "$checksum" ]; then
        curl -fL --retry 3 "$url_base/$asset.sha256sum" -o "$checksum"
    fi
    expected=$(awk '{print $1}' "$checksum")

    if [ ! -x "$bin" ] || [ "$(sha256 "$bin")" != "$expected" ]; then
        curl -fL --retry 3 "$url_base/$asset.tar.gz" -o "$tarball"
        tar -xzf "$tarball" -C "$dir"
        chmod +x "$bin"
        actual=$(sha256 "$bin")
        if [ "$actual" != "$expected" ]; then
            echo "checksum mismatch for $bin: expected $expected, got $actual" >&2
            exit 1
        fi
    fi

    "$bin" --version
    env ZVT_ZELLIJ_BIN="$bin" ZVT_ZELLIJ_VERSION="$version" \
        cargo test compatibility_ --test e2e --target "$host_target" -- \
        --ignored --test-threads=1
    echo "==> zellij v$version: PASS"
done
