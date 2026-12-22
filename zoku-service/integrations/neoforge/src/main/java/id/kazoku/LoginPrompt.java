package id.kazoku;

import java.io.*;
import java.net.URI;
import java.net.http.*;
import java.time.Duration;
import java.util.UUID;
import javax.swing.*;

final class LoginPrompt {
    static void open(UUID nonce) {
        // Only use the endpoint configured locally by the tester.
        URI url = URI.create(System.getProperty("kazoku.login", ""));
        if (!"https".equals(url.getScheme()) || url.getHost() == null) return;
        SwingUtilities.invokeLater(() -> {
            var invite = new JPasswordField();
            var password = new JPasswordField();
            Object[] fields = { "Server: " + url.getHost(), "Kode reservasi (pendaftaran saja)",
                invite, "Kata sandi game Kazoku (12–128 karakter)", password };
            if (JOptionPane.showConfirmDialog(null, fields, "Login game Kazoku",
                JOptionPane.OK_CANCEL_OPTION) != JOptionPane.OK_OPTION) return;
            try {
                var bytes = new ByteArrayOutputStream();
                var data = new DataOutputStream(bytes);
                data.writeUTF(nonce.toString());
                data.writeUTF(new String(invite.getPassword()));
                data.writeUTF(new String(password.getPassword()));
                var request = HttpRequest.newBuilder(url).timeout(Duration.ofSeconds(10))
                    .header("Content-Type", "application/octet-stream")
                    .POST(HttpRequest.BodyPublishers.ofByteArray(bytes.toByteArray())).build();
                HttpClient.newHttpClient().sendAsync(request, HttpResponse.BodyHandlers.discarding())
                    .exceptionally(error -> {
                        SwingUtilities.invokeLater(() -> JOptionPane.showMessageDialog(null, "Layanan login tidak terjangkau."));
                        return null;
                    });
            } catch (IOException e) {
                JOptionPane.showMessageDialog(null, "Periksa panjang masukan.");
            } finally {
                invite.setText("");
                password.setText("");
            }
        });
    }
}
