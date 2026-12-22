package id.kazoku;

import java.io.IOException;
import java.nio.file.Files;

public final class AccountsCheck {
    static void check(boolean result) {
        if (!result) throw new AssertionError();
    }
    public static void main(String[] args) throws Exception {
        var dir = Files.createTempDirectory("kazoku-login-test");
        var accounts = new Accounts(dir);
        char[] password = "test-only-game-secret".toCharArray();
        char[] wrong = "wrong-test-pass".toCharArray();
        char[] empty = new char[0];
        try {
            var code = accounts.reserve("Sakura", false);
            check(!accounts.authenticate("Sakura", empty, password));
            check(accounts.authenticate("Sakura", code.toCharArray(), password));
            check(!Files.readString(dir.resolve("sakura.json")).contains(new String(password)));
            var restart = new Accounts(dir);
            check(restart.authenticate("Sakura", empty, password));
            try {
                restart.authenticate("sakura", empty, password);
                throw new AssertionError("kapitalisasi berbeda diterima");
            } catch (IOException expected) {}
            for (int i = 0; i < 5; ++i) check(!restart.authenticate("Sakura", empty, wrong));
            check(!restart.authenticate("Sakura", empty, password));
            var reset = restart.reserve("Sakura", true);
            check(!restart.authenticate("Sakura", empty, password));
            check(restart.authenticate("Sakura", reset.toCharArray(), wrong));
            check(!restart.authenticate("Sakura", empty, password));
        } finally {
            Files.deleteIfExists(dir.resolve("sakura.json"));
            Files.delete(dir);
        }
    }
}
