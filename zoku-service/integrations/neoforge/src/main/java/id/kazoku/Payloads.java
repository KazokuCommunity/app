package id.kazoku;

import net.minecraft.network.FriendlyByteBuf;
import net.minecraft.network.codec.StreamCodec;
import net.minecraft.network.protocol.common.custom.CustomPacketPayload;
import net.minecraft.resources.ResourceLocation;

/** Paket yang dipertukarkan sebelum pemain masuk dunia. */
final class Payloads {
    /** HELLO dijawab otomatis dengan token perangkat; lainnya membuka layar password. */
    enum Step { HELLO, REGISTER, LOGIN, CHANGE }
    private static final int KEY = 64, SEALED = 1024, TEXT = 256;
    private Payloads() {}

    private static <T extends CustomPacketPayload> CustomPacketPayload.Type<T> type(String name) {
        return new CustomPacketPayload.Type<>(ResourceLocation.fromNamespaceAndPath("zokuloginsystem", name));
    }

    record Challenge(Step step, byte[] server, byte[] fresh, String message) implements CustomPacketPayload {
        static final Type<Challenge> TYPE = Payloads.type("challenge");
        static final StreamCodec<FriendlyByteBuf, Challenge> CODEC = StreamCodec.of(
            (buf, value) -> buf.writeEnum(value.step).writeByteArray(value.server).writeByteArray(value.fresh).writeUtf(value.message, TEXT),
            buf -> new Challenge(buf.readEnum(Step.class), buf.readByteArray(KEY), buf.readByteArray(KEY), buf.readUtf(TEXT)));
        public Type<Challenge> type() { return TYPE; }
    }

    record Answer(byte[] client, byte[] sealed) implements CustomPacketPayload {
        static final Type<Answer> TYPE = Payloads.type("answer");
        static final StreamCodec<FriendlyByteBuf, Answer> CODEC = StreamCodec.of(
            (buf, value) -> buf.writeByteArray(value.client).writeByteArray(value.sealed),
            buf -> new Answer(buf.readByteArray(KEY), buf.readByteArray(SEALED)));
        public Type<Answer> type() { return TYPE; }
    }

    /** Password diterima; berisi token agar perangkat ini tidak ditanya lagi. */
    record Welcome(byte[] sealed) implements CustomPacketPayload {
        static final Type<Welcome> TYPE = Payloads.type("welcome");
        static final StreamCodec<FriendlyByteBuf, Welcome> CODEC = StreamCodec.of(
            (buf, value) -> buf.writeByteArray(value.sealed), buf -> new Welcome(buf.readByteArray(SEALED)));
        public Type<Welcome> type() { return TYPE; }
    }
}
