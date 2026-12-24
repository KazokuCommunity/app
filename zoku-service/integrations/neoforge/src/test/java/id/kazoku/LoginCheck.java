package id.kazoku;

import com.sun.net.httpserver.HttpServer;
import java.net.InetSocketAddress;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;
import java.util.concurrent.atomic.AtomicReference;

public final class LoginCheck {
    static void check(boolean result, String what) {
        if (!result) throw new AssertionError(what);
    }
    interface Risky { void run() throws Exception; }
    static void fails(String what, Risky action) throws Exception {
        try { action.run(); } catch (Exception expected) { return; }
        throw new AssertionError(what);
    }

    static void accounts(Path dir) throws Exception {
        var accounts = new Accounts(dir);
        check(accounts.find("Sakura") == null, "nama baru");
        fails("password pendek", () -> accounts.setPassword("Sakura", "tujuh77"));
        accounts.setPassword("Sakura", "rahasia-uji");
        check(!Files.readString(dir.resolve("sakura.json")).contains("rahasia-uji"), "password polos tersimpan");
        fails("nama terdaftar diambil alih", () -> accounts.setPassword("Sakura", "password-lain"));
        var restart = new Accounts(dir);
        check(restart.login("Sakura", "rahasia-uji") == Accounts.Result.OK, "login setelah server menyala ulang");
        try {
            restart.find("sakura");
            throw new AssertionError("kapitalisasi berbeda diterima");
        } catch (Accounts.WrongName e) { check(e.registered.equals("Sakura"), "nama asli"); }

        String token = restart.trustDevice("Sakura");
        check(restart.trusted("Sakura", token), "perangkat dikenal");
        check(!restart.trusted("Sakura", token + "x"), "token palsu");
        check(!restart.trusted("Hanami", token), "token milik nama lain");
        check(!Files.readString(dir.resolve("sakura.json")).contains(token), "token polos tersimpan");
        for (int i = 0; i < 8; i++) restart.trustDevice("Sakura");
        check(!restart.trusted("Sakura", token), "perangkat terlama dilepas");

        for (int i = 0; i < 4; i++) check(restart.login("Sakura", "salah-sekali") == Accounts.Result.WRONG, "salah " + i);
        check(restart.login("Sakura", "salah-sekali") == Accounts.Result.LOCKED, "kunci setelah lima kali");
        check(restart.login("Sakura", "rahasia-uji") == Accounts.Result.LOCKED, "tetap terkunci");

        String known = restart.trustDevice("Sakura");
        byte[] salt = new byte[16];
        var encoder = Base64.getEncoder();
        restart.reset("Sakura", encoder.encodeToString(salt), encoder.encodeToString(Accounts.derive("sementara1", salt)));
        check(!restart.reset("TidakAda", encoder.encodeToString(salt), encoder.encodeToString(new byte[32])), "reset nama asing");
        check(!restart.trusted("Sakura", known), "reset melepas perangkat");
        check(restart.login("Sakura", "rahasia-uji") == Accounts.Result.WRONG, "password lama mati");
        check(restart.login("Sakura", "sementara1") == Accounts.Result.OK, "password sementara");
        check(restart.find("Sakura").temporary(), "wajib diganti");
        restart.setPassword("Sakura", "password-baru");
        check(!restart.find("Sakura").temporary() && restart.login("Sakura", "password-baru") == Accounts.Result.OK, "sudah diganti");
        fails("nama berbahaya", () -> restart.find("../server"));
        Files.writeString(dir.resolve("rusak.json"), "{");
        check(restart.all().size() == 1, "berkas rusak dilewati");
        fails("berkas rusak tidak dianggap nama baru", () -> restart.find("rusak"));
    }

