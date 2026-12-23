#!/usr/bin/env bash
# Fetches the saved games that the tests read into fixtures/. Tests skip what is not there.
set -euo pipefail

cd "$(dirname "$0")/.."
commit=a6ec159bd8f11e141b701d1fb0231d7dab400014
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

git init -q "$work"
git -C "$work" remote add origin https://github.com/dparnell/stars-like-rust.git
git -C "$work" config core.sparseCheckout true
echo /fixtures/ >"$work/.git/info/sparse-checkout"
git -C "$work" fetch -q --depth 1 --filter=blob:none origin "$commit"
git -C "$work" checkout -q FETCH_HEAD
rm -rf fixtures
mv "$work/fixtures" fixtures
