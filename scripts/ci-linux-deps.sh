#!/usr/bin/env bash
set -euo pipefail
shopt -s nullglob

archives="$RUNNER_TEMP/apt"
debs=("$archives"/*.deb)
if (( ${#debs[@]} == 0 )); then
    packages=(libasound2-dev libpipewire-0.3-dev pipewire libfontconfig1-dev libwayland-dev libxkbcommon-x11-dev)
    # Bindgen loads libclang at runtime. The runner usually has the shared library.
    clang=(/usr/lib/llvm-*/lib/libclang.so* /usr/lib/x86_64-linux-gnu/libclang-[0-9]*.so*)
    if (( ${#clang[@]} == 0 )); then
        packages+=(libclang-dev)
    fi

    mkdir -p "$archives"
    sudo apt-get -o Acquire::Languages=none update
    sudo apt-get -o Dir::Cache::archives="$archives" install -y --download-only --no-install-recommends "${packages[@]}"
    debs=("$archives"/*.deb)
fi

if (( ${#debs[@]} )); then
    # APT can prefer a mirror even when given the same version as a local file.
    options=()
    if [[ ${RUNNER_ENVIRONMENT:-} == github-hosted ]]; then
        # A crashed hosted VM is discarded, so unpacking can skip per-file syncs.
        options+=(--force-unsafe-io)
    fi
    sudo dpkg "${options[@]}" --install "${debs[@]}"
fi