    static void handshake(Path dir) throws Exception {
        var server = Handshake.serverIdentity(dir.resolve("kunci"));
        var again = Handshake.serverIdentity(dir.resolve("kunci"));
        check(Arrays.equals(server.getPublic().getEncoded(), again.getPublic().getEncoded()), "kunci server tetap");
        var fresh = Handshake.generate();
        var client = Handshake.generate();
        var ours = Handshake.clientKey(client, server.getPublic().getEncoded(), fresh.getPublic().getEncoded());
        var theirs = Handshake.serverKey(again, fresh, client.getPublic().getEncoded());
        byte[] secret = "rahasia-uji".getBytes(StandardCharsets.UTF_8);
        byte[] sealed = Handshake.seal(ours, Handshake.TO_SERVER, secret);
        check(!new String(sealed, StandardCharsets.ISO_8859_1).contains("rahasia"), "terenkripsi");
        check(Arrays.equals(Handshake.open(theirs, Handshake.TO_SERVER, sealed), secret), "bisa dibuka server");
        fails("arah tertukar", () -> Handshake.open(theirs, Handshake.TO_CLIENT, sealed));
        var other = Handshake.serverKey(again, Handshake.generate(), client.getPublic().getEncoded());
        fails("sesi lain", () -> Handshake.open(other, Handshake.TO_SERVER, sealed));
        sealed[0] ^= 1;
        fails("isi diubah", () -> Handshake.open(theirs, Handshake.TO_SERVER, sealed));
    }

    static void sync(Path dir) throws Exception {
        var accounts = new Accounts(dir.resolve("akun"));
        accounts.setPassword("Sakura", "rahasia-uji");
        var log = new ArrayList<String>();
        Path settings = dir.resolve("panel.properties");
        check(PanelSync.open(settings, accounts, log::add) == null && Files.exists(settings), "contoh setelan dibuat");
        Files.writeString(settings, "alamat=http://contoh.test\ntoken=abc\n");
        fails("http publik ditolak", () -> PanelSync.open(settings, accounts, log::add));

        byte[] salt = new byte[16];
        var encoder = Base64.getEncoder();
        String reset = "{\"data\":{\"resets\":[{\"id\":\"r1\",\"player\":\"Sakura\",\"salt\":\"" + encoder.encodeToString(salt)
            + "\",\"hash\":\"" + encoder.encodeToString(Accounts.derive("sementara1", salt)) + "\"}]}}";
        var bodies = Collections.synchronizedList(new ArrayList<String>());
        var auth = new AtomicReference<String>();
        var server = HttpServer.create(new InetSocketAddress("127.0.0.1", 0), 0);
        server.createContext("/api/v1/game/sync", exchange -> {
            auth.set(exchange.getRequestHeaders().getFirst("Authorization"));
            bodies.add(new String(exchange.getRequestBody().readAllBytes(), StandardCharsets.UTF_8));
            byte[] reply = (bodies.size() == 1 ? reset : "{\"data\":{\"resets\":[]}}").getBytes(StandardCharsets.UTF_8);
            exchange.sendResponseHeaders(200, reply.length);
            try (var out = exchange.getResponseBody()) { out.write(reply); }
        });
        server.start();
        Files.writeString(settings, "alamat=http://127.0.0.1:" + server.getAddress().getPort() + "/\ntoken=abc\n");
        var sync = PanelSync.open(settings, accounts, log::add);
        sync.run(List.of("Sakura"));
        server.stop(0);
        check("Bearer abc".equals(auth.get()), "token terkirim");
        check(bodies.size() == 2 && bodies.get(0).contains("\"online\":true") && bodies.get(1).contains("\"applied\":[\"r1\"]"), "reset dilaporkan: " + bodies);
        check(bodies.stream().noneMatch(body -> body.contains(accounts(accounts))), "hash password tidak dikirim");
        check(accounts.login("Sakura", "sementara1") == Accounts.Result.OK, "reset terpasang");
        sync.run(List.of());
        sync.run(List.of());
        check(log.stream().filter(line -> line.contains("belum tersambung")).count() == 1, "galat dicatat sekali: " + log);
    }
    private static String accounts(Accounts accounts) {
        try { return accounts.find("Sakura").hash(); } catch (Exception e) { throw new AssertionError(e); }
    }

    public static void main(String[] args) throws Exception {
        var root = Files.createTempDirectory("zoku-login-test");
        try {
            accounts(root.resolve("a"));
            handshake(Files.createDirectory(root.resolve("b")));
            sync(Files.createDirectory(root.resolve("c")));
            System.out.println("LoginCheck lolos");
        } finally {
            try (var files = Files.walk(root)) {
                files.sorted(Comparator.reverseOrder()).forEach(path -> path.toFile().delete());
            }
        }
    }
}
