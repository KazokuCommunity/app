package main

import (
	"context"
	"errors"
	"fmt"
	"github.com/KazokuCommunity/app/zoku-service/internal/release"
	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgxpool"
	"log"
	"net/http"
	"os"
	"os/signal"
	"syscall"
	"time"
)

func main() {
	if len(os.Args) < 2 {
		log.Fatal("serve | worker | bootstrap USERNAME | enroll-staff USERNAME")
	}
	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	defer stop()
	if os.Args[1] == "sync-whitelist" {
		if len(os.Args) != 3 {
			log.Fatal("sync-whitelist DIR")
		}
		if e := release.Sync(ctx, os.Args[2]); e != nil {
			log.Fatal(e)
		}
		return
	}
	if os.Args[1] == "bootstrap" || os.Args[1] == "enroll-staff" {
		if len(os.Args) != 3 {
			log.Fatal("bootstrap|enroll-staff USERNAME")
		}
		db, err := pgxpool.New(ctx, release.Required("DATABASE_URL"))
		if err != nil {
			log.Fatal(err)
		}
		defer db.Close()
		svc := release.NewAccountOperator(db, os.Getenv("ZOKU_ENV"), os.Getenv("ZOKU_LAB_TOKEN"))
		if os.Args[1] == "bootstrap" {
			if err = svc.Bootstrap(ctx, os.Args[2]); err != nil {
				log.Fatal(err)
			}
		} else {
			secret, err := svc.EnrollStaff(ctx, os.Args[2])
			if err != nil {
				log.Fatal(err)
			}
			fmt.Println(secret)
		}
		return
	}
	s, err := release.Open(ctx)
	if err != nil {
		log.Fatal(err)
	}
	defer s.DB.Close()
	switch os.Args[1] {
	case "publish-pack":
		if len(os.Args) != 4 {
			log.Fatal("publish-pack DIR VERSION")
		}
		if err := s.PublishPack(ctx, os.Args[2], os.Args[3]); err != nil {
			log.Fatal(err)
		}
	case "serve":
		srv := http.Server{Addr: "127.0.0.1:8080", Handler: s.Handler(), ReadHeaderTimeout: 5 * time.Second, ReadTimeout: 90 * time.Second, WriteTimeout: 120 * time.Second}
		go func() {
			<-ctx.Done()
			c, cancel := context.WithTimeout(context.Background(), 10*time.Second)
			defer cancel()
			srv.Shutdown(c)
		}()
		if err := srv.ListenAndServe(); !errors.Is(err, http.ErrServerClosed) {
			log.Fatal(err)
		}
	case "worker":
		for ctx.Err() == nil {
			err = s.Work(ctx)
			s.Notify(ctx)
			s.WorkZipPack(ctx)
			if err != nil && !errors.Is(err, pgx.ErrNoRows) {
				log.Printf("worker: %T", err)
			}
			select {
			case <-ctx.Done():
				return
			case <-time.After(time.Second):
			}
		}
	default:
		log.Fatal("perintah tidak dikenal")
	}
}
