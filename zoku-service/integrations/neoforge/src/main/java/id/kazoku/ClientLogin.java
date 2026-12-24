package id.kazoku;

import com.google.gson.*;
import com.mojang.logging.LogUtils;
import java.io.IOException;
import java.net.InetSocketAddress;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.security.GeneralSecurityException;
import java.util.Base64;
import javax.crypto.SecretKey;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.Screen;
import net.neoforged.neoforge.network.handling.IPayloadContext;
import org.slf4j.Logger;

/** Sisi pemain: menjawab dengan token perangkat, atau membuka layar password. */
final class ClientLogin {
    private static final Logger LOG = LogUtils.getLogger();
    /** Tantangan yang belum dijawab, dan yang terakhir dijawab beserta kuncinya. */
    private static Payloads.Challenge pending, answered;
    private static SecretKey key;
    private static String server = "";
    private static Screen before;
    private ClientLogin() {}

    private static Path file() { return Minecraft.getInstance().gameDirectory.toPath().resolve("zoku-login/perangkat.json"); }

    private static JsonObject load() {
        try { return JsonParser.parseString(Files.readString(file())).getAsJsonObject(); }
        catch (IOException | RuntimeException e) { return new JsonObject(); }
    }

    private static JsonObject section(JsonObject data, String name) {
        if (!data.has(name)) data.add(name, new JsonObject());
        return data.getAsJsonObject(name);
    }

    /** Token terikat pada kunci server, jadi server tiruan tidak pernah menerimanya. */
    private static String tokenName(Payloads.Challenge challenge) {
        return Base64.getEncoder().encodeToString(challenge.server()) + "/" + Minecraft.getInstance().getUser().getName();
    }

    /** Alamat IP, bukan nama: Java bisa mengganti nama host dengan hasil pencarian balik. */
    private static String address(IPayloadContext context) {
        return context.connection().getRemoteAddress() instanceof InetSocketAddress remote && remote.getAddress() != null
            ? remote.getAddress().getHostAddress() + ":" + remote.getPort() : "";
    }

    static void challenge(Payloads.Challenge challenge, IPayloadContext context) {
        pending = challenge;
        var data = load();
        if (challenge.step() == Payloads.Step.HELLO) {
            var token = section(data, "token").get(tokenName(challenge));
            send(token == null ? "" : token.getAsString(), context);
            return;
        }
        var known = section(data, "server").get(address(context));
        boolean changed = known != null && !known.getAsString().equals(Base64.getEncoder().encodeToString(challenge.server()));
        server = address(context);
        var game = Minecraft.getInstance();
        if (!(game.screen instanceof LoginScreen)) before = game.screen;
        game.setScreen(new LoginScreen(before, challenge, changed, password -> send(password, context),
            () -> context.connection().disconnect(net.minecraft.network.chat.Component.literal("Login dibatalkan."))));
    }

    private static void send(String secret, IPayloadContext context) {
        var challenge = pending;
        if (challenge == null) return;
        pending = null;
        try {
            var pair = Handshake.generate();
            key = Handshake.clientKey(pair, challenge.server(), challenge.fresh());
            answered = challenge;
            context.reply(new Payloads.Answer(pair.getPublic().getEncoded(),
                Handshake.seal(key, Handshake.TO_SERVER, secret.getBytes(StandardCharsets.UTF_8))));
        } catch (GeneralSecurityException e) {
            context.connection().disconnect(net.minecraft.network.chat.Component.literal("Data login dari server tidak valid."));
        }
    }

    static void welcome(Payloads.Welcome welcome) {
        var game = Minecraft.getInstance();
        if (game.screen instanceof LoginScreen) game.setScreen(before);
        try {
            String token = new String(Handshake.open(key, Handshake.TO_CLIENT, welcome.sealed()), StandardCharsets.UTF_8);
            var data = load();
            section(data, "token").addProperty(tokenName(answered), token);
            section(data, "server").addProperty(server, Base64.getEncoder().encodeToString(answered.server()));
            Path file = file();
            Files.createDirectories(file.getParent());
            Path temp = Files.createTempFile(file.getParent(), "perangkat-", ".tmp");
            Files.writeString(temp, data.toString());
            Files.move(temp, file, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
        } catch (GeneralSecurityException | IOException | RuntimeException e) {
            // Pemain tetap masuk; password hanya akan diminta lagi lain kali.
            LOG.warn("Perangkat ini tidak bisa diingat", e);
        } finally {
            key = null;
            answered = null;
        }
    }
}
