#!/bin/sh
# Baut Scart in einem alten Debian, damit die Datei auch auf aelteren Distributionen laeuft. Braucht Docker.
# Ergebnis: target/alt/release/scart
set -e
cd "$(dirname "$0")"
mkdir -p target/alt
docker run --rm --network "${NETZ:-bridge}" -v "$PWD:/scart:ro" -v "$PWD/target/alt:/ziel" -v "${CARGO_HOME:-$HOME/.cargo}/registry:/usr/local/cargo/registry" \
    -w /scart -e CARGO_TARGET_DIR=/ziel rust:bullseye cargo build --release --locked "$@"
