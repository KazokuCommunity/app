package id.kazoku;

import java.io.*;
import java.nio.file.*;
import java.security.*;
import java.security.spec.*;
import java.util.Base64;
import javax.crypto.*;
import javax.crypto.spec.*;

/**
 * Amplop terenkripsi untuk password. Server offline tidak mengenkripsi koneksi Minecraft,
 * jadi password dan token perangkat dibungkus dengan X25519 dan AES-GCM.
 * Setiap jawaban memakai kunci klien baru, sehingga satu kunci hanya dipakai sekali tiap arah.
 */
final class Handshake {
    static final int TO_SERVER = 1, TO_CLIENT = 2;
    private Handshake() {}

    static KeyPair generate() throws GeneralSecurityException {
        return KeyPairGenerator.getInstance("X25519").generateKeyPair();
    }

    private static byte[] agree(PrivateKey own, byte[] other) throws GeneralSecurityException {
        var agreement = KeyAgreement.getInstance("X25519");
        agreement.init(own);
        agreement.doPhase(KeyFactory.getInstance("X25519").generatePublic(new X509EncodedKeySpec(other)), true);
        return agreement.generateSecret();
    }

    private static SecretKey derive(byte[] withStatic, byte[] withFresh, byte[] client, byte[] server, byte[] fresh)
            throws GeneralSecurityException {
        var mac = Mac.getInstance("HmacSHA256");
        mac.init(new SecretKeySpec("zokuLoginSystem v1".getBytes(java.nio.charset.StandardCharsets.US_ASCII), "HmacSHA256"));
        for (byte[] part : new byte[][] {withStatic, withFresh, client, server, fresh}) mac.update(part);
        return new SecretKeySpec(mac.doFinal(), "AES");
    }

    static SecretKey clientKey(KeyPair client, byte[] server, byte[] fresh) throws GeneralSecurityException {
        return derive(agree(client.getPrivate(), server), agree(client.getPrivate(), fresh),
            client.getPublic().getEncoded(), server, fresh);
    }

    static SecretKey serverKey(KeyPair server, KeyPair fresh, byte[] client) throws GeneralSecurityException {
        return derive(agree(server.getPrivate(), client), agree(fresh.getPrivate(), client),
            client, server.getPublic().getEncoded(), fresh.getPublic().getEncoded());
    }

    private static byte[] crypt(int mode, SecretKey key, int direction, byte[] data) throws GeneralSecurityException {
        byte[] nonce = new byte[12];
        nonce[11] = (byte) direction;
        var cipher = Cipher.getInstance("AES/GCM/NoPadding");
        cipher.init(mode, key, new GCMParameterSpec(128, nonce));
        return cipher.doFinal(data);
    }

    static byte[] seal(SecretKey key, int direction, byte[] data) throws GeneralSecurityException {
        return crypt(Cipher.ENCRYPT_MODE, key, direction, data);
    }

    static byte[] open(SecretKey key, int direction, byte[] data) throws GeneralSecurityException {
        return crypt(Cipher.DECRYPT_MODE, key, direction, data);
    }

    /** Kunci tetap server; dibuat sekali agar klien bisa mengenali server yang sama. */
    static KeyPair serverIdentity(Path file) throws IOException, GeneralSecurityException {
        if (Files.notExists(file)) {
            var pair = generate();
            var encoder = Base64.getEncoder();
            Path temp = Files.createTempFile(file.getParent(), "kunci-", ".tmp");
            Files.writeString(temp, encoder.encodeToString(pair.getPrivate().getEncoded()) + "\n"
                + encoder.encodeToString(pair.getPublic().getEncoded()) + "\n");
            Files.move(temp, file, StandardCopyOption.ATOMIC_MOVE);
            return pair;
        }
        var lines = Files.readAllLines(file);
        if (lines.size() < 2) throw new IOException("Kunci server rusak: " + file);
        var factory = KeyFactory.getInstance("X25519");
        return new KeyPair(
            factory.generatePublic(new X509EncodedKeySpec(Base64.getDecoder().decode(lines.get(1)))),
            factory.generatePrivate(new PKCS8EncodedKeySpec(Base64.getDecoder().decode(lines.get(0)))));
    }
}
