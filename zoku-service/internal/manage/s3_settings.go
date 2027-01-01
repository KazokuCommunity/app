package manage

import (
	"errors"
	"net/url"
	"strings"
	"unicode"
)

// S3Settings disimpan di berkas env privat instalasi, seperti kredensial SMTP.
type S3Settings struct {
	Endpoint, Bucket, Region, AccessKey, SecretKey, SessionToken string
}

func (s S3Settings) env() map[string]string {
	return map[string]string{
		"ZOKU_S3_ENDPOINT": s.Endpoint, "ZOKU_S3_BUCKET": s.Bucket, "ZOKU_S3_REGION": s.Region,
		"ZOKU_S3_ACCESS_KEY": s.AccessKey, "ZOKU_S3_SECRET_KEY": s.SecretKey, "ZOKU_S3_SESSION_TOKEN": s.SessionToken,
	}
}

func (s S3Settings) check() error {
	if s.Endpoint == "" {
		return nil
	}
	for _, value := range s.env() {
		if len(value) > 8192 || strings.ContainsFunc(value, func(c rune) bool {
			return unicode.IsControl(c) || unicode.IsSpace(c)
		}) {
			return errors.New("isian S3 terlalu panjang atau memuat spasi")
		}
	}
	endpoint, err := url.Parse(s.Endpoint)
	if err != nil || endpoint.Scheme != "https" || endpoint.Hostname() == "" || endpoint.User != nil ||
		(endpoint.Path != "" && endpoint.Path != "/") || endpoint.RawQuery != "" || endpoint.Fragment != "" {
		return errors.New("endpoint S3 harus origin HTTPS tanpa nama bucket atau path")
	}
	if s.Bucket == "" || s.AccessKey == "" || s.SecretKey == "" {
		return errors.New("isi nama bucket, Access Key, dan Secret Key S3")
	}
	return nil
}
