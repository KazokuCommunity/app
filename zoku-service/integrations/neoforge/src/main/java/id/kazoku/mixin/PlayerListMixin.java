package id.kazoku.mixin;

import com.mojang.authlib.GameProfile;
import java.net.SocketAddress;
import net.minecraft.network.chat.Component;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.players.PlayerList;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/**
 * Minecraft memutus pemain lama begitu ada yang masuk dengan nama sama, sebelum password
 * diperiksa. Di server offline itu berarti siapa pun bisa menendang pemain lain.
 */
@Mixin(PlayerList.class)
abstract class PlayerListMixin {
    @Shadow @Final private MinecraftServer server;

    @Inject(method = "canPlayerLogin", at = @At("HEAD"), cancellable = true)
    private void zoku$keepOnlinePlayer(SocketAddress address, GameProfile profile, CallbackInfoReturnable<Component> result) {
        if (server.isDedicatedServer() && ((PlayerList) (Object) this).getPlayer(profile.getId()) != null)
            result.setReturnValue(Component.literal("Nama ini sedang bermain di server. Jika itu Anda, tunggu setengah menit lalu coba lagi."));
    }
}
