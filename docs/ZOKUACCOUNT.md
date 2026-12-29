# ZokuAccount dengan PostgreSQL

> **Sementara ini** pemain tidak memerlukan ZokuAccount: Support dimatikan, unduhan dan launcher terbuka tanpa login. Akun dipakai untuk admin Panel. Bagian tentang login pemain dan launcher di bawah berlaku lagi jika Support diaktifkan.

ZokuService menyimpan akun, hash kata sandi, sesi, peran, dan konfigurasi autentikator di PostgreSQL. **User** bisa masuk ke ZokuAccount, memakai Website untuk mengunduh installer, dan masuk ke Launcher. **Admin** juga bisa mengelola layanan lewat Panel dan CLI. Panel dan CLI publik memakai kata sandi serta TOTP untuk login.

## Siapkan lab lokal

Bangun ulang service dan web, lalu terapkan migrasi. Untuk lab baru, gunakan konfigurasi dari `ops/setup-local.sh` sesuai [panduan Windows](WINDOWS.md). Compose pengembangan menjalankan PostgreSQL serta Mailpit sebagai alat uji opsional. ZokuService memerlukan PostgreSQL dan `ZOKU_STORAGE_DIR` (path absolut) agar bisa mulai.

~~~sh
sh ops/local.sh migrate
sh ops/local.sh serve
~~~

1. Jalankan website dan ZokuPanel di terminal terpisah. Website lokal memakai `http://localhost:5173` dan panel memakai `http://127.0.0.1:5174`.
2. Di website, buka `/auth/register` dan buat nama pengguna sepanjang 3–32 karakter. Gunakan kata sandi minimal 8 karakter. Nama pengguna boleh berisi huruf ASCII, angka, titik, garis bawah, dan tanda hubung.
3. Masuk dari website atau buka launcher biasa. Untuk login launcher, buka alamat yang ditampilkan, masukkan kredensial dan ketik kode yang tampil di launcher.
4. Untuk staf pertama, daftarkan akun terlebih dahulu. Jalankan dua perintah berikut dari terminal privat di host yang memiliki akses database.

~~~sh
sh ops/local.sh bootstrap nama-staf
sh ops/local.sh enroll-staff nama-staf
~~~

Tambahkan secret yang ditampilkan ke aplikasi autentikator sebagai TOTP enam digit dengan periode 30 detik. Setelah admin pertama dapat masuk, gunakan halaman **Akun admin** untuk menyiapkan MFA staf berikutnya. Perintah lokal tetap tersedia untuk bootstrap dan pemulihan faktor yang hilang oleh operator. Menjalankan ulang `enroll-staff` mengganti secret dan mencabut sesi panel serta CLI yang aktif. Lindungi keluaran terminal dan cadangan database karena keduanya dapat memuat secret autentikator.

Khusus lab lokal, atur `ZOKU_LOCAL_PANEL_PASSWORD_ONLY=1` pada proses ZokuService dan gunakan `ZOKU_ENV=local` serta origin ZokuPanel HTTP loopback. Setelah `bootstrap`, akun staf bisa masuk ke panel dengan nama pengguna dan kata sandi saja. Opsi tersebut diabaikan di staging.

Untuk CLI, jalankan `sh ops/local.sh cli auth login` dan ikuti kode perangkat. Form perangkat meminta kode autentikator jika permintaan berasal dari CLI. Sesi launcher dan CLI memiliki izin serta masa berlaku terpisah.

## Passkey untuk Panel

Setelah masuk sekali dengan kata sandi, admin membuka **Keamanan → Tambah passkey** dan mengikuti petunjuk perangkatnya. Selanjutnya cukup menekan **Masuk dengan passkey** di halaman masuk Panel.

- Passkey mewajibkan sidik jari, wajah, atau PIN, jadi menggantikan kata sandi dan kode autentikator sekaligus. Keduanya tetap berlaku sebagai cadangan.
- Passkey terikat pada domain Panel. Kalau `PANEL_ORIGIN` berganti domain, passkey lama tidak berlaku dan harus didaftarkan lagi.
- Menambah atau menghapus passkey perlu login yang dibuat dalam lima menit terakhir dan tercatat di audit. Paling banyak 10 per akun.
- Passkey tidak berlaku untuk akun yang bukan admin lagi atau yang dinonaktifkan. Website pemain dan CLI tidak memakainya.
- Butuh HTTPS. Untuk lab, pakai `PANEL_ORIGIN=http://localhost:5174`, karena passkey tidak bekerja di alamat `127.0.0.1`.

## Manajemen di ZokuPanel

Terapkan migrasi 007 sebelum menggunakan halaman **Akun admin**. Cari akun berdasarkan nama, username, email lengkap, atau ID. Pilih **Admin** atau **User** pada bagian **Peran akun**. Akun baru mendapat akses User. Akun lama yang hanya memiliki peran moderator, operator, atau release mendapat akses User sampai admin menetapkan peran baru.

