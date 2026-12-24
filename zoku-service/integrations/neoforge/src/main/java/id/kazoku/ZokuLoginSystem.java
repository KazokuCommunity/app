package id.kazoku;

import net.minecraft.server.network.ServerConfigurationPacketListenerImpl;
import net.neoforged.bus.api.IEventBus;
import net.neoforged.fml.common.Mod;
import net.neoforged.neoforge.common.NeoForge;
import net.neoforged.neoforge.event.server.*;
import net.neoforged.neoforge.network.event.*;

@Mod("zokuloginsystem")
public final class ZokuLoginSystem {
    private volatile LoginServer login;

    public ZokuLoginSystem(IEventBus bus) {
        bus.addListener((RegisterPayloadHandlersEvent event) -> {
            // Opsional supaya modpack ini tetap bisa masuk server lain; server
            // Kazoku sendiri menolak klien tanpa mod dengan pesan yang jelas.
            var registrar = event.registrar("1").optional();
            registrar.configurationToClient(Payloads.Challenge.TYPE, Payloads.Challenge.CODEC,
                (challenge, context) -> ClientLogin.challenge(challenge, context));
            registrar.configurationToClient(Payloads.Welcome.TYPE, Payloads.Welcome.CODEC,
                (welcome, context) -> ClientLogin.welcome(welcome));
            registrar.configurationToServer(Payloads.Answer.TYPE, Payloads.Answer.CODEC, (answer, context) -> {
                var active = login;
                if (active != null) active.answer(answer, context);
            });
        });
        bus.addListener((RegisterConfigurationTasksEvent event) -> {
            var active = login;
            var listener = (ServerConfigurationPacketListenerImpl) event.getListener();
            if (active != null && !listener.getConnection().isMemoryConnection()) event.register(active.task(listener));
        });
        NeoForge.EVENT_BUS.addListener((ServerStartingEvent event) -> {
            if (!event.getServer().isDedicatedServer()) return;
            // Tanpa penjaga login, server tidak boleh menerima pemain.
            try { login = new LoginServer(event.getServer()); }
            catch (Exception e) { throw new IllegalStateException("zokuLoginSystem gagal dimulai: " + e.getMessage(), e); }
        });
        NeoForge.EVENT_BUS.addListener((ServerStoppingEvent event) -> {
            if (login != null) login.close();
            login = null;
        });
    }
}
