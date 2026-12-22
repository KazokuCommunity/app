package main

import (
	"github.com/KazokuCommunity/app/zoku-service/internal/release"
	"log"
	"os"
)

func main() {
	a := os.Args
	if len(a) != 6 {
		log.Fatal("sign-update TARGET ARTIFACT_UUID VERSION FILE OUTPUT_DIR")
	}
	if e := release.SignUpdate(a[1], a[2], a[3], a[4], a[5]); e != nil {
		log.Fatal(e)
	}
}
