#!/bin/sh
# Jalankan dari akar repo dengan JDK 21 dan Rust di PATH.
set -eu
lab=$(mktemp -d)
trap 'rm -rf "$lab"' EXIT
base="$lab/versions/1.21.1"
loader="$lab/versions/neoforge-21.1.268"
probe_lib="$lab/libraries/org/example/probe/1"
mkdir -p "$base" "$loader" "$lab/assets/indexes" "$probe_lib"
echo '{}' > "$lab/assets/indexes/lab.json"
cat > "$base/1.21.1.json" <<'JSON'
{"id":"1.21.1","assetIndex":{"id":"lab"},"libraries":[],"arguments":{"jvm":["-cp","${classpath}"],"game":["${auth_player_name}","${auth_uuid}","${game_directory}"]}}
JSON
cat > "$loader/neoforge-21.1.268.json" <<'JSON'
{"id":"neoforge-21.1.268","inheritsFrom":"1.21.1","libraries":[{"name":"org.example:probe:1"}],"mainClass":"Probe","arguments":{"game":["--lab"]}}
JSON
cat > "$lab/Probe.java" <<'JAVA'
import java.nio.file.*;
class Probe {
    public static void main(String[] args) throws Exception {
        if (!args[0].equals("Steve") || !args[1].equals("5627dd98e6be3c21b8a8e92344183641")
            || !Files.isSameFile(Path.of(args[2]), Path.of(".")) || !args[3].equals("--lab")
            || System.getenv("DATABASE_URL") != null || System.getProperty("kazoku.login") == null
            || !"${apa adanya}".equals(System.getProperty("zoku.uji"))
            || System.getProperty("java.class.path").contains("1.21.1.jar"))
            throw new AssertionError();
        Files.writeString(Path.of("result"), args[0]);
    }
}
JAVA
javac "$lab/Probe.java"
jar cf "$base/1.21.1.jar" -C "$lab" Probe.class
jar cf "$probe_lib/probe-1.jar" -C "$lab" Probe.class
(cd zoku-launcher && DATABASE_URL=fixture ZOKU_MINECRAFT_HOME="$lab" cargo test --locked minecraft::process_probe -- --ignored --exact)
