package id.kazoku;

import com.sun.net.httpserver.HttpExchange;
import com.sun.net.httpserver.HttpServer;
import java.io.*;
import java.net.*;
import java.nio.file.Path;
import java.util.*;
import java.util.concurrent.*;

/** Lab endpoint. Only a local TLS proxy may forward the login request. */
final class LoginGate implements AutoCloseable {
    private final Accounts accounts = new Accounts(Path.of("kazoku-login"));
    private final Map<UUID, Pending> waiting = new ConcurrentHashMap<>();
    private final HttpServer server;
    private record Pending(String name, CompletableFuture<Boolean> result) {}

    LoginGate() throws IOException {
        server = HttpServer.create(new InetSocketAddress("127.0.0.1", 18763), 16);
        server.createContext("/login", this::login);
        server.start();
    }

    CompletableFuture<Boolean> begin(UUID nonce, String player) {
        var result = new CompletableFuture<Boolean>();
        waiting.put(nonce, new Pending(player, result));
        return result.completeOnTimeout(false, 90, TimeUnit.SECONDS)
            .whenComplete((ok, error) -> waiting.remove(nonce));
    }

    private void login(HttpExchange exchange) throws IOException {
        try (exchange) {
            boolean ok = false;
            if ("POST".equals(exchange.getRequestMethod()) &&
                "application/octet-stream".equals(exchange.getRequestHeaders().getFirst("Content-Type"))) {
                try {
                    byte[] body = exchange.getRequestBody().readNBytes(1025);
                    if (body.length <= 1024) ok = consume(body);
                } catch (RuntimeException | IOException ignored) {
                    // Never expose file contents, credentials or parsing exceptions.
                }
            }
            exchange.sendResponseHeaders(ok ? 204 : 403, -1);
        }
    }

    private boolean consume(byte[] body) throws IOException {
        var input = new DataInputStream(new ByteArrayInputStream(body));
        var pending = waiting.remove(UUID.fromString(input.readUTF()));
        if (pending == null) return false;
        boolean ok = false;
        try {
            char[] invite = input.readUTF().toCharArray();
            char[] password = input.readUTF().toCharArray();
            try {
                ok = input.available() == 0 && !pending.result.isDone()
                    && accounts.authenticate(pending.name, invite, password);
            } finally {
                Arrays.fill(invite, '\0');
                Arrays.fill(password, '\0');
            }
        } finally {
            Arrays.fill(body, (byte) 0);
            pending.result.complete(ok);
        }
        return ok;
    }

    public void close() {
        server.stop(0);
        waiting.values().forEach(p -> p.result.complete(false));
    }
}
