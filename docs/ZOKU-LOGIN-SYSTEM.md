# zokuLoginSystem

Mod untuk server Minecraft Kazoku (NeoForge 21.1.268, Minecraft 1.21.1). Tugasnya dua: menjaga nama pemain dengan password, dan mengirim daftar pemain ke ZokuPanel. Mod yang sama harus ada di server **dan** di kedua modpack pemain.

## Yang dialami pemain

1. Pertama kali masuk server, pemain membuat password (minimal 8 karakter) di layar dalam game.
2. Komputer itu diingat. Password tidak ditanya lagi sampai pemain pindah komputer atau menghapus data launcher.
3. Lima kali salah password mengunci nama itu 5 menit untuk komputer yang belum dikenal.
4. Kalau lupa, admin mengganti password di Panel. Pemain memakai password sementara satu kali, lalu membuat yang baru.

Pemain pertama yang masuk dengan suatu nama menjadi pemiliknya. Penulisan nama harus sama persis setelah terdaftar.

## Pasang di server Minecraft

1. Bangun mod, atau ambil `zokuLoginSystem-1.0.0.jar` yang sudah dibangun:

~~~powershell
.\ops\windows.ps1 mod
~~~

   Hasilnya ada di `zoku-service/integrations/neoforge/build/libs/`.

2. Salin JAR ke folder `mods/` server, dan masukkan ke ZIP modpack Minimal dan Regular.
3. Isi `server.properties`: `online-mode=false` (supaya pemain tanpa akun Microsoft bisa masuk) dan `enforce-secure-profile=false`.
4. Nyalakan server sekali. Mod membuat folder `zoku-login/`.
5. Di Panel, buka **Pemain**, klik **Buat token**, lalu salin dua baris yang muncul ke `zoku-login/panel.properties`.
6. Nyalakan ulang server. Status di halaman **Pemain** berubah menjadi **Tersambung** dalam 30 detik.

| Berkas di `zoku-login/` | Isi |
|---|---|
| `pemain/` | satu berkas per pemain: hash password (Argon2id) dan sidik perangkat |
| `kunci-server` | kunci enkripsi server; jangan dibagikan |
| `panel.properties` | alamat Panel dan token |

Cadangkan folder ini bersama dunia. Kalau `kunci-server` hilang, semua pemain diminta password lagi dan melihat peringatan bahwa kunci server berubah.

## Keamanan

- Server offline tidak mengenkripsi koneksi Minecraft, jadi mod mengenkripsi password sendiri (X25519 dan AES-GCM). Orang yang menyadap jaringan tidak bisa membacanya.
- Pada kunjungan pertama, komputer pemain belum mengenal kunci server. Penyerang yang menguasai jaringan pada saat itu masih bisa menyamar menjadi server. Setelahnya, perubahan kunci memunculkan peringatan.
- Pemain yang sedang bermain tidak bisa ditendang oleh orang lain yang masuk dengan nama sama.
- Panel tidak pernah menerima password pemain. Password sementara dari admin dikirim ke server dalam bentuk hash.

## Status pengujian

Diuji 24 Desember 2026 dengan server NeoForge dan game sungguhan pada satu komputer Windows: password pertama, perangkat yang diingat, password salah, komputer baru, ganti password dari Panel, nama yang sama saat pemiliknya bermain, penulisan nama berbeda, pemain tanpa mod, dan peringatan kunci server.

Belum diuji: server Linux, banyak pemain sekaligus, dan modpack lengkap.
