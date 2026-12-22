package id.kazoku;

import com.google.gson.Gson;
import com.google.gson.JsonParser;
import java.io.IOException;
import java.nio.file.*;
import java.nio.file.attribute.PosixFilePermissions;
import java.security.*;
import java.time.Instant;
import java.util.*;
import org.bouncycastle.crypto.generators.Argon2BytesGenerator;
import org.bouncycastle.crypto.params.Argon2Parameters;

/** Local to one Linux game host. Only the server process may write these files. */
final class Accounts {
    private static final Gson JSON = new Gson();
    private static final SecureRandom RANDOM = new SecureRandom();
    private final Path root;

    record Entry(int schema, String player, boolean pending, String salt,
                 String hash, int failures, long retryAt) {}

    Accounts(Path root) throws IOException {
        // Windows tests supply an existing private temporary directory. Never
        // create a new account store without POSIX owner-only permissions.
        if (!root.getFileSystem().supportedFileAttributeViews().contains("posix")) {
            if (!Files.isDirectory(root, LinkOption.NOFOLLOW_LINKS)) {
                throw new IOException("Siapkan direktori akun privat sebelum menjalankan pengujian");
            }
            this.root = root;
            return;
        }
        this.root = Files.createDirectories(root, PosixFilePermissions.asFileAttribute(
            PosixFilePermissions.fromString("rwx------")));
    }

    private Path file(String player) {
        if (!player.matches("[A-Za-z0-9_]{3,16}")) throw new IllegalArgumentException();
        return root.resolve(player.toLowerCase(Locale.ROOT) + ".json");
    }

    private Entry load(String player) throws IOException {
        var fields = JsonParser.parseString(Files.readString(file(player))).getAsJsonObject();
        if (!fields.keySet().equals(Set.of("player", "schema", "salt", "hash", "failures", "pending", "retryAt"))
            || !fields.getAsJsonPrimitive("pending").isBoolean()) throw new IOException("Skema akun tidak valid");
        var entry = JSON.fromJson(fields, Entry.class);
        if (entry == null || entry.schema != 1 || !player.equals(entry.player)
            || entry.failures < 0 || entry.failures > 5 || entry.retryAt < 0
            || Base64.getDecoder().decode(entry.salt).length != 16
            || Base64.getDecoder().decode(entry.hash).length != 32) throw new IOException("Data akun tidak valid");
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

    private static byte[] derive(char[] password, byte[] salt) {
        var generator = new Argon2BytesGenerator();
        generator.init(new Argon2Parameters.Builder(Argon2Parameters.ARGON2_id)
            .withSalt(salt).withMemoryAsKB(19456).withIterations(2).withParallelism(1).build());
        byte[] out = new byte[32];
        generator.generateBytes(password, out);
        return out;
    }

    private Entry create(String name, boolean pending, char[] secret) {
        byte[] salt = new byte[16];
        RANDOM.nextBytes(salt);
        var encoder = Base64.getEncoder();
        return new Entry(1, name, pending, encoder.encodeToString(salt),
            encoder.encodeToString(derive(secret, salt)), 0, 0);
    }

    synchronized String reserve(String player, boolean reset) throws IOException {
        if (reset) load(player);
        else if (!Files.notExists(file(player))) throw new IOException("Nama sudah dipesan");
        byte[] random = new byte[18];
        RANDOM.nextBytes(random);
        String invite = Base64.getUrlEncoder().withoutPadding().encodeToString(random);
        save(create(player, true, invite.toCharArray()));
        return invite;
    }

    synchronized boolean authenticate(String name, char[] invite, char[] password) throws IOException {
        var entry = load(name);
        long now = Instant.now().getEpochSecond();
        if (entry.retryAt > now || password.length < 12 || password.length > 128) return false;
        var decoder = Base64.getDecoder();
        var actual = derive(entry.pending ? invite : password, decoder.decode(entry.salt));
        if (!MessageDigest.isEqual(decoder.decode(entry.hash), actual)) {
            int count = entry.failures >= 5 ? 1 : entry.failures + 1;
            save(new Entry(1, name, entry.pending, entry.salt, entry.hash, count, count == 5 ? now + 300 : 0));
            return false;
        }
        if (entry.pending) save(create(name, false, password));
        else if (entry.failures > 0) save(new Entry(1, name, false, entry.salt, entry.hash, 0, 0));
        return true;
    }

    public static void main(String[] args) throws IOException {
        if (args.length != 2 || !Set.of("reserve", "reset").contains(args[0]) || System.console() == null)
            throw new IllegalArgumentException("Gunakan terminal lokal: reserve|reset Nama");
        String invite = new Accounts(Path.of("kazoku-login")).reserve(args[1], args[0].equals("reset"));
        System.console().printf("Kode pendaftaran privat untuk %s: %s%n", args[1], invite);
    }
}
