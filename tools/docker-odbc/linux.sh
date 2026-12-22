#!/bin/sh
# Runs the database tests of the engine on Linux through unixODBC against a PostgreSQL server inside one container.
#   linux.sh SRC REF
#     SRC  a copy of the tracked source files (`git archive HEAD | tar -x -C SRC`)
#     REF  a folder that holds `kicad/qa/data/dblib` (a copy of that folder, never the reference tree itself)
# Run 2026-11-24 (finish lane views): 22 `database::` tests pass, among them the 4 PostgreSQL cases and the data source name case.
# The image has the Rust toolchain, unixODBC and the PostgreSQL driver (`PostgreSQL Unicode`). The target folder is a
# Docker volume. The server runs in the same container as the tests, as the user `postgres`.
set -eu
SRC=${1:?the source copy}
REF=${2:?the reference copy}
HERE=$(cd "$(dirname "$0")" && pwd)
docker build -t falcon-linux-build:1 -f "$HERE/Dockerfile.linux" "$HERE"
docker run --rm --name falcon-linux-odbc --memory 12g -v "$SRC":/src -v "$REF":/ref:ro -v falcon-linux-target:/target -v falcon-linux-cargo:/cargo \
    -e CARGO_TARGET_DIR=/target -e CARGO_HOME=/cargo -e KELVIN_REF=/ref -e KELVIN_OFFLINE=1 -w /src falcon-linux-build:1 bash -c '
set -eu
service postgresql start
for i in $(seq 1 30); do su postgres -c pg_isready >/dev/null 2>&1 && break; sleep 1; done
su postgres -c "psql -c \"CREATE ROLE falcon LOGIN PASSWORD '"'"'Falcon-Test-1'"'"'\"" || true
su postgres -c "psql -c \"CREATE DATABASE falcon OWNER falcon\"" || true
printf "[falcon_pg]\nDriver = PostgreSQL Unicode\nServername = 127.0.0.1\nPort = 5432\nDatabase = falcon\n" > /tmp/odbc.ini
export ODBCINI=/tmp/odbc.ini FALCON_ODBC_DSN=falcon_pg FALCON_ODBC_DSN_LOGIN=falcon:Falcon-Test-1
export FALCON_ODBC_POSTGRES="Driver={PostgreSQL Unicode};Server=127.0.0.1;Port=5432;Database=falcon;Uid=falcon;Pwd=Falcon-Test-1;"
cargo test -p falcon-engine --lib database:: -- --test-threads=1'
