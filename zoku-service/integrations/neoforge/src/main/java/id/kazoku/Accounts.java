package id.kazoku;

import com.google.gson.Gson;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.nio.file.attribute.PosixFilePermissions;
import java.security.*;
import java.time.Instant;
import java.util.*;
import org.bouncycastle.crypto.generators.Argon2BytesGenerator;
import org.bouncycastle.crypto.params.Argon2Parameters;

/** Password dan perangkat pemain. Hanya proses server Minecraft yang menulis folder ini. */
final class Accounts {
    static final int MIN_PASSWORD = 8, MAX_PASSWORD = 128;
    private static final int MAX_FAILURES = 5, LOCK_SECONDS = 300, MAX_DEVICES = 8;
    private static final Gson JSON = new Gson();
    private static final SecureRandom RANDOM = new SecureRandom();
    private final Path root;

    /** temporary: password dipasang admin dan harus diganti pemain. */
    record Entry(String player, String uuid, String salt, String hash, boolean temporary,
                 int failures, long retryAt, List<String> devices, long firstSeen, long lastSeen) {}

    enum Result { OK, WRONG, LOCKED }

    static final class WrongName extends IOException {
        final String registered;
        WrongName(String registered) {
            super("Penulisan nama berbeda");
            this.registered = registered;
        }
    }

    Accounts(Path root) throws IOException {
        boolean posix = root.getFileSystem().supportedFileAttributeViews().contains("posix");
        this.root = posix
            ? Files.createDirectories(root, PosixFilePermissions.asFileAttribute(PosixFilePermissions.fromString("rwx------")))
            : Files.createDirectories(root);
    }

    static boolean validName(String player) { return player.matches("[A-Za-z0-9_]{3,16}"); }

    static boolean validPassword(String password) {
        return password.codePointCount(0, password.length()) >= MIN_PASSWORD && password.length() <= MAX_PASSWORD;
    }

    private Path file(String player) {
        if (!validName(player)) throw new IllegalArgumentException("Nama tidak valid");
        return root.resolve(player.toLowerCase(Locale.ROOT) + ".json");
    }

    private Entry read(Path file) throws IOException {
        try {
            var entry = JSON.fromJson(Files.readString(file), Entry.class);
            if (entry == null || entry.player == null || entry.devices == null
                || Base64.getDecoder().decode(entry.salt).length != 16
                || Base64.getDecoder().decode(entry.hash).length != 32) throw new IOException("Data akun rusak");
            return entry;
        } catch (RuntimeException e) {
            throw new IOException("Data akun rusak: " + file.getFileName());
        }
    }

    /** null bila nama belum terdaftar. */
    synchronized Entry find(String player) throws IOException {
        Path file = file(player);
        if (Files.notExists(file)) return null;
        var entry = read(file);
        if (!entry.player.equals(player)) throw new WrongName(entry.player);
        return entry;
    }