- Undang akun melalui email. Penerima mengatur kata sandinya sendiri saat membuka tautan. Jika perlu, kirim ulang dari detail akun.
- Ubah nama tampilan, aktifkan atau nonaktifkan akun, atur peran, dan kelola Support dari akun yang dipilih. Menonaktifkan akun mencabut sesi. Admin aktif terakhir yang masih bisa masuk ke panel dilindungi.
- Cabut seluruh sesi, kirim tautan reset kata sandi ke email terverifikasi, atau kirim tautan pemasangan MFA pertama bagi staf. Staff membuka tautan dan membuktikan kata sandinya sebelum menerima kunci autentikator. Panel admin tidak menampilkan kata sandi atau kunci MFA milik akun lain.
- Perubahan akun mencatat alasan dan memerlukan sesi staf yang dibuat dalam lima menit terakhir. Jika sudah kedaluwarsa, masuk kembali. Pengiriman undangan dan tautan memerlukan SMTP aktif.

Pemain dapat mendaftar, memverifikasi email, dan meminta reset dari Website. Untuk menghapus akun, admin memilih **Hapus akun**, mengisi alasan, lalu mengetik **HAPUS**. Penghapusan mencabut sesi dan Support serta menghapus kredensial dan alamat email. Riwayat audit dan rilis tetap tersimpan dengan ID akun yang sudah dianonimkan. Admin tidak dapat menghapus akun yang sedang dipakai. Penggantian alamat email yang sudah terverifikasi belum tersedia.

## SMTP Gmail

Buat file privat `ops/.env.smtp` jika belum ada, dengan dua baris berikut. Isi `SMTP_USERNAME` dengan alamat Gmail atau Google Workspace pengirim dan `SMTP_APP_PASSWORD` dengan App Password. Alamat yang sama dipakai sebagai pengirim.

~~~sh
SMTP_USERNAME=''
SMTP_APP_PASSWORD=''
~~~

File `ops/.env.smtp` diabaikan Git. Jangan menaruh App Password di file contoh atau file lain yang di-commit.

ZokuService memakai `smtp.gmail.com:587` dan mewajibkan STARTTLS serta sertifikat server yang valid. Lihat [pengaturan SMTP Gmail](https://support.google.com/mail/answer/7104828?hl=en).

Terapkan migrasi dengan `sh ops/local.sh migrate`, lalu mulai ulang `sh ops/local.sh serve`. Migrasi 009 diperlukan untuk kode login email. Skrip membaca `ops/.env.smtp` untuk proses API. Untuk menjalankan executable service langsung, sediakan kedua variabel lingkungan itu saat memulainya. Pada staging, simpan keduanya di berkas lingkungan API yang privat. Tautan email dibuat dari `WEB_ORIGIN`. Gunakan origin HTTPS yang dapat dijangkau penerima di staging. Tautan localhost hanya bisa dipakai di mesin lab.

- Website publik menggunakan SMTP untuk pendaftaran dan login pemain. Tautan verifikasi alamat berlaku 30 menit dan harus dikonfirmasi di halaman web.
- Setelah alamat terverifikasi, setiap login Website atau Launcher meminta kode email delapan digit. Kode berlaku satu kali selama lima menit dan harus dimasukkan di browser yang memulai login. Sesi yang sudah aktif tetap berlaku hingga berakhir.
- Jika akun lokal dibuat sebelum SMTP aktif, buka `/auth/email` untuk memasang alamat pertama. Form ini juga dapat mengoreksi alamat yang belum diverifikasi atau meminta tautan baru. Form tidak mengubah alamat yang sudah terverifikasi.
- **Lupa kata sandi?** tersedia di website. Tautan reset berlaku 15 menit dan hanya dikirim untuk alamat yang sudah diverifikasi pada akun aktif. Penggantian kata sandi mencabut sesi browser, sesi perangkat, dan kode login yang masih menunggu. Autentikator staf tetap dipakai. Server berusaha mengirim pemberitahuan perubahan kata sandi.
- Jika kiriman belum diterima, periksa folder spam dan log API. Log kegagalan SMTP tidak berisi kata sandi, tautan, atau alamat penerima. Pengiriman berjalan di latar belakang dan tidak otomatis diulang bila gagal.

## Data akun lama

Migrasi 005 menambah tabel tanpa menghapus baris atau peran lama. Akun baru mendapatkan ID ZokuAccount sendiri. Akun yang sebelumnya dibuat melalui Logto masih tercatat, tetapi tidak bisa digunakan untuk masuk dengan sistem baru. Jika Support atau peran akun lama perlu dipertahankan, operator perlu menyetujui pemetaan identitas secara eksplisit sebelum mengaitkan data tersebut. Jangan menyamakan dua akun hanya karena namanya sama.

Tanpa konfigurasi SMTP, alur lama dengan nama pengguna tetap bisa dipakai di lab. Cadangan dan prosedur pemulihan Logto lama tetap berlaku untuk data historis. Dokumentasi fase lama masih memuat catatan pengujian pada saat Logto digunakan.

`ops/staging/backup.sh` hanya mencadangkan database Logto jika dijalankan dengan `BACKUP_LOGTO=1`. Pengujian deployment dan prosedur cadangan khusus instalasi baru tetap terbuka.
