package release

import "bytes"

const debLauncher = "linux-deb-x86_64"

var launcherFilenames = map[string]string{
	"linux-x86_64":   "ZokuLauncher-linux-x86_64.tar.gz",
	"windows-x86_64": "ZokuLauncher-windows-x86_64.exe",
	debLauncher:      "ZokuLauncher-linux-x86_64.deb",
}

// Debian packages start with a fixed ar header and an uncompressed debian-binary member.
func hasDebHeader(body []byte) bool {
	return len(body) >= 72 &&
		bytes.Equal(body[:8], []byte("!<arch>\n")) &&
		bytes.Equal(bytes.TrimSpace(body[8:24]), []byte("debian-binary")) &&
		bytes.Equal(bytes.TrimSpace(body[56:66]), []byte("4")) &&
		bytes.Equal(body[66:72], []byte("`\n2.0\n"))
}
