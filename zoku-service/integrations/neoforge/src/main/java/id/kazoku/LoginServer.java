package id.kazoku;

import com.mojang.logging.LogUtils;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.security.*;
import java.util.*;
import java.util.concurrent.*;
import java.util.function.Consumer;
import javax.crypto.SecretKey;
import net.minecraft.network.Connection;
import net.minecraft.network.chat.Component;
import net.minecraft.network.protocol.common.custom.CustomPacketPayload;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.network.*;
import net.neoforged.neoforge.network.configuration.ICustomConfigurationTask;
import net.neoforged.neoforge.network.handling.IPayloadContext;
import org.slf4j.Logger;

/** Sisi server: menahan pemain di fase konfigurasi sampai password atau perangkatnya cocok. */
final class LoginServer implements AutoCloseable {
    static final ConfigurationTask.Type TASK = new ConfigurationTask.Type("zokuloginsystem:login");
    private static final Logger LOG = LogUtils.getLogger();
    private static final int TIMEOUT_SECONDS = 180, MAX_ANSWERS = 12;

    private final MinecraftServer server;
    private final Accounts accounts;
    private final KeyPair identity;
    private final Map<Connection, Session> sessions = new ConcurrentHashMap<>();
    // Argon2 memakai 19 MiB per hitungan, jadi password diperiksa satu per satu.
    private final ExecutorService passwords = Executors.newSingleThreadExecutor(daemon("zoku-password"));
    private final ScheduledExecutorService timer = Executors.newSingleThreadScheduledExecutor(daemon("zoku-panel"));

    private static final class Session {
        final ServerConfigurationPacketListenerImpl listener;
        final String name, uuid;
        Payloads.Step step = Payloads.Step.HELLO;
        KeyPair fresh;
        boolean waiting;
        int answers;
        ScheduledFuture<?> timeout;
        Session(ServerConfigurationPacketListenerImpl listener) {
            this.listener = listener;
            name = listener.getOwner().getName();
            uuid = listener.getOwner().getId().toString();
        }
    }

    private static ThreadFactory daemon(String name) {
        return task -> {
            var thread = new Thread(task, name);
            thread.setDaemon(true);
            return thread;
        };
    }

    LoginServer(MinecraftServer server) throws IOException, GeneralSecurityException {
        this.server = server;
        Path root = server.getServerDirectory().resolve("zoku-login");
        accounts = new Accounts(root.resolve("pemain"));
        identity = Handshake.serverIdentity(root.resolve("kunci-server"));
        var sync = PanelSync.open(root.resolve("panel.properties"), accounts, LOG::info);
        if (sync == null) LOG.info("ZokuPanel belum disambungkan. Isi {}", root.resolve("panel.properties"));
        else timer.scheduleWithFixedDelay(() -> sync.run(List.of(online())), 5, 30, TimeUnit.SECONDS);
    }

    private String[] online() {
        try { return server.submit(() -> server.getPlayerList().getPlayerNamesArray()).get(10, TimeUnit.SECONDS); }
        catch (Exception e) { return new String[0]; }
    }

    ICustomConfigurationTask task(ServerConfigurationPacketListenerImpl listener) {
        return new ICustomConfigurationTask() {
            public ConfigurationTask.Type type() { return TASK; }
            public void run(Consumer<CustomPacketPayload> send) { begin(listener, send); }
        };
    }

    private static Component text(String message) { return Component.literal(message); }

    /**
     * Penolakan di awal ditunda sebentar: bila koneksi langsung ditutup selagi klien masih
     * mengirim data, pemain hanya melihat "Disconnected" tanpa alasannya.
     */
    private void turnAway(ServerConfigurationPacketListenerImpl listener, String message) {
        timer.schedule(() -> server.execute(() -> listener.disconnect(text(message))), 1, TimeUnit.SECONDS);
    }

    private void begin(ServerConfigurationPacketListenerImpl listener, Consumer<CustomPacketPayload> send) {
        var session = new Session(listener);
        if (!Accounts.validName(session.name)) {
            turnAway(listener, "Nama harus 3-16 huruf, angka, atau garis bawah.");
            return;
        }
        if (!listener.hasChannel(Payloads.Challenge.TYPE)) {
            turnAway(listener, "Mod zokuLoginSystem belum terpasang. Pasang modpack Kazoku lewat ZokuLauncher.");
            return;
        }
        sessions.put(listener.getConnection(), session);
        session.timeout = timer.schedule(() -> server.execute(() -> {
            if (sessions.remove(listener.getConnection(), session)) listener.disconnect(text("Waktu login habis. Masuk lagi."));
        }), TIMEOUT_SECONDS, TimeUnit.SECONDS);
        challenge(session, Payloads.Step.HELLO, "", send);
    }

