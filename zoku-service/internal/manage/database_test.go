package manage

import (
	"net/url"
	"os"
	"strings"
	"testing"

	"github.com/google/uuid"
)

func TestDatabase(t *testing.T) {
	dsn := os.Getenv("F2_TEST_DATABASE_URL")
	if dsn == "" {
		t.Skip("set F2_TEST_DATABASE_URL untuk uji integrasi")
	}
	ctx := t.Context()
	open := func(dsn string, write bool) *Database {
		t.Helper()
		db, err := OpenDatabase(ctx, dsn, write)
		if err != nil {
			t.Fatal(err)
		}
		t.Cleanup(db.Close)
		return db
	}
	run := func(db *Database, sql string) Result {
		t.Helper()
		result, err := db.Run(ctx, sql, PageSize)
		if err != nil {
			t.Fatalf("%s: %v", sql, err)
		}
		return result
	}
	table := "uji_" + strings.ReplaceAll(uuid.NewString(), "-", "")
	role := table[:20]
	writer := open(dsn, true)
	run(writer, `CREATE TABLE "`+table+`"(id int, isi text); INSERT INTO "`+table+`" SELECT n, E'\x1b[31mbaris '||n FROM generate_series(1,150) n`)
	t.Cleanup(func() {
		db, err := OpenDatabase(t.Context(), dsn, true)
		if err == nil {
			_, _ = db.Run(t.Context(), `DROP TABLE "`+table+`"`, 1)
			db.Close()
		}
	})

	info, err := writer.Info(ctx)
	if err != nil || info.Name == "" || info.Version == "" {
		t.Fatalf("%+v %v", info, err)
	}
	var found *Table
	for _, item := range info.Tables {
		if item.Name == table {
			found = &item
		}
	}
	if found == nil {
		t.Fatal("tabel tidak terdaftar")
	}
	page, err := open(dsn, false).Page(ctx, *found, 0)
	if err != nil || len(page.Rows) != PageSize || !page.More || strings.Contains(page.Rows[0][1], "\x1b") {
		t.Fatalf("halaman pertama: %d %v %v", len(page.Rows), page.More, err)
	}
	if page, err = open(dsn, false).Page(ctx, *found, 1); err != nil || len(page.Rows) != 50 || page.More {
		t.Fatalf("halaman kedua: %d %v %v", len(page.Rows), page.More, err)
	}
	if _, err = open(dsn, false).Run(ctx, `DELETE FROM "`+table+`"`, 10); err == nil || !strings.Contains(err.Error(), "mode baca") {
		t.Fatalf("mode baca harus menolak perubahan: %v", err)
	}
	if got := run(writer, "SELECT NULL AS kosong"); got.Rows[0][0] != "NULL" || got.Columns[0] != "kosong" {
		t.Fatalf("%+v", got)
	}

	password, err := writer.GrantHome(ctx, role, "")
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		db, err := OpenDatabase(t.Context(), dsn, true)
		if err == nil {
			_, _ = db.Run(t.Context(), `DROP OWNED BY "`+role+`"; DROP ROLE "`+role+`"`, 1)
			db.Close()
		}
	})
	u, _ := url.Parse(dsn)
	u.User = url.UserPassword(role, password)
	guest := open(u.String(), true)
	if got := run(guest, `UPDATE "`+table+`" SET isi='dari heidi' WHERE id=1; SELECT isi FROM "`+table+`" WHERE id=1`); got.Rows[0][0] != "dari heidi" {
		t.Fatalf("%+v", got)
	}
	run(writer, `CREATE TABLE "`+table+`_baru"(id int)`)
	run(guest, `SELECT * FROM "`+table+`_baru"`)
	run(writer, `DROP TABLE "`+table+`_baru"`)
	for _, sql := range []string{"SELECT pg_read_file('postgresql.conf')", `DROP TABLE "` + table + `"`, "CREATE ROLE penyusup SUPERUSER", `SET ROLE "` + info.User + `"`, "SELECT rolpassword FROM pg_authid"} {
		if _, err = guest.Run(ctx, sql, 1); err == nil {
			t.Fatalf("akun rumah tidak boleh: %s", sql)
		}
	}
	for _, bad := range []string{info.User, "Nama Salah", "pg_x", `x"; DROP`} {
		if _, err = writer.GrantHome(ctx, bad, ""); err == nil {
			t.Fatalf("nama diterima: %s", bad)
		}
	}
	if err = writer.RevokeHome(ctx, role); err != nil {
		t.Fatal(err)
	}
	if _, err = guest.Run(ctx, "SELECT 1", 1); err == nil {
		t.Fatal("sesi lama harus diputus")
	}
	if _, err = OpenDatabase(ctx, "postgres://rahasia:kata@[salah", false); err == nil || strings.Contains(err.Error(), "kata@") {
		t.Fatalf("galat membocorkan kata sandi: %v", err)
	}
}
