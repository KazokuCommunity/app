#!/bin/sh
# Jalankan hanya dengan PostgreSQL pengembangan dan S3rver kosong di loopback.
set -eu
cd "$(dirname "$0")/../.."
(cd zoku-service/integrations/neoforge && sh gradlew jar accountsCheck)
(cd zoku-launcher && cargo test --locked)
sh ops/lab/java-probe.sh
F3_RUST_TEST=$(cd zoku-launcher && cargo test --locked --no-run --message-format=json | python3 -c '
import json,sys
bins = [x["executable"] for x in map(json.loads,sys.stdin) if x.get("executable") and x["profile"]["test"] and x["target"]["name"] == "zoku-launcher"]
if len(bins)!=1: raise SystemExit("Biner uji launcher tidak ditemukan")
print(bins[0])')
. ./ops/.env
export F2_TEST_DATABASE_URL="$DATABASE_URL" F3_RUST_TEST
(cd zoku-service && go vet ./... && go test -count=1 -v ./...)
