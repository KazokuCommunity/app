package release

import (
	"net/http"
	"strings"
)

// Bahasa halaman akun dan pesan untuk Panel. Bawaannya Inggris; pilihan lain disimpan di
// cookie yang juga ditulis ZokuPanel.
const langCookie = "zoku_lang"

// indonesian membaca pilihan bahasa pengunjung.
func indonesian(r *http.Request) bool {
	if chosen := r.URL.Query().Get("lang"); chosen == "id" || chosen == "en" {
		return chosen == "id"
	}
	c, err := r.Cookie(langCookie)
	return err == nil && c.Value == "id"
}

// rememberLang menyimpan bahasa yang dipilih lewat ?lang=.
func rememberLang(w http.ResponseWriter, r *http.Request) {
	if chosen := r.URL.Query().Get("lang"); chosen == "id" || chosen == "en" {
		http.SetCookie(w, &http.Cookie{Name: langCookie, Value: chosen, Path: "/", MaxAge: 365 * 86400, SameSite: http.SameSiteLaxMode, Secure: true})
	}
}

// say menerjemahkan satu pesan. Keterangan sesudah ": ", misalnya nama berkas, dibiarkan.
func say(id bool, text string) string {
	if id {
		return text
	}
	if translated, ok := english[text]; ok {
		return translated
	}
	if head, tail, found := strings.Cut(text, ": "); found {
		if translated, ok := english[head]; ok {
			return translated + ": " + tail
		}
	}
	return text
}

type page struct {
	ID       bool
	LangLink string
}

// T memilih teks di dalam templat.
func (p page) T(en, id string) string {
	if p.ID {
		return id
	}
	return en
}

func newPage(r *http.Request) page {
	id := indonesian(r)
	// Jawaban formulir tidak bisa dibuka ulang lewat tautan.
	if r.Method != "GET" {
		return page{ID: id}
	}
	q := r.URL.Query()
	q.Set("lang", map[bool]string{true: "en", false: "id"}[id])
	return page{ID: id, LangLink: r.URL.Path + "?" + q.Encode()}
}

