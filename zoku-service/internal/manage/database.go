package manage

import (
	"context"
	"crypto/rand"
	"errors"
	"fmt"
	"regexp"
	"strings"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgconn"
)

// Database adalah satu koneksi. Tanpa izin tulis, PostgreSQL sendiri menolak perubahan.
type Database struct{ conn *pgx.Conn }

func OpenDatabase(ctx context.Context, url string, write bool) (*Database, error) {
	config, err := pgx.ParseConfig(url)
	if err != nil {
		// Pesan aslinya memuat alamat beserta kata sandi.
		return nil, errors.New("DATABASE_URL tidak valid")
	}
	config.RuntimeParams["application_name"] = "zokuManage"
	config.RuntimeParams["statement_timeout"] = "30000"
	if !write {
		config.RuntimeParams["default_transaction_read_only"] = "on"
	}
	conn, err := pgx.ConnectConfig(ctx, config)
	if err != nil {
		var pg *pgconn.PgError
		if errors.As(err, &pg) {
			return nil, errors.New(pg.Message)
		}
		return nil, errors.New("database tidak menjawab")
	}
	return &Database{conn}, nil
}

func (d *Database) Close() { _ = d.conn.Close(context.Background()) }

type DatabaseInfo struct {
	Name, User, Version, Size string
	Sessions                  []Session
	Tables                    []Table
}
type Session struct{ User, Application, Address, State string }
type Table struct {
	Schema, Name, Kind, Size string
	Rows                     int64 // perkiraan dari statistik PostgreSQL
}

func (t Table) sql() string { return pgx.Identifier{t.Schema, t.Name}.Sanitize() }

func (d *Database) Info(ctx context.Context) (info DatabaseInfo, err error) {
	if err = d.conn.QueryRow(ctx, `SELECT current_database(),current_user,split_part(version(),' ',2),pg_size_pretty(pg_database_size(current_database()))`).
		Scan(&info.Name, &info.User, &info.Version, &info.Size); err != nil {
		return
	}
	rows, _ := d.conn.Query(ctx, `SELECT coalesce(usename,''),coalesce(application_name,''),coalesce(host(client_addr),'lokal'),coalesce(state,'')
 FROM pg_stat_activity WHERE datname=current_database() AND pid<>pg_backend_pid() ORDER BY usename,backend_start`)
	if info.Sessions, err = pgx.CollectRows(rows, pgx.RowToStructByPos[Session]); err != nil {
		return
	}
	rows, _ = d.conn.Query(ctx, `SELECT n.nspname,c.relname,CASE c.relkind WHEN 'v' THEN 'view' WHEN 'm' THEN 'view tersimpan' ELSE 'tabel' END,
 CASE WHEN c.relkind='v' THEN '' ELSE pg_size_pretty(pg_total_relation_size(c.oid)) END,coalesce(s.n_live_tup,greatest(c.reltuples,0)::bigint)
 FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace LEFT JOIN pg_stat_user_tables s ON s.relid=c.oid
 WHERE c.relkind IN ('r','p','v','m') AND n.nspname NOT IN ('pg_catalog','information_schema') AND n.nspname NOT LIKE 'pg\_%'
 ORDER BY c.relkind IN ('v','m'),n.nspname,c.relname`)
	info.Tables, err = pgx.CollectRows(rows, pgx.RowToStructByPos[Table])
	return
}

// Result memuat hasil sebagai teks yang sudah aman ditampilkan.
type Result struct {
	Columns []string
	Rows    [][]string
	Status  string
	More    bool
}

const PageSize = 100

func (d *Database) Page(ctx context.Context, t Table, page int) (Result, error) {
	result, err := d.Run(ctx, fmt.Sprintf("SELECT * FROM %s LIMIT %d OFFSET %d", t.sql(), PageSize+1, page*PageSize), PageSize)
	return result, err
}

// Run menjalankan SQL apa adanya dan mengembalikan hasil perintah terakhir.
func (d *Database) Run(ctx context.Context, sql string, limit int) (Result, error) {
	ctx, cancel := context.WithCancel(ctx)
	defer cancel()
	var last Result
	reader := d.conn.PgConn().Exec(ctx, sql)
	for reader.NextResult() {
		current := reader.ResultReader()
		last = Result{}
		for _, field := range current.FieldDescriptions() {
			last.Columns = append(last.Columns, Clean(field.Name))
		}
		for current.NextRow() {
			if len(last.Rows) == limit {
				// Sisa hasil tidak dibaca; koneksi ini langsung ditutup pemanggil.
				last.More = true
				last.Status = fmt.Sprintf("%d baris pertama", limit)
				cancel()
				_ = reader.Close()
				return last, nil
			}
			row := []string{}
			for _, value := range current.Values() {
				if value == nil {
					row = append(row, "NULL")
				} else {
					row = append(row, Clean(string(value[:min(len(value), 2000)])))
				}
			}
			last.Rows = append(last.Rows, row)
		}
		tag, err := current.Close()
		if err != nil {
			_ = reader.Close()
			return last, explain(err)
		}
		last.Status = tag.String()
	}
	return last, explain(reader.Close())
}

