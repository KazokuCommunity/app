package release

import (
	"context"
	"crypto/tls"
	"errors"
	"io"
	"net"
	"net/mail"
	"net/smtp"
	"net/url"
	"os"
	"strings"
	"time"
)

type sendAccountMail func(ctx context.Context, recipient, subject, body string) error

func accountEmail(raw string) (string, bool) {
	email := strings.TrimSpace(raw)
	if len(email) > 254 || strings.ContainsAny(email, "\r\n") {
		return "", false
	}
	for _, r := range email {
		if r > 127 {
			return "", false
		}
	}
	address, err := mail.ParseAddress(email)
	if err != nil || address.Name != "" || address.Address != email {
		return "", false
	}
	local, domain, ok := strings.Cut(email, "@")
	if !ok || local == "" || !strings.Contains(domain, ".") {
		return "", false
	}
	return strings.ToLower(email), true
}

func loadAccountMail() (sendAccountMail, error) {
	username, password := os.Getenv("SMTP_USERNAME"), os.Getenv("SMTP_APP_PASSWORD")
	if username == "" && password == "" {
		return nil, nil
	}
	sender, ok := accountEmail(username)
	password = strings.ReplaceAll(strings.TrimSpace(password), " ", "")
	if !ok || password == "" || strings.ContainsAny(password, "\r\n") {
		return nil, errors.New("isi SMTP_USERNAME dan SMTP_APP_PASSWORD di konfigurasi privat")
	}
	web, err := url.Parse(siteOrigin("WEB"))
	if err != nil || web.User != nil || web.Hostname() == "" || web.RawQuery != "" || web.Fragment != "" || web.Path != "" ||
		(web.Scheme != "https" && !(os.Getenv("ZOKU_ENV") == "local" && web.Scheme == "http" && (web.Hostname() == "localhost" || web.Hostname() == "127.0.0.1"))) {
		return nil, errors.New("WEB_ORIGIN harus berupa origin HTTPS atau origin loopback untuk lab")
	}
	return gmailSender(sender, password), nil
}

func gmailSender(sender, password string) sendAccountMail {
	const host = "smtp.gmail.com"
	return func(ctx context.Context, recipient, subject, body string) error {
		dialer := net.Dialer{Timeout: 8 * time.Second}
		conn, err := dialer.DialContext(ctx, "tcp", host+":587")
		if err != nil {
			return err
		}
		defer conn.Close()
		deadline := time.Now().Add(15 * time.Second)
		if d, ok := ctx.Deadline(); ok && d.Before(deadline) {
			deadline = d
		}
		if err := conn.SetDeadline(deadline); err != nil {
			return err
		}
		c, err := smtp.NewClient(conn, host)
		if err != nil {
			return err
		}
		defer c.Close()
		if err := c.StartTLS(&tls.Config{ServerName: host, MinVersion: tls.VersionTLS12}); err != nil {
			return err
		}
		if err := c.Auth(smtp.PlainAuth("", sender, password, host)); err != nil {
			return err
		}
		if err := c.Mail(sender); err != nil {
			return err
		}
		if err := c.Rcpt(recipient); err != nil {
			return err
		}
		data, err := c.Data()
		if err != nil {
			return err
		}
		message := "From: " + sender + "\r\nTo: " + recipient + "\r\nSubject: " + subject +
			"\r\nMIME-Version: 1.0\r\nContent-Type: text/plain; charset=UTF-8\r\n\r\n" + body
		if _, err := io.WriteString(data, message); err != nil {
			return err
		}
		return data.Close()
	}
}