    private void save(Entry entry) throws IOException {
        Path temp = Files.createTempFile(root, "login-", ".tmp");
        try {
            Files.writeString(temp, JSON.toJson(entry), StandardOpenOption.SYNC, StandardOpenOption.WRITE);
            Files.move(temp, file(entry.player), StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
        } finally {
            Files.deleteIfExists(temp);
        }
    }

    /** Parameter yang sama dipakai ZokuService saat admin mengganti password. */
    static byte[] derive(String password, byte[] salt) {
        var generator = new Argon2BytesGenerator();
        generator.init(new Argon2Parameters.Builder(Argon2Parameters.ARGON2_id)
            .withSalt(salt).withMemoryAsKB(19 * 1024).withIterations(2).withParallelism(1).build());
        byte[] out = new byte[32];
        generator.generateBytes(password.getBytes(StandardCharsets.UTF_8), out);
        return out;
    }

    private static String digest(String token) {
        try {
            return Base64.getEncoder().encodeToString(
                MessageDigest.getInstance("SHA-256").digest(token.getBytes(StandardCharsets.UTF_8)));
        } catch (NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }

    /** Membuat password pertama, atau mengganti password sementara dari admin. */
    synchronized void setPassword(String player, String password) throws IOException {
        if (!validPassword(password)) throw new IllegalArgumentException("Panjang password tidak sesuai");
        var old = find(player);
        if (old != null && !old.temporary) throw new IOException("Nama sudah terdaftar");
        byte[] salt = new byte[16];
        RANDOM.nextBytes(salt);
        long now = Instant.now().getEpochSecond();
        var encoder = Base64.getEncoder();
        save(new Entry(player, old == null ? "" : old.uuid, encoder.encodeToString(salt),
            encoder.encodeToString(derive(password, salt)), false, 0, 0, List.of(),
            old == null ? now : old.firstSeen, now));
    }

    synchronized Result login(String player, String password) throws IOException {
        var e = find(player);
        long now = Instant.now().getEpochSecond();
        if (e == null) return Result.WRONG;
        if (e.retryAt > now) return Result.LOCKED;
        var decoder = Base64.getDecoder();
        if (password.length() > MAX_PASSWORD
            || !MessageDigest.isEqual(decoder.decode(e.hash), derive(password, decoder.decode(e.salt)))) {
            int count = e.failures + 1;
            boolean lock = count >= MAX_FAILURES;
            save(new Entry(player, e.uuid, e.salt, e.hash, e.temporary, lock ? 0 : count,
                lock ? now + LOCK_SECONDS : 0, e.devices, e.firstSeen, e.lastSeen));
            return lock ? Result.LOCKED : Result.WRONG;
        }
        if (e.failures > 0) save(new Entry(player, e.uuid, e.salt, e.hash, e.temporary, 0, 0,
            e.devices, e.firstSeen, e.lastSeen));
        return Result.OK;
    }

    /** Token yang disimpan perangkat pemain; server hanya menyimpan digest-nya. */
    synchronized String trustDevice(String player) throws IOException {
        var e = Objects.requireNonNull(find(player));
        byte[] random = new byte[32];
        RANDOM.nextBytes(random);
        String token = Base64.getUrlEncoder().withoutPadding().encodeToString(random);
        var devices = new ArrayList<>(e.devices);
        devices.add(digest(token));
        while (devices.size() > MAX_DEVICES) devices.removeFirst();
        save(new Entry(player, e.uuid, e.salt, e.hash, e.temporary, e.failures, e.retryAt,
            devices, e.firstSeen, e.lastSeen));
        return token;
    }

    synchronized boolean trusted(String player, String token) throws IOException {
        var e = find(player);
        return e != null && !e.temporary && e.devices.contains(digest(token));
    }

    synchronized void seen(String player, String uuid) throws IOException {
        var e = find(player);
        if (e != null) save(new Entry(player, uuid, e.salt, e.hash, e.temporary, e.failures, e.retryAt,
            e.devices, e.firstSeen, Instant.now().getEpochSecond()));
    }

    /** Password sementara dari Panel. Semua perangkat lama harus masuk lagi. false bila nama tidak terdaftar. */
    synchronized boolean reset(String player, String salt, String hash) throws IOException {
        if (Base64.getDecoder().decode(salt).length != 16 || Base64.getDecoder().decode(hash).length != 32)
            throw new IllegalArgumentException("Data reset tidak valid");
        var e = find(player);
        if (e == null) return false;
        save(new Entry(player, e.uuid, salt, hash, true, 0, 0, List.of(), e.firstSeen, e.lastSeen));
        return true;
    }

    synchronized List<Entry> all() throws IOException {
        var list = new ArrayList<Entry>();
        try (var files = Files.newDirectoryStream(root, "*.json")) {
            for (Path file : files) {
                // Satu berkas rusak tidak boleh menyembunyikan pemain lain.
                try { list.add(read(file)); } catch (IOException ignored) {}
            }
        }
        return list;
    }
}
