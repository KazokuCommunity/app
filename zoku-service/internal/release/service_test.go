package release

import (
	"context"
	"crypto/ed25519"
	"testing"
)

func TestSignatureBindsRelease(t *testing.T) {
	pub, priv, err := ed25519.GenerateKey(nil)
	if err != nil {
		t.Fatal(err)
	}
	sig := ed25519.Sign(priv, Message("linux-x86_64", "1.0.0", "abc"))
	for _, tc := range []struct {
		platform, version, hash string
		valid                   bool
	}{
		{"linux-x86_64", "1.0.0", "abc", true},
		{"windows-x86_64", "1.0.0", "abc", false},
		{"linux-x86_64", "1.0.1", "abc", false},
		{"linux-x86_64", "1.0.0", "def", false},
	} {
		if ed25519.Verify(pub, Message(tc.platform, tc.version, tc.hash), sig) != tc.valid {
			t.Errorf("hasil verifikasi salah untuk %+v", tc)
		}
	}
}

func TestLabRequiresOptIn(t *testing.T) {
	var s Service
	if err := s.Bootstrap(context.Background(), "--lab"); err == nil {
		t.Fatal("bootstrap lab diterima tanpa token lab")
	}
	for _, auth := range []string{"", "Bearer ", "Basic abc"} {
		if _, status := s.Staff(context.Background(), auth); status != 401 {
			t.Errorf("status %d, ingin 401", status)
		}
	}
}
