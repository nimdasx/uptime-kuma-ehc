# Kuma Map

Peta topologi live (ala The Dude) untuk Uptime Kuma v2. **Tidak menyentuh source Uptime Kuma** — ini
service terpisah yang login ke Kuma lewat Socket.IO (read-only) dan menyimpan layout di SQLite sendiri.

## Jalankan
    cp .env.example .env     # isi KUMA_URL, KUMA_USERNAME, KUMA_PASSWORD, EDIT_PASSWORD
    docker compose up -d --build
    # buka http://localhost:8080

## Pindah server
Copy seluruh folder proyek (termasuk `data/` dan `.env`), lalu `docker compose up -d --build`.
State hanya ada di `data/` (map.db + background).

## Pakai
- **Multi map**: tab di atas; `+ map` di mode Edit. Tiap map punya node, link, dan background sendiri.
- Mode lihat: warna hijau/merah/kuning/biru sesuai status, klik node → buka monitor di Kuma.
- **Edit**: pilih monitor dari sidebar untuk ditaruh di map, drag untuk memindah, tombol *Link*
  lalu klik dua node untuk membuat/menghapus garis, *+ Label* untuk node tanpa monitor
  (dobel-klik untuk rename), *Background…* untuk gambar denah. Del = hapus pilihan.
- Disarankan buat akun Kuma khusus (tanpa 2FA) untuk service ini.
