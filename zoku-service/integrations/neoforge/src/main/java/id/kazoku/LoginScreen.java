package id.kazoku;

import java.util.function.Consumer;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.components.*;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.*;
import net.minecraft.util.FormattedCharSequence;
import org.lwjgl.glfw.GLFW;

/** Layar password sebelum masuk dunia. */
final class LoginScreen extends Screen {
    private static final int WIDTH = 220;
    private final Screen connecting;
    private final Payloads.Challenge challenge;
    private final boolean serverChanged;
    private final Consumer<String> submit;
    private final Runnable cancel;
    private EditBox password, repeat;
    private Button enter;
    private String problem;

    LoginScreen(Screen connecting, Payloads.Challenge challenge, boolean serverChanged, Consumer<String> submit, Runnable cancel) {
        super(Component.literal(switch (challenge.step()) {
            case REGISTER -> "Buat password";
            case CHANGE -> "Ganti password";
            default -> "Masuk ke server";
        }));
        this.connecting = connecting;
        this.challenge = challenge;
        this.serverChanged = serverChanged;
        this.submit = submit;
        this.cancel = cancel;
        problem = challenge.message();
    }

    private boolean creating() { return challenge.step() != Payloads.Step.LOGIN; }

    private EditBox field(int y, String hint, EditBox old) {
        var box = new EditBox(font, (width - WIDTH) / 2, y, WIDTH, 20, Component.literal(hint));
        box.setMaxLength(Accounts.MAX_PASSWORD);
        box.setFormatter((text, start) -> FormattedCharSequence.forward("*".repeat(text.length()), Style.EMPTY));
        if (old != null) box.setValue(old.getValue());
        return addRenderableWidget(box);
    }

    private int top() { return Math.max(56, height / 2 - 30); }

    @Override protected void init() {
        int y = top();
        password = field(y, "Password", password);
        if (creating()) repeat = field(y + 40, "Ulangi password", repeat);
        int buttons = y + (creating() ? 72 : 32);
        enter = addRenderableWidget(Button.builder(Component.literal(creating() ? "Simpan dan masuk" : "Masuk"), b -> send())
            .bounds((width - WIDTH) / 2, buttons, 108, 20).build());
        addRenderableWidget(Button.builder(Component.literal("Batal"), b -> cancel.run())
            .bounds((width - WIDTH) / 2 + 112, buttons, 108, 20).build());
        setInitialFocus(password);
    }

    private void send() {
        String value = password.getValue();
        if (creating() && !Accounts.validPassword(value)) problem = "Password minimal " + Accounts.MIN_PASSWORD + " karakter.";
        else if (creating() && !value.equals(repeat.getValue())) problem = "Kedua password berbeda.";
        else if (!value.isEmpty() && enter.active) {
            problem = "";
            enter.active = false;
            submit.accept(value);
        }
    }

    @Override public boolean keyPressed(int key, int scan, int modifiers) {
        if ((key == GLFW.GLFW_KEY_ENTER || key == GLFW.GLFW_KEY_KP_ENTER) && getFocused() instanceof EditBox) {
            if (creating() && getFocused() == password) setFocused(repeat);
            else send();
            return true;
        }
        return super.keyPressed(key, scan, modifiers);
    }

    // Layar "menghubungkan" yang menjaga koneksi tetap hidup dan menampilkan pemutusan.
    @Override public void tick() { if (connecting != null) connecting.tick(); }
    @Override public boolean shouldCloseOnEsc() { return false; }

    @Override public void render(GuiGraphics graphics, int mouseX, int mouseY, float partial) {
        super.render(graphics, mouseX, mouseY, partial);
        int y = top(), middle = width / 2, left = (width - WIDTH) / 2;
        graphics.drawCenteredString(font, title, middle, y - 50, 0xFFFFFF);
        graphics.drawCenteredString(font, switch (challenge.step()) {
            case REGISTER -> "Nama ini baru. Password menjaga nama Anda dari orang lain.";
            case CHANGE -> "Password lama tidak berlaku lagi.";
            default -> "Perangkat ini belum dikenal server.";
        }, middle, y - 36, 0xBBBBBB);
        graphics.drawString(font, "Password", left, y - 11, 0xDDDDDD);
        if (creating()) graphics.drawString(font, "Ulangi password", left, y + 29, 0xDDDDDD);
        int below = y + (creating() ? 100 : 60);
        if (serverChanged) below = lines(graphics, "Kunci server berbeda dari sebelumnya. Lanjutkan hanya bila admin memang memasang ulang server.", below, 0xFFAA33);
        if (!problem.isEmpty()) lines(graphics, problem, below, 0xFF7777);
        else if (!enter.active) lines(graphics, "Memeriksa…", below, 0xBBBBBB);
    }

    private int lines(GuiGraphics graphics, String text, int y, int color) {
        for (var line : font.split(Component.literal(text), 300)) {
            graphics.drawCenteredString(font, line, width / 2, y, color);
            y += 11;
        }
        return y + 4;
    }
}