var english = map[string]string{
	// Halaman masuk dan pendaftaran.
	"Masuk ke ZokuAccount":                "Sign in to ZokuAccount",
	"Pendaftaran belum tersedia":          "Registration isn't available yet",
	"Buat ZokuAccount":                    "Create a ZokuAccount",
	"Setujui login aplikasi":              "Approve app sign-in",
	"Akun terdaftar":                      "Account created",
	"Periksa email":                       "Check your email",
	"Email login belum tersedia":          "Sign-in email isn't available yet",
	"Login disetujui":                     "Sign-in approved",
	"Email akun belum tersedia":           "Account email isn't available yet",
	"Kirim verifikasi email":              "Send verification email",
	"Minta tautan reset":                  "Request a reset link",
	"Verifikasi email":                    "Verify email",
	"Simpan kata sandi baru":              "Save new password",
	"Siapkan autentikator staf":           "Set up staff authenticator",
	"Tautan tidak valid":                  "This link isn't valid",
	"Email tidak diubah":                  "Email not changed",
	"Email tidak tersedia":                "Email not available",
	"Kunci autentikator staf":             "Staff authenticator key",
	"Undangan diterima":                   "Invitation accepted",
	"Kata sandi diperbarui":               "Password updated",
	"Email terverifikasi":                 "Email verified",
	"Mulai login lagi":                    "Start signing in again",
	"Verifikasi login":                    "Verify sign-in",
	"Terima undangan dan buat kata sandi": "Accept invitation and create a password",

	"Email ZokuAccount belum dikonfigurasi.":                                                              "ZokuAccount email hasn't been set up.",
	"Layanan email ZokuAccount belum dikonfigurasi.":                                                      "The ZokuAccount email service hasn't been set up.",
	"Masukkan kode yang tampil di launcher atau CLI.":                                                     "Enter the code shown in the launcher or CLI.",
	"Formulir harus dikirim dari halaman ini. Muat ulang halaman dan coba lagi.":                          "The form must be sent from this page. Reload the page and try again.",
	"Periksa nama pengguna dan kata sandi.":                                                               "Check your username and password.",
	"Periksa alamat email.":                                                                               "Check the email address.",
	"Nama pengguna tidak tersedia.":                                                                       "That username isn't available.",
	"Pengiriman sedang sibuk. Gunakan formulir kirim ulang verifikasi.":                                   "Email is busy right now. Use the resend verification form.",
	"Buka tautan untuk memverifikasi alamat Anda. Jika pesan belum tiba, kirim ulang dari halaman masuk.": "Open the link to verify your address. If the message hasn't arrived, resend it from the sign-in page.",
	"Nama pengguna atau kata sandi salah.":                                                                "Wrong username or password.",
	"Verifikasi alamat email sebelum masuk.":                                                              "Verify your email address before signing in.",
	"Akun ini memerlukan peran Admin untuk masuk ke ZokuPanel.":                                           "This account needs the Admin role to open ZokuPanel.",
	"Akses Admin atau kode autentikator tidak sah.":                                                       "Admin access or the authenticator code isn't valid.",
	"Hubungi pengelola ZokuAccount.":                                                                      "Contact a ZokuAccount admin.",
	"Tambahkan dan verifikasi alamat email melalui tautan Verifikasi email sebelum masuk.":                "Add and verify an email address through the Verify email link before signing in.",
	"Kembali ke aplikasi untuk melanjutkan.":                                                              "Go back to the app to continue.",
	"Minta tautan baru dari halaman masuk.":                                                               "Request a new link from the sign-in page.",
	"Jika alamat ini terverifikasi pada akun aktif, tautan reset akan dikirim.":                           "If this address is verified on an active account, a reset link will be sent.",
	"Alamat yang sudah terverifikasi tidak dapat diubah dari formulir ini.":                               "A verified address can't be changed from this form.",
	"Buka tautan verifikasi yang dikirim ke alamat Anda.":                                                 "Open the verification link sent to your address.",
	"Gunakan kata sandi minimal 8 karakter. Kedua isian harus sama.":                                      "Use a password of at least 8 characters. Both fields must match.",
	"Tautan sudah dipakai atau kedaluwarsa. Minta tautan baru.":                                           "This link has been used or has expired. Request a new one.",
	"Masukkan alamat lain dari formulir verifikasi.":                                                      "Enter another address in the verification form.",
	"Simpan kunci ini sebelum meninggalkan halaman.":                                                      "Save this key before you leave the page.",
	"Alamat email terverifikasi. Anda dapat masuk dengan kata sandi baru.":                                "Your email is verified. You can sign in with your new password.",
	"Sesi lama sudah dicabut. Masuk kembali dengan kata sandi baru.":                                      "Old sessions were ended. Sign in again with your new password.",
	"Anda sekarang bisa masuk ke ZokuAccount.":                                                            "You can now sign in to ZokuAccount.",
	"Sesi verifikasi tidak tersedia atau sudah kedaluwarsa.":                                              "The verification session isn't available or has expired.",
	"Masukkan kode delapan digit yang dikirim ke email ZokuAccount.":                                      "Enter the eight-digit code sent to your ZokuAccount email.",
	"Masukkan kode delapan digit.":                                                                        "Enter the eight-digit code.",
	"Kode salah, sudah digunakan, atau sudah kedaluwarsa.":                                                "The code is wrong, already used, or expired.",

	// Email.
	"Kata sandi ZokuAccount telah diubah": "Your ZokuAccount password was changed",
	"Kata sandi ZokuAccount Anda telah diperbarui. Hubungi pengelola Kazoku jika Anda tidak meminta perubahan ini.": "Your ZokuAccount password was updated. Contact a Kazoku admin if you didn't ask for this change.",
	"Verifikasi email ZokuAccount":                                         "Verify your ZokuAccount email",
	"Reset kata sandi ZokuAccount":                                         "Reset your ZokuAccount password",
	"Undangan ZokuAccount":                                                 "ZokuAccount invitation",
	"Pasang autentikator ZokuAccount":                                      "Set up your ZokuAccount authenticator",
	"Buka tautan berikut untuk melanjutkan.":                               "Open this link to continue.",
	"Tautan berlaku sekali. Abaikan email ini jika Anda tidak memintanya.": "The link works once. Ignore this email if you didn't ask for it.",
	"Nama pengguna yang diundang":                                          "Invited username",
	"Kode login ZokuAccount":                                               "ZokuAccount sign-in code",
	"Berlaku 5 menit. Abaikan email ini jika Anda tidak sedang masuk.":     "Valid for 5 minutes. Ignore this email if you aren't signing in.",

	// Pemeriksaan ZIP modpack.
	"Diganti unggahan baru.":          "Replaced by a newer upload.",
	"Unggahan terhenti.":              "The upload stopped.",
	"Versi sudah pernah diterbitkan.": "This version was already published.",
	"ZIP tidak dapat diproses. Periksa penyimpanan dan unggah ulang.": "The ZIP couldn't be processed. Check the storage and upload it again.",
	"Arsip ZIP tidak valid.": "The ZIP archive isn't valid.",
	"Nama berkas ini tidak bisa dibuat di Windows. Ganti namanya":                               "This file name can't be created on Windows. Rename it",
	"Nama dan foldernya terlalu panjang (paling banyak 200 karakter)":                           "The name and its folders are too long (200 characters at most)",
	"Tulis nama folder mods/ dengan huruf kecil":                                                "Write the folder name mods/ in lowercase",
	"Tulis nama folder config/ dengan huruf kecil":                                              "Write the folder name config/ in lowercase",
	"ZIP memuat dua berkas dengan nama yang sama":                                               "The ZIP has two files with the same name",
	"ZIP memuat berkas dan folder dengan nama yang sama":                                        "The ZIP has a file and a folder with the same name",
	"ZIP berisi lebih dari 10.000 berkas.":                                                      "The ZIP has more than 10,000 files.",
	"Berkas lebih besar dari 512 MB":                                                            "This file is larger than 512 MB",
	"Jenis atau kompresi berkas tidak didukung":                                                 "This file type or compression isn't supported",
	"Ukuran hasil ekstrak melebihi 4 GiB.":                                                      "The extracted size is more than 4 GiB.",
	"Berkas di dalam ZIP tidak dapat dibaca":                                                    "A file in the ZIP can't be read",
	"Isi ZIP rusak":                                                                             "The ZIP contents are damaged",
	"Folder mods/ ada di dalam folder lain. Buat ZIP dari isi folder ini, bukan dari foldernya": "The mods/ folder is inside another folder. Make the ZIP from this folder's contents, not from the folder itself",
	"Tambahkan setidaknya satu mods/nama.jar.":                                                  "Add at least one mods/name.jar.",
}
