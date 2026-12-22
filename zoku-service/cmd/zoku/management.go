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
	access := &cobra.Command{Use: "whitelist"}
	member := &cobra.Command{Use: "member"}
	account := &cobra.Command{Use: "account"}
	audit := &cobra.Command{Use: "audit"}
	var query, name, game, reference, status, roles, targetID, actor, action string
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
		case "whitelist list":
			path = "servers/kazoku/whitelist"
		case "whitelist grant", "whitelist revoke":
			path = "servers/kazoku/whitelist/" + id
			method = "PUT"
			if c.Name() == "revoke" {
				method = "DELETE"
			}
			body = object{"reason": reason}
		case "member list":
			path = "members?q=" + url.QueryEscape(query)
		case "member show":
			path = "members/" + id
		case "member create":
			method, path = "POST", "members"
			body = object{"name": name, "game_uuid": game, "reference": reference}
		case "member status":
			method, path = "PATCH", "members/"+id
			body = object{"status": status, "reason": reason}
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
		out, _, e := request(string(token), method, path, payload, tag, "")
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
	command(member, "list", 0).Flags().StringVar(&query, "query", "", "nama atau ID")
	command(member, "show ID", 1)
	create := command(member, "create", 0)
	create.Flags().StringVar(&name, "name", "", "nama pemain")
	create.Flags().StringVar(&game, "uuid", "", "UUID resmi jika ada")
	create.Flags().StringVar(&reference, "reference", "", "referensi pengajuan")
	change := command(member, "status ID", 1)
	change.Flags().StringVar(&status, "status", "", "active atau suspended")
	command(account, "show ID", 1)
	grant := command(account, "roles ID", 1)
	grant.Flags().StringVar(&roles, "roles", "", "admin,moderator,operator,release atau none")
	grant.MarkFlagRequired("roles")
	command(access, "list", 0)
	allow := command(access, "grant ID", 1)
	deny := command(access, "revoke ID", 1)
	for _, c := range []*cobra.Command{allow, deny, change, grant} {
		c.Flags().Int64Var(&revision, "revision", -1, "revisi yang dibaca")
		c.Flags().StringVar(&reason, "reason", "", "alasan perubahan")
	}
	for _, c := range []*cobra.Command{allow, deny, create, change, grant} {
		c.Flags().StringVar(&key, "key", "", "UUID idempotensi")
	}
	list := command(audit, "list", 0)
	list.Flags().StringVar(&targetID, "target", "", "ID objek")
	list.Flags().StringVar(&actor, "actor", "", "ID aktor")
	list.Flags().StringVar(&action, "action", "", "jenis tindakan")
	return []*cobra.Command{access, member, account, audit}
}
