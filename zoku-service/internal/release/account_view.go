package release

import (
	_ "embed"
	"net/http"
)

//go:embed account.css
var accountCSS []byte

//go:embed account.js
var accountJS []byte

const accountLayout = `
{{define "head"}}<!doctype html>
<html lang="{{if .ID}}id{{else}}en{{end}}">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>{{.Title}} · ZokuAccount</title>
  <link rel="stylesheet" href="/auth/account.css">
  <script src="/auth/account.js" defer></script>
</head>
<body>
  <header class="masthead"><a href="/">ZokuAccount</a>{{if .LangLink}}<a class="lang" href="{{.LangLink}}" lang="{{if .ID}}en{{else}}id{{end}}">{{if .ID}}English{{else}}Bahasa Indonesia{{end}}</a>{{end}}</header>
  <main class="account">{{end}}
{{define "foot"}}</main></body></html>{{end}}
{{define "password-toggle"}}<button class="password-toggle" type="button" aria-controls="{{.}}" aria-label="Show password" aria-pressed="false" hidden><span class="eye" aria-hidden="true"></span></button>{{end}}
`

func writeAccountHTML(w http.ResponseWriter, status int) {
	w.Header().Set("Content-Type", "text/html; charset=utf-8")
	w.Header().Set("Content-Security-Policy", "default-src 'none'; style-src 'self'; script-src 'self'; connect-src 'self'; form-action 'self'; frame-ancestors 'none'; base-uri 'none'")
	// Keep the request origin on native form POSTs without exposing token URLs.
	w.Header().Set("Referrer-Policy", "strict-origin")
	w.WriteHeader(status)
}

func accountStyles(w http.ResponseWriter, _ *http.Request) {
	w.Header().Set("Content-Type", "text/css; charset=utf-8")
	w.Header().Set("X-Content-Type-Options", "nosniff")
	_, _ = w.Write(accountCSS)
}

func accountScript(w http.ResponseWriter, _ *http.Request) {
	w.Header().Set("Content-Type", "text/javascript; charset=utf-8")
	w.Header().Set("X-Content-Type-Options", "nosniff")
	_, _ = w.Write(accountJS)
}
