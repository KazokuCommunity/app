package release

import (
	"net/url"

	qrcode "github.com/skip2/go-qrcode"
)

// AuthenticatorQR builds the enrollment barcode locally, with its quiet zone.
func AuthenticatorQR(account, secret string) [][]bool {
	uri := url.URL{
		Scheme: "otpauth",
		Host:   "totp",
		Path:   "/ZokuAccount:" + account,
		RawQuery: url.Values{
			"issuer": {"ZokuAccount"},
			"secret": {secret},
		}.Encode(),
	}
	code, err := qrcode.New(uri.String(), qrcode.Medium)
	if err != nil {
		return nil
	}
	return code.Bitmap()
}
