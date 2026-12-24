package release

import (
	"errors"
	"io"
	"net/textproto"
	"testing"
)

func TestGalatLoginGmail(t *testing.T) {
	if err := loginError(&textproto.Error{Code: 535, Msg: "5.7.8 BadCredentials"}); !errors.Is(err, ErrMailRejected) {
		t.Fatal(err)
	}
	// Gangguan sementara atau jaringan bukan salah kata sandi.
	for _, err := range []error{&textproto.Error{Code: 454, Msg: "sementara"}, io.EOF, nil} {
		if got := loginError(err); errors.Is(got, ErrMailRejected) {
			t.Fatalf("%v dianggap ditolak", err)
		}
	}
	if sender, password, err := CleanMail(" Zoku@Gmail.com ", "abcd efgh ijkl mnop"); err != nil || sender != "zoku@gmail.com" || password != "abcdefghijklmnop" {
		t.Fatal(sender, err)
	}
	if _, _, err := CleanMail("zoku", "x"); err == nil {
		t.Fatal("alamat salah diterima")
	}
}
