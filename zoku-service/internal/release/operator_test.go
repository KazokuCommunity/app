package release

import (
	"context"
	"encoding/base32"
	"strings"
	"testing"
	"time"

	"github.com/google/uuid"
	"github.com/jackc/pgx/v5"
)

// exerciseOperator menguji pengelolaan admin dari server (zokuManage).
func exerciseOperator(t *testing.T, s *Service) {
	t.Helper()
	ctx := t.Context()
	name := "op-" + uuid.NewString()[:8]
	email := name + "@example.net"
	find := func(username string) OperatorAccount {
		t.Helper()
		list, err := s.OperatorAccounts(ctx)
		if err != nil {
			t.Fatal(err)
		}
		for _, a := range list {
			if a.Username == username {
				return a
			}
		}
		t.Fatalf("%s tidak ada di daftar", username)
		return OperatorAccount{}
	}
	proof := func(id, secret string) bool {
		t.Helper()
		key, err := base32.StdEncoding.WithPadding(base32.NoPadding).DecodeString(secret)
		if err != nil {
			t.Fatal(err)
		}
		ok := false
		_ = pgx.BeginFunc(ctx, s.DB, func(tx pgx.Tx) error {
			_, err := staffProof(ctx, tx, id, totpValue(key, time.Now().Unix()/30))
			ok = err == nil
			return context.Canceled
		})
		return ok
	}
	for _, bad := range [][3]string{{"A b", email, "rahasia-88"}, {name, "bukan email", "rahasia-88"}, {name, email, "pendek"}} {
		if _, err := s.MakeAdmin(ctx, bad[0], bad[1], bad[2]); err == nil {
			t.Fatalf("diterima: %v", bad)
		}
	}
	secret, err := s.MakeAdmin(ctx, " "+strings.ToUpper(name)+" ", email, "rahasia-88")
	if err != nil {
		t.Fatal(err)
	}
	made := find(name)
	if !made.Admin || !made.Active || !made.Verified || !made.Authenticator || made.Email != email || !proof(made.ID, secret) {
		t.Fatalf("%+v", made)
	}
	if id, _, err := s.passwordAccount(ctx, name, "rahasia-88"); err != nil || id != made.ID {
		t.Fatalf("kata sandi: %v", err)
	}
	if _, err = s.MakeAdmin(ctx, name+"2", email, "rahasia-88"); err == nil || !strings.Contains(err.Error(), "email") {
		t.Fatalf("email ganda: %v", err)
	}
	// Akun yang sudah mendaftar di website, tetapi emailnya belum terverifikasi.
	player := name + "-p"
	if _, err = s.registerLocal(ctx, player, "asli-12345", player+"@example.net"); err != nil {
		t.Fatal(err)
	}
	if got := find(player); got.Admin || got.Verified {
		t.Fatalf("%+v", got)
	}
	if secret, err = s.MakeAdmin(ctx, player, "", ""); err != nil || secret == "" {
		t.Fatalf("%q %v", secret, err)
	}
	promoted := find(player)
	if !promoted.Admin || !promoted.Verified || !proof(promoted.ID, secret) {
		t.Fatalf("%+v", promoted)
	}
	if _, _, err = s.passwordAccount(ctx, player, "asli-12345"); err != nil {
		t.Fatal("kata sandi lama harus tetap berlaku")
	}
	if err = s.SetAccountPassword(ctx, promoted.ID, "pendek"); err == nil {
		t.Fatal("kata sandi pendek diterima")
	}
	if err = s.SetAccountPassword(ctx, promoted.ID, "baru-123456"); err != nil {
		t.Fatal(err)
	}
	if _, _, err = s.passwordAccount(ctx, player, "asli-12345"); err == nil {
		t.Fatal("kata sandi lama masih berlaku")
	}
	if err = s.RevokeAdmin(ctx, promoted.ID); err != nil {
		t.Fatal(err)
	}
	if got := find(player); got.Admin || !got.Active {
		t.Fatalf("%+v", got)
	}
	// Admin terakhir tidak boleh dicabut. Admin lain dari uji ini disisihkan sementara.
	err = pgx.BeginFunc(ctx, s.DB, func(tx pgx.Tx) error {
		if _, err := tx.Exec(ctx, "DELETE FROM account_roles WHERE account_id<>$1", made.ID); err != nil {
			return err
		}
		return revokeAdmin(ctx, tx, made.ID)
	})
	if err == nil || !strings.Contains(err.Error(), "terakhir") {
		t.Fatalf("admin terakhir: %v", err)
	}
	if err = s.SetConnections(ctx, "tidak valid", "", ""); err == nil {
		t.Fatal("alamat salah diterima")
	}
	before, err := s.Connections(ctx)
	if err != nil {
		t.Fatal(err)
	}
	if err = s.SetConnections(ctx, "play.example.net", "https://discord.gg/abc", " Perbaikan "); err != nil {
		t.Fatal(err)
	}
	if got, err := s.Connections(ctx); err != nil || !strings.HasPrefix(got.Address, "play.example.net") || got.Discord != "https://discord.gg/abc" || got.Maintenance != "Perbaikan" {
		t.Fatalf("%+v %v", got, err)
	}
	if err = s.SetConnections(ctx, before.Address, before.Discord, before.Maintenance); err != nil {
		t.Fatal(err)
	}
}