    private void challenge(Session session, Payloads.Step step, String message, Consumer<CustomPacketPayload> send) {
        try {
            session.fresh = Handshake.generate();
            session.step = step;
            session.waiting = true;
            send.accept(new Payloads.Challenge(step, identity.getPublic().getEncoded(),
                session.fresh.getPublic().getEncoded(), message));
        } catch (GeneralSecurityException e) {
            refuse(session, "Server gagal menyiapkan login.");
        }
    }

    private void refuse(Session session, String message) {
        if (sessions.remove(session.listener.getConnection(), session)) session.timeout.cancel(false);
        session.listener.disconnect(text(message));
    }

    void answer(Payloads.Answer answer, IPayloadContext context) {
        var session = sessions.get(context.connection());
        // Jawaban di luar giliran diabaikan; satu tantangan hanya boleh dijawab sekali.
        if (session == null || !session.waiting) return;
        session.waiting = false;
        if (++session.answers > MAX_ANSWERS) {
            refuse(session, "Terlalu banyak percobaan. Masuk lagi nanti.");
            return;
        }
        passwords.execute(() -> {
            Runnable next;
            try {
                var key = Handshake.serverKey(identity, session.fresh, answer.client());
                String secret = new String(Handshake.open(key, Handshake.TO_SERVER, answer.sealed()), StandardCharsets.UTF_8);
                next = decide(session, secret, key, context);
            } catch (Accounts.WrongName e) {
                next = () -> refuse(session, "Nama ini terdaftar dengan penulisan \"" + e.registered + "\".");
            } catch (GeneralSecurityException | IllegalArgumentException e) {
                next = () -> refuse(session, "Data login tidak valid.");
            } catch (IOException e) {
                LOG.error("Data login {} tidak bisa dibaca atau ditulis", session.name, e);
                next = () -> refuse(session, "Data login bermasalah. Hubungi admin.");
            }
            var action = next;
            server.execute(() -> { if (session.listener.getConnection().isConnected()) action.run(); else forget(context.connection()); });
        });
    }

    /** Berjalan di utas password; hasilnya dijalankan di utas utama server. */
    private Runnable decide(Session session, String secret, SecretKey key, IPayloadContext context)
            throws IOException, GeneralSecurityException {
        String name = session.name;
        switch (session.step) {
            case HELLO -> {
                var entry = accounts.find(name);
                if (entry == null) return ask(session, Payloads.Step.REGISTER, "", context);
                if (!secret.isEmpty() && accounts.trusted(name, secret)) {
                    accounts.seen(name, session.uuid);
                    return () -> finish(session, null, context);
                }
                return ask(session, Payloads.Step.LOGIN, "", context);
            }
            case LOGIN -> {
                switch (accounts.login(name, secret)) {
                    case WRONG -> { return ask(session, Payloads.Step.LOGIN, "Password salah.", context); }
                    case LOCKED -> { return () -> refuse(session, "Terlalu banyak password salah. Coba lagi 5 menit lagi."); }
                    case OK -> {
                        if (accounts.find(name).temporary())
                            return ask(session, Payloads.Step.CHANGE, "Admin memberi password sementara. Buat password baru.", context);
                    }
                }
            }
            case REGISTER, CHANGE -> {
                if (!Accounts.validPassword(secret))
                    return ask(session, session.step, "Password harus 8 sampai 128 karakter.", context);
                accounts.setPassword(name, secret);
                LOG.info("Password {} disimpan", name);
            }
        }
        accounts.seen(name, session.uuid);
        byte[] token = accounts.trustDevice(name).getBytes(StandardCharsets.UTF_8);
        var welcome = new Payloads.Welcome(Handshake.seal(key, Handshake.TO_CLIENT, token));
        return () -> finish(session, welcome, context);
    }

    private Runnable ask(Session session, Payloads.Step step, String message, IPayloadContext context) {
        return () -> challenge(session, step, message, context::reply);
    }

    private void finish(Session session, Payloads.Welcome welcome, IPayloadContext context) {
        if (!sessions.remove(context.connection(), session)) return;
        session.timeout.cancel(false);
        if (welcome != null) context.reply(welcome);
        context.finishCurrentTask(TASK);
    }

    private void forget(Connection connection) {
        var session = sessions.remove(connection);
        if (session != null) session.timeout.cancel(false);
    }

    @Override public void close() {
        timer.shutdownNow();
        passwords.shutdown();
        sessions.clear();
    }
}
