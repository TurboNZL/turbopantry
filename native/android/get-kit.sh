#!/bin/sh
# Fetches the shared design kit (turboengine, module compose-kit) at the commit in KIT_REF. It is not kept in this repository, so nobody can change it here by
# accident: changes are asked for in the engine. A newer one: put its commit in KIT_REF.
#   native/android/get-kit.sh [an engine checkout]
set -eu
cd "$(dirname "$0")"
ref=$(cat KIT_REF); from=${1:-https://github.com/TurboNZL/turboengine}
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
git clone --quiet --no-checkout "$from" "$tmp/engine"
rm -rf kit && mkdir kit
git -C "$tmp/engine" archive "$ref:modules/compose-kit/files/apps/android/kit" | tar -x -C kit
echo "the kit of turboengine $ref"
