package release

import (
	"context"
	"crypto/tls"
	"errors"
	"io"
	"log"
	"net"
	"net/mail"
	"net/smtp"
	"net/textproto"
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
	sender, password, err := CleanMail(username, password)
	if err != nil {
		return nil, errors.New("isi SMTP_USERNAME dan SMTP_APP_PASSWORD di konfigurasi privat")
	}
	web, err := url.Parse(siteOrigin("WEB"))
	if err != nil || web.User != nil || web.Hostname() == "" || web.RawQuery != "" || web.Fragment != "" || web.Path != "" ||
		(web.Scheme != "https" && !(os.Getenv("ZOKU_ENV") == "local" && web.Scheme == "http" && (web.Hostname() == "localhost" || web.Hostname() == "127.0.0.1"))) {
		return nil, errors.New("WEB_ORIGIN harus berupa origin HTTPS atau origin loopback untuk lab")
	}
	return gmailSender(sender, password), nil
}

const gmailHost = "smtp.gmail.com"

// ErrMailRejected berarti Gmail menolak alamat atau App Password-nya.
var ErrMailRejected = errors.New("Gmail menolak alamat atau App Password ini")

// gmailLogin membuka sambungan yang sudah masuk ke akun pengirim.
func gmailLogin(ctx context.Context, sender, password string) (*smtp.Client, error) {
	dialer := net.Dialer{Timeout: 8 * time.Second}
	conn, err := dialer.DialContext(ctx, "tcp", gmailHost+":587")
	if err != nil {
		return nil, err
	}
	deadline := time.Now().Add(15 * time.Second)
	if d, ok := ctx.Deadline(); ok && d.Before(deadline) {
		deadline = d
	}
	c, err := func() (*smtp.Client, error) {
		if err := conn.SetDeadline(deadline); err != nil {
			return nil, err
		}
		c, err := smtp.NewClient(conn, gmailHost)
		if err != nil {
			return nil, err
		}
		if err := c.StartTLS(&tls.Config{ServerName: gmailHost, MinVersion: tls.VersionTLS12}); err != nil {
			return nil, err
		}
		return c, loginError(c.Auth(smtp.PlainAuth("", sender, password, gmailHost)))
	}()
	if err != nil {
		conn.Close()
		return nil, err
	}
	return c, nil
}

func loginError(err error) error {
	var reply *textproto.Error
	if errors.As(err, &reply) && reply.Code >= 500 {
		return ErrMailRejected
	}
	return err
}

func gmailSender(sender, password string) sendAccountMail {
	return func(ctx context.Context, recipient, subject, body string) error {
		c, err := gmailLogin(ctx, sender, password)
		if err != nil {
			return err
		}
		defer c.Close()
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

// CleanMail merapikan isian email pengirim dan App Password.
func CleanMail(sender, password string) (string, string, error) {
	sender, ok := accountEmail(sender)
	password = strings.ReplaceAll(strings.TrimSpace(password), " ", "")
	if !ok {
		return "", "", errors.New("alamat email pengirim tidak valid")
	}
	if password == "" || strings.ContainsAny(password, "\r\n") {
		return "", "", errors.New("App Password belum diisi")
	}
	return sender, password, nil
}

// CheckMail masuk ke Gmail tanpa mengirim apa pun.
func CheckMail(ctx context.Context, sender, password string) error {
	sender, password, err := CleanMail(sender, password)
	if err != nil {
		return err
	}
	c, err := gmailLogin(ctx, sender, password)
	if err != nil {
		return err
	}
	return c.Quit()
}

func SendTestMail(ctx context.Context, sender, password, recipient string) error {
	sender, password, err := CleanMail(sender, password)
	if err != nil {
		return err
	}
	recipient, ok := accountEmail(recipient)
	if !ok {
		return errors.New("alamat tujuan tidak valid")
	}
	return gmailSender(sender, password)(ctx, recipient, "Uji email Zoku", "Email dari server Zoku sudah bisa terkirim.\r\n")
}

// logMail mencatat sebabnya tanpa alamat penerima.
func logMail(text string, err error) {
	reason := "Gmail tidak bisa dihubungi atau menolak pesan"
	if errors.Is(err, ErrMailRejected) {
		reason = err.Error()
	}
	log.Printf("%s: %s", text, reason)
}
