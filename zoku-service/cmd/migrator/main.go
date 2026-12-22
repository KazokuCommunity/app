package main

import (
	"database/sql"
	_ "github.com/jackc/pgx/v5/stdlib"
	"github.com/pressly/goose/v3"
	"log"
	"os"
)

func main() {
	if len(os.Args) != 2 || os.Args[1] != "up" && os.Args[1] != "status" {
		log.Fatal("migrator up|status")
	}
	db, err := sql.Open("pgx", os.Getenv("DATABASE_URL"))
	if err != nil {
		log.Fatal(err)
	}
	defer db.Close()
	if err = goose.SetDialect("postgres"); err != nil {
		log.Fatal(err)
	}
	if err = goose.Run(os.Args[1], db, "db/migrations"); err != nil {
		log.Fatal(err)
	}
}
