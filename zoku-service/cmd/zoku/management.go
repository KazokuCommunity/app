package main

import (
	"encoding/json"
	"fmt"
	"net/url"
	"os"
	"strings"

	"github.com/google/uuid"
	"github.com/spf13/cobra"
)

func management() []*cobra.Command {
	account := &cobra.Command{Use: "account"}
	audit := &cobra.Command{Use: "audit"}
	var roles, targetID, actor, action string
	var revision int64
	run := func(c *cobra.Command, args []string) error {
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
		method, path, tag := "GET", "", ""
		var body object
		switch c.Parent().Name() + " " + c.Name() {
		case "account show":
			path = "accounts/" + id
		case "account roles":
			method, path = "PUT", "accounts/"+id+"/roles"
			list := []string{}
			if roles != "none" {
				list = strings.Split(roles, ",")
			}
			body = object{"roles": list, "reason": reason}
		case "audit list":
			path = "audit?" + url.Values{"target": {targetID}, "actor": {actor}, "action": {action}}.Encode()
		}
		if method != "POST" && method != "GET" {
			if revision < 0 {
				return fmt.Errorf("--revision wajib")
			}
			tag = fmt.Sprintf("\"%d\"", revision)
		}
		var payload []byte
		if body != nil {
			payload, _ = json.Marshal(body)
		}
		out, _, e := request(string(token), method, path, payload, tag, false)
		if e != nil {
			return e
		}
		return json.NewEncoder(os.Stdout).Encode(out)
	}
	command := func(parent *cobra.Command, use string, n int) *cobra.Command {
		c := &cobra.Command{Use: use, Args: cobra.ExactArgs(n), RunE: run}
		parent.AddCommand(c)
		return c
	}
	command(account, "show ID", 1)
	grant := command(account, "roles ID", 1)
	grant.Flags().StringVar(&roles, "roles", "", "admin,moderator,operator,release atau none")
	grant.MarkFlagRequired("roles")
	grant.Flags().Int64Var(&revision, "revision", -1, "revisi yang dibaca")
	grant.Flags().StringVar(&reason, "reason", "", "alasan perubahan")
	grant.Flags().StringVar(&key, "key", "", "UUID idempotensi")
	list := command(audit, "list", 0)
	list.Flags().StringVar(&targetID, "target", "", "ID objek")
	list.Flags().StringVar(&actor, "actor", "", "ID aktor")
	list.Flags().StringVar(&action, "action", "", "jenis tindakan")
	return []*cobra.Command{account, audit}
}
