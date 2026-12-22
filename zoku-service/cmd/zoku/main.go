package main

import (
	"bytes"
	"context"
	"crypto/ed25519"
	"crypto/rand"
	"crypto/sha256"
	"encoding/base64"
	"encoding/json"
	"fmt"
	"github.com/KazokuCommunity/app/zoku-service/internal/release"
	"github.com/google/uuid"
	"github.com/spf13/cobra"
	"golang.org/x/oauth2"
	"io"
	"net/http"
	"os"
	"path/filepath"
	"time"
)

type object = map[string]any

var target, version, reason, notes, file, signature, key string
var lab bool

func session() string {
	dir, e := os.UserConfigDir()
	if e != nil {
		panic(e)
	}
	return filepath.Join(dir, "kazoku", "local.token")
}
func login(cmd *cobra.Command, args []string) error {
	token := ""
	if lab {
		token = release.Required("ZOKU_LAB_TOKEN")
	} else {
		ctx, cancel := context.WithTimeout(context.Background(), 10*time.Minute)
		defer cancel()
		const api = "http://127.0.0.1:8080/api/v1/auth"
		cfg := oauth2.Config{ClientID: "cli", Endpoint: oauth2.Endpoint{DeviceAuthURL: api + "/device", TokenURL: api + "/token", AuthStyle: oauth2.AuthStyleInParams}}
		d, e := cfg.DeviceAuth(ctx)
		if e != nil {
			return e
		}
		fmt.Fprintf(os.Stderr, "Buka %s dan masukkan %s\n", d.VerificationURI, d.UserCode)
		t, e := cfg.DeviceAccessToken(ctx, d)
		if e != nil {
			return e
		}
		token = t.AccessToken
	}
	if _, _, e := request(token, "GET", "session", nil, "", ""); e != nil {
		return e
	}
	if e := os.MkdirAll(filepath.Dir(session()), 0700); e != nil {
		return e
	}
	return os.WriteFile(session(), []byte(token), 0600)
}
func request(token, method, path string, body []byte, tag, sig string) (object, string, error) {
	req, e := http.NewRequest(method, "http://127.0.0.1:8080/api/v1/staff/"+path, bytes.NewReader(body))
	if e != nil {
		return nil, "", e
	}
	req.Header.Set("Authorization", "Bearer "+token)
	if method != "GET" {
		if key == "" {
			key = uuid.NewString()
		}
		req.Header.Set("Idempotency-Key", key)
		req.Header.Set("Content-Type", "application/json")
	}
	if tag != "" {
		req.Header.Set("If-Match", tag)
	}
	if sig != "" {
		req.Header.Set("X-Signature", sig)
		req.Header.Set("Content-Type", "application/octet-stream")
	}
	client := http.Client{Timeout: 2 * time.Minute, CheckRedirect: func(*http.Request, []*http.Request) error { return http.ErrUseLastResponse }}
	res, e := client.Do(req)
	if e != nil {
		return nil, "", e
	}
	defer res.Body.Close()
	var out struct {
		Data any `json:"data"`
	}
	if res.StatusCode >= 300 {
		return nil, "", fmt.Errorf("HTTP %d, request %s", res.StatusCode, res.Header.Get("X-Request-ID"))
	}
	e = json.NewDecoder(res.Body).Decode(&out)
	item, ok := out.Data.(map[string]any)
	if !ok {
		item = object{"data": out.Data}
	}
	return item, res.Header.Get("ETag"), e
}
func run(cmd *cobra.Command, args []string) error {
	token, e := os.ReadFile(session())
	if e != nil {
		return fmt.Errorf("jalankan zoku auth login")
	}
	id := ""
	if len(args) > 0 {
		if _, e := uuid.Parse(args[0]); e != nil {
			return e
		}
		id = args[0]
	}
	method, path, tag, sig := "POST", "releases/"+id+"/"+cmd.Name(), "", ""
	payload := object{}
	var body []byte
	switch cmd.Name() {
	case "create":
		path = "releases"
		payload = object{"target": target, "version": version, "notes": notes}
	case "upload":
		path = "releases/" + id + "/artifacts"
		f, e := os.Open(file)
		if e != nil {
			return e
		}
		defer f.Close()
		body, e = io.ReadAll(io.LimitReader(f, (128<<20)+1))
		if e != nil {
			return e
		}
		if len(body) == 0 || len(body) > 128<<20 {
			return fmt.Errorf("ukuran artefak harus 1 byte sampai 128 MiB")
		}
		sig = signature
		if sig == "" {
			seed, e := base64.StdEncoding.DecodeString(release.Required("RELEASE_PRIVATE_SEED"))
			if e != nil || len(seed) != 32 {
				return fmt.Errorf("seed salah")
			}
			message := release.Message(target, version, fmt.Sprintf("%x", sha256.Sum256(body)))
			sig = base64.StdEncoding.EncodeToString(ed25519.Sign(ed25519.NewKeyFromSeed(seed), message))
		}
	case "show":
		method = "GET"
		path = "jobs/" + id
	case "promote":
		if target != "linux-x86_64" && target != "windows-x86_64" {
			return fmt.Errorf("pilih --target")
		}
		path = "channels/" + target + "-stable"
		_, tag, e = request(string(token), "GET", path, nil, "", "")
		if e != nil {
			return e
		}
		path += "/promotions"
		payload = object{"release_id": id, "operation": "promote"}
	case "withdraw":
		payload["reason"] = reason
	}
	if body == nil {
		body, _ = json.Marshal(payload)
	}
	out, _, e := request(string(token), method, path, body, tag, sig)
	if e != nil {
		return e
	}
	return json.NewEncoder(os.Stdout).Encode(out)
}
func main() {
	root := &cobra.Command{Use: "zoku", SilenceUsage: true}
	auth := &cobra.Command{Use: "auth"}
	signin := &cobra.Command{Use: "login", RunE: login}
	signin.Flags().BoolVar(&lab, "lab", false, "operator lab lokal")
	auth.AddCommand(signin, &cobra.Command{Use: "logout", RunE: func(*cobra.Command, []string) error {
		token, err := os.ReadFile(session())
		if err != nil {
			return err
		}
		req, err := http.NewRequest("POST", "http://127.0.0.1:8080/api/v1/auth/logout", nil)
		if err != nil {
			return err
		}
		req.Header.Set("Authorization", "Bearer "+string(token))
		client := http.Client{Timeout: 10 * time.Second, CheckRedirect: func(*http.Request, []*http.Request) error { return http.ErrUseLastResponse }}
		res, err := client.Do(req)
		if err != nil {
			return err
		}
		defer res.Body.Close()
		if res.StatusCode != http.StatusNoContent && res.StatusCode != http.StatusUnauthorized {
			return fmt.Errorf("pencabutan sesi gagal (HTTP %d)", res.StatusCode)
		}
		return os.Remove(session())
	}})
	rel := &cobra.Command{Use: "release"}
	flags := rel.PersistentFlags()
	flags.StringVar(&target, "target", "", "linux-x86_64 atau windows-x86_64")
	flags.StringVar(&version, "version", "", "versi launcher")
	flags.StringVar(&reason, "reason", "", "alasan penarikan")
	flags.StringVar(&file, "file", "", "installer lokal")
	flags.StringVar(&notes, "notes", "", "catatan rilis")
	flags.StringVar(&signature, "signature", "", "tanda tangan base64 dari penanda tangan eksternal")
	flags.StringVar(&key, "key", "", "UUID idempotensi untuk percobaan ulang")
	rel.AddCommand(&cobra.Command{Use: "create", Args: cobra.NoArgs, RunE: run})
	for _, action := range []string{"upload", "validate", "promote", "withdraw"} {
		rel.AddCommand(&cobra.Command{Use: action + " ID", Args: cobra.ExactArgs(1), RunE: run})
	}
	job := &cobra.Command{Use: "job"}
	job.AddCommand(&cobra.Command{Use: "show ID", Args: cobra.ExactArgs(1), RunE: run})
	root.AddCommand(management()...)
	root.AddCommand(auth, rel, job, &cobra.Command{Use: "keygen", Short: "Buat kunci lokal, arahkan hasil ke berkas privat", RunE: func(*cobra.Command, []string) error {
		pub, priv, e := ed25519.GenerateKey(rand.Reader)
		if e != nil {
			return e
		}
		fmt.Printf("RELEASE_PUBLIC_KEY=%s\nRELEASE_PRIVATE_SEED=%s\n", base64.StdEncoding.EncodeToString(pub), base64.StdEncoding.EncodeToString(priv.Seed()))
		return nil
	}})
	if root.Execute() != nil {
		os.Exit(1)
	}
}
