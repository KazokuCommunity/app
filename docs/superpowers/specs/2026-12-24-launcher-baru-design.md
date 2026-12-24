# Desain: tampilan dan fitur baru ZokuLauncher

Tanggal: 24 Desember 2026. Status: disetujui; tahap 1 sampai 4 selesai di kode.

## Tujuan

Launcher terasa lengkap dan hidup: pemain bisa mengatur memori dan argumen Java, melihat pembaruan, masuk ke Discord komunitas, dan menambah mod tanpa aplikasi lain.

## Tata letak (mengikuti gambar referensi)

```
+-------------------------------------------------------+
| ZokuLauncher                                 _  []  X |
|  [logo]                                lazy  (avatar) |
|                                             [setelan] |
|            gambar latar penuh               --------- |
|                                             [mod]     |
|                                             [discord] |
|  SERVER * Online 12/50              MAIN  |  Kazoku   |
+-------------------------------------------------------+
```

- Tanpa sidebar kiri. Judul jendela dan tombol kecil/besar/tutup digambar sendiri.
- Gambar latar memakai gambar desa Kazoku milik website.
- Satu tombol untuk satu tujuan: Pengaturan hanya lewat ikon roda gigi. Avatar membuka kotak ganti akun (nama offline atau Microsoft).
- Tombol bawah berubah sesuai keadaan: UNDUH, MAIN, atau BATAL, dengan garis kemajuan saat mengunduh.
- Halaman Pengaturan dan Mod bergeser masuk dari kanan sambil memudar (sekitar 200 ms); tombol punya transisi saat disorot.
- Halaman Server dan Berita yang lama dihapus. Catatan rilis dipindah ke bagian pembaruan.

## Pengaturan

- **Memori:** slider dari 2 GB sampai RAM komputer (maksimal 16 GB), kelipatan 1 GB, dengan keterangan RAM komputer.
- **Argumen Java:** kolom teks, bisa ditempel. Ditambahkan setelah argumen bawaan. `-cp`, `-classpath`, `-jar`, dan `-Dkazoku.login` ditolak karena merusak peluncuran atau keamanan login.
- **Pembaruan:** tombol cek untuk launcher dan untuk modpack, menampilkan versi terpasang, versi terbaru, dan catatan rilis.
- Tetap ada: cek Java, buka folder game, verifikasi ulang file, hapus identitas.
- Memori, argumen, nama offline, dan daftar mod tambahan disimpan. Sekarang semuanya hilang setiap launcher ditutup.

## Halaman Mod

Dua tab.

- **Terpasang:** mod modpack resmi bertanda gembok (tidak bisa dimatikan atau dihapus). Mod tambahan bisa dimatikan, dinyalakan, dan dihapus.
- **Cari di Modrinth:** kolom cari, hasil dengan ikon, nama, pembuat, deskripsi, jumlah unduhan, dan tombol Pasang.

Aturan:

- Hanya mod untuk Minecraft 1.21.1, NeoForge, dan yang bisa jalan di sisi pemain.
- Mod yang dibutuhkan mod lain ikut terpasang.
- Setiap berkas dicek dengan hash SHA-512 dari Modrinth.
- Mod yang sudah ada di modpack resmi tidak bisa dipasang dua kali.
- Kalau game gagal terbuka, pesan galat menawarkan "Matikan semua mod tambahan".
- Semua pemain boleh menambah mod selama Support belum ada. Saat Support diaktifkan, pemasangan dikunci untuk yang tidak berlangganan.

**Risiko yang diterima pemilik:** pemain bisa memasang mod curang seperti X-ray. Launcher tidak menyaringnya.

## Perubahan di ZokuService

- Status server menyertakan jumlah pemain (`players.online`, `players.max`) dengan menanyai server Minecraft lewat `GAME_STATUS_ADDR`.
- Status server menyertakan tautan Discord (`discord_invite`) dari variabel `DISCORD_INVITE`. Tombol Discord selalu tampil; bila tautannya belum ada, launcher memberi tahu pemain. Tautan bisa diganti tanpa membuat installer baru. Alamat server dan tautan Discord diisi admin dari Panel; variabel lingkungan menjadi cadangan.

## Di luar lingkup

Tema gelap Panel dan website (tahap 6), zokuLoginSystem (tahap 5), dua versi modpack dan rekomendasi RAM (tahap 4), login Microsoft (menunggu pendaftaran aplikasi).

## Pilihan cara membangun

| Pilihan | Untung | Rugi |
|---|---|---|
| Tetap GPUI (dipilih) | Kode yang ada terpakai, satu bahasa, aplikasi kecil | Slider dan kolom teks dibuat sendiri; animasi lebih sederhana daripada web |
| Ganti UI ke Tauri (web) | Animasi dan tata letak jauh lebih mudah | Menulis ulang seluruh UI, butuh WebView di komputer pemain |

GPUI dipilih karena tata letak ini bisa dibuat di sana. Jika setelah tahap 1 animasinya belum memuaskan, pilihan Tauri dibahas lagi.

## Urutan kerja

1. Tata letak baru, animasi, dan perbaikan tombol ganda. Ditunjukkan ke pemilik sebelum lanjut.
2. Pengaturan: slider, argumen Java, penyimpanan, cek pembaruan.
3. Jumlah pemain dan Discord (service dan launcher).
4. Halaman Mod dan Modrinth.

## Cara memeriksa

Logika (argumen, penyimpanan, Modrinth terhadap server tiruan, ping server Minecraft) diuji otomatis. Tampilan diperiksa dengan menjalankan launcher dan melihatnya. Linux belum bisa diuji di komputer ini.