func explain(err error) error {
	var pg *pgconn.PgError
	switch {
	case err == nil:
		return nil
	case errors.As(err, &pg) && pg.Code == "25006":
		return errors.New("mode baca: perubahan ditolak. Tekan F2 untuk mengizinkan perubahan")
	case errors.As(err, &pg) && pg.Code == "57014":
		return errors.New("dihentikan setelah 30 detik")
	case errors.As(err, &pg):
		text := pg.Message
		if pg.Hint != "" {
			text += ". " + pg.Hint
		}
		return errors.New(Clean(text))
	}
	return errors.New("sambungan ke database terputus")
}

var roleName = regexp.MustCompile(`^[a-z_][a-z0-9_]{0,62}$`)

// GrantHome membuat atau memperbarui akun untuk HeidiSQL dan mengembalikan kata sandinya.
// Akun ini bisa melihat dan mengubah isi semua tabel serta membuat tabel sendiri.
// Hak pemilik tidak diwariskan: akun aplikasi juga memiliki katalog PostgreSQL,
// jadi mewarisinya akan membuka hash kata sandi. Struktur tabel diubah lewat migrasi.
// Kata sandi kosong berarti dibuat baru.
func (d *Database) GrantHome(ctx context.Context, role, password string) (string, error) {
	if !roleName.MatchString(role) || strings.HasPrefix(role, "pg_") {
		return "", errors.New("nama akun memakai huruf kecil, angka, dan garis bawah")
	}
	var owner, database string
	var known, super bool
	if err := d.conn.QueryRow(ctx, `SELECT current_user,current_database(),EXISTS(SELECT FROM pg_roles WHERE rolname=$1),
 EXISTS(SELECT FROM pg_roles WHERE rolname=$1 AND rolsuper)`, role).Scan(&owner, &database, &known, &super); err != nil {
		return "", explain(err)
	}
	if role == owner || super {
		return "", errors.New("pakai nama lain; akun ini milik aplikasi atau superuser")
	}
	if password == "" {
		letters := "abcdefghjkmnpqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789"
		raw := make([]byte, 20)
		_, _ = rand.Read(raw)
		for i := range raw {
			raw[i] = letters[int(raw[i])%len(letters)]
		}
		password = string(raw)
	}
	name := pgx.Identifier{role}.Sanitize()
	verb := "CREATE"
	if known {
		verb = "ALTER"
	}
	return password, pgx.BeginFunc(ctx, d.conn, func(tx pgx.Tx) error {
		for _, sql := range []string{
			fmt.Sprintf("%s ROLE %s LOGIN NOSUPERUSER NOCREATEROLE NOCREATEDB PASSWORD %s", verb, name, literal(password)),
			fmt.Sprintf("GRANT CONNECT,TEMPORARY ON DATABASE %s TO %s", pgx.Identifier{database}.Sanitize(), name),
			"GRANT USAGE,CREATE ON SCHEMA public TO " + name,
			"GRANT SELECT,INSERT,UPDATE,DELETE ON ALL TABLES IN SCHEMA public TO " + name,
			"GRANT USAGE,SELECT,UPDATE ON ALL SEQUENCES IN SCHEMA public TO " + name,
			// Tabel dari migrasi berikutnya ikut terbuka.
			"ALTER DEFAULT PRIVILEGES IN SCHEMA public GRANT SELECT,INSERT,UPDATE,DELETE ON TABLES TO " + name,
			"ALTER DEFAULT PRIVILEGES IN SCHEMA public GRANT USAGE,SELECT,UPDATE ON SEQUENCES TO " + name,
		} {
			if _, err := tx.Exec(ctx, sql); err != nil {
				return explain(err)
			}
		}
		return nil
	})
}

func literal(text string) string { return "'" + strings.ReplaceAll(text, "'", "''") + "'" }

func (d *Database) setPassword(ctx context.Context, role, password string) error {
	_, err := d.conn.Exec(ctx, "ALTER ROLE "+pgx.Identifier{role}.Sanitize()+" PASSWORD "+literal(password))
	return explain(err)
}

func (d *Database) RevokeHome(ctx context.Context, role string) error {
	if _, err := d.conn.Exec(ctx, "ALTER ROLE "+pgx.Identifier{role}.Sanitize()+" NOLOGIN"); err != nil {
		return explain(err)
	}
	_, err := d.conn.Exec(ctx, "SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE usename=$1", role)
	return explain(err)
}
