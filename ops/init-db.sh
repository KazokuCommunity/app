#!/bin/sh
set -eu
psql -v ON_ERROR_STOP=1 -U postgres -d kazoku -v app="$KAZOKU_PASSWORD" <<'SQL'
CREATE ROLE kazoku LOGIN PASSWORD :'app';
ALTER DATABASE kazoku OWNER TO kazoku;
REVOKE CONNECT ON DATABASE kazoku FROM PUBLIC;
SQL
