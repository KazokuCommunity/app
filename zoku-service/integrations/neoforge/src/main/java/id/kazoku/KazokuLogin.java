package id.kazoku;

import java.io.IOException;
import java.util.UUID;
import java.util.function.Consumer;
import net.minecraft.network.chat.Component;
import net.minecraft.network.codec.StreamCodec;
import net.minecraft.network.FriendlyByteBuf;
import net.minecraft.network.protocol.common.custom.CustomPacketPayload;
import net.minecraft.resources.ResourceLocation;
import net.minecraft.server.network.ConfigurationTask;
import net.minecraft.server.network.ServerConfigurationPacketListenerImpl;
import net.neoforged.bus.api.IEventBus;
import net.neoforged.fml.common.Mod;
import net.neoforged.neoforge.common.NeoForge;
import net.neoforged.neoforge.event.server.*;
import net.neoforged.neoforge.network.configuration.ICustomConfigurationTask;
import net.neoforged.neoforge.network.event.*;

@Mod("kazokulogin")
public final class KazokuLogin {
    private static final ResourceLocation ID = ResourceLocation.fromNamespaceAndPath("kazokulogin", "authenticate");
    private static final ConfigurationTask.Type TASK = new ConfigurationTask.Type(ID);
    private volatile LoginGate gate;
    private net.minecraft.server.MinecraftServer server;

    record Challenge(UUID nonce) implements CustomPacketPayload {
        static final Type<Challenge> TYPE = new Type<>(ID);
        static final StreamCodec<FriendlyByteBuf, Challenge> CODEC = StreamCodec.of(
            (buf, value) -> buf.writeUUID(value.nonce), buf -> new Challenge(buf.readUUID()));
        public Type<Challenge> type() { return TYPE; }
    }

    public KazokuLogin(IEventBus bus) {
        bus.addListener((RegisterPayloadHandlersEvent event) ->
            event.registrar("1").configurationToClient(Challenge.TYPE, Challenge.CODEC,
                (challenge, context) -> LoginPrompt.open(challenge.nonce())));
        bus.addListener(this::configure);
        NeoForge.EVENT_BUS.addListener((ServerStartingEvent event) -> {
            if (!event.getServer().isDedicatedServer()) return;
            server = event.getServer();
            try { gate = new LoginGate(); }
            catch (IOException e) { throw new IllegalStateException("Login Kazoku gagal dimulai", e); }
        });
        NeoForge.EVENT_BUS.addListener((ServerStoppingEvent event) -> {
            if (gate != null) gate.close();
            gate = null;
            server = null;
        });
    }

    private void configure(RegisterConfigurationTasksEvent event) {
        var listener = (ServerConfigurationPacketListenerImpl) event.getListener();
        if (listener.getConnection().isMemoryConnection()) return;
        event.register(new ICustomConfigurationTask() {
            public ConfigurationTask.Type type() { return TASK; }
            public void run(Consumer<CustomPacketPayload> send) {
                LoginGate active = gate;
                var denied = Component.literal("Login Kazoku gagal atau kedaluwarsa.");
                if (active == null || !listener.hasChannel(Challenge.TYPE)) {
                    listener.disconnect(denied);
                    return;
                }
                UUID nonce = UUID.randomUUID();
                active.begin(nonce, listener.getOwner().getName()).thenAccept(ok ->
                    listener.getMainThreadEventLoop().execute(() -> {
                        if (!listener.getConnection().isConnected()) return;
                        if (ok && gate == active) {
                            listener.finishCurrentTask(TASK);
                        }
                        else listener.disconnect(denied);
                    }));
                send.accept(new Challenge(nonce));
            }
        });
    }
}
