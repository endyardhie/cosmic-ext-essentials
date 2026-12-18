#!/bin/sh
set -eu
test "$#" -eq 1
release=$1
git rev-parse "refs/tags/$release^{commit}" >/dev/null
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
name="cosmic-ext-essentials-${release#v}"
mkdir -p "$stage/$name/.cargo" dist
git archive "refs/tags/$release" | tar -x -C "$stage/$name"
(
    cd "$stage/$name"
    cargo vendor --locked vendor > .cargo/config.toml
)
tar -C "$stage" -czf "dist/$name-source.tar.gz" "$name"
