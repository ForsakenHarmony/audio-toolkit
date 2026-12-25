#!/usr/bin/env bash
set -euo pipefail

archives="$RUNNER_TEMP/apt"
if ! compgen -G "$archives/*.deb" > /dev/null; then
    mkdir -p "$archives"
    sudo apt-get -o Acquire::Languages=none update
    sudo apt-get -o Dir::Cache::archives="$archives" install -y --download-only --no-install-recommends \
        libasound2-dev libpipewire-0.3-dev pipewire libclang-dev libfontconfig1-dev libwayland-dev libxkbcommon-x11-dev
fi

sudo apt-get install -y --no-install-recommends "$archives"/*.deb
touch "$RUNNER_TEMP/apt.done"
