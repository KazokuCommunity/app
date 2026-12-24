package id.kazoku;

import com.google.gson.*;
import java.io.*;
import java.net.URI;
import java.net.http.*;
import java.nio.file.*;
import java.time.Duration;
import java.util.*;
import java.util.function.Consumer;

/** Mengirim daftar pemain ke ZokuService dan menjemput password sementara dari Panel. */
final class PanelSync {
    private final Accounts accounts;
    private final URI endpoint;
    private final String token;
    private final Consumer<String> log;
    private final HttpClient http = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(10)).build();
    private final Set<String> applied = new LinkedHashSet<>();
    private String lastProblem = "";

    private PanelSync(Accounts accounts, URI endpoint, String token, Consumer<String> log) {
        this.accounts = accounts;
        this.endpoint = endpoint;
        this.token = token;
        this.log = log;
    }

    /** null bila sambungan ke Panel belum diisi. */
    static PanelSync open(Path settings, Accounts accounts, Consumer<String> log) throws IOException {
        if (Files.notExists(settings)) {
            Files.writeString(settings, """
                # Sambungan ke ZokuPanel. Buat token di Panel, menu Pemain, lalu nyalakan ulang server.
                # Contoh: alamat=https://api.zokuy.net
                alamat=
                token=
                """);
        }
        var fields = new Properties();
        try (var in = Files.newBufferedReader(settings)) { fields.load(in); }
        String address = fields.getProperty("alamat", "").trim(), token = fields.getProperty("token", "").trim();
        if (address.isEmpty() || token.isEmpty()) return null;
        URI base;
        try { base = URI.create(address.replaceAll("/+$", "")); }
        catch (IllegalArgumentException e) { throw new IOException("Alamat Panel tidak valid di " + settings); }
        boolean local = "http".equals(base.getScheme()) && "127.0.0.1".equals(base.getHost());
        if (base.getHost() == null || !("https".equals(base.getScheme()) || local))
            throw new IOException("Alamat Panel harus memakai https di " + settings);
        return new PanelSync(accounts, base.resolve("/api/v1/game/sync"), token, log);
    }

    private JsonObject snapshot(Collection<String> online) throws IOException {
        var players = new JsonArray();
        for (var entry : accounts.all()) {
            var item = new JsonObject();
            item.addProperty("name", entry.player());
            item.addProperty("uuid", entry.uuid());
            item.addProperty("temporary", entry.temporary());
            item.addProperty("devices", entry.devices().size());
            item.addProperty("first_seen", entry.firstSeen());
            item.addProperty("last_seen", entry.lastSeen());
            item.addProperty("online", online.contains(entry.player()));
            players.add(item);
        }
        var body = new JsonObject();
        body.add("players", players);
        var done = new JsonArray();
        applied.forEach(done::add);
        body.add("applied", done);
        return body;
    }

    /** Dipanggil berkala dari satu utas latar. */
    void run(Collection<String> online) {
        try {
            // Putaran kedua melaporkan reset yang baru saja dipasang.
            if (exchange(online)) exchange(online);
            if (!lastProblem.isEmpty()) log.accept("Sambungan ke ZokuPanel pulih.");
            lastProblem = "";
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        } catch (IOException | RuntimeException e) {
            String problem = e.getMessage() == null ? e.getClass().getSimpleName() : e.getMessage();
            if (!problem.equals(lastProblem)) log.accept("ZokuPanel belum tersambung: " + problem);
            lastProblem = problem;
        }
    }

    private boolean exchange(Collection<String> online) throws IOException, InterruptedException {
        var sent = List.copyOf(applied);
        var request = HttpRequest.newBuilder(endpoint).timeout(Duration.ofSeconds(20))
            .header("Authorization", "Bearer " + token).header("Content-Type", "application/json")
            .POST(HttpRequest.BodyPublishers.ofString(snapshot(online).toString())).build();
        var response = http.send(request, HttpResponse.BodyHandlers.ofString());
        if (response.statusCode() == 401) throw new IOException("token ditolak. Buat token baru di Panel.");
        if (response.statusCode() != 200) throw new IOException("HTTP " + response.statusCode());
        sent.forEach(applied::remove);
        boolean changed = false;
        for (var item : JsonParser.parseString(response.body()).getAsJsonObject().getAsJsonObject("data").getAsJsonArray("resets")) {
            var reset = item.getAsJsonObject();
            String player = reset.get("player").getAsString();
            try {
                boolean known = accounts.reset(player, reset.get("salt").getAsString(), reset.get("hash").getAsString());
                log.accept(known ? "Password " + player + " diganti dari ZokuPanel."
                    : "Reset password " + player + " dilewati: nama tidak terdaftar di server ini.");
            } catch (IOException | IllegalArgumentException e) {
                log.accept("Reset password " + player + " dilewati: " + e.getMessage());
            }
            changed |= applied.add(reset.get("id").getAsString());
        }
        return changed;
    }
}
