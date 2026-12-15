# Kuma Map

**Peta jaringan live untuk [Uptime Kuma](https://github.com/louislam/uptime-kuma) v2** — taruh monitor di kanvas, sambungkan dengan garis, dan lihat statusnya berubah secara langsung. Mirip peta pada *The Dude*, tetapi datanya dari Uptime Kuma.

Berjalan sebagai **service terpisah** di samping Uptime Kuma dan hanya *membaca* dari Kuma, jadi instalasi dan source Uptime Kuma tidak diubah sama sekali.

🇬🇧 [Read in English](README.md)

![Ringkasan Kuma Map](docs/screenshots/overview.png)

## Fitur

- **Status live**: up / down / pending / maintenance / n/a, lengkap dengan response time di tiap node.
- **Multi map**: tiap map punya layout dan gambar background sendiri (mis. denah lantai). Tab menampilkan jumlah node DOWN per map.
- **Editor drag & drop**: pilih monitor dari daftar, buat link, node label bebas, 12 ikon garis, snap grid, pan dan zoom.
- **Masalah mudah terlihat**: perangkat down berwarna merah dan berkedip, link ke perangkat down merah putus-putus, dan panel *DOWN · all maps* langsung membawa ke node-nya.
- **Klik node** untuk membuka monitornya di Uptime Kuma.
- **Login wajib** untuk seluruh aplikasi (halaman, API, stream live, gambar), plus password tambahan opsional untuk mengedit.
- **Portabel**: satu container Docker kecil, satu-satunya state adalah folder `data/`.
- Tema terang/gelap (mengikuti sistem), UI Inggris/Indonesia (mengikuti bahasa browser).

![Mode edit](docs/screenshots/edit-mode.png)

<sub>Screenshot memakai data demo fiktif.</sub>

## Cara menjalankan

Syarat: Docker + Docker Compose, dan Uptime Kuma **v2** yang bisa dijangkau dari container.

### Cara 1 — image jadi, tanpa clone (disarankan)

Buat folder kosong berisi satu berkas `docker-compose.yml`:

```yaml
services:
  kuma-map:
    image: ghcr.io/nimdasx/uptime-kuma-ehc:latest   # multi-arch: amd64 + arm64
    container_name: kuma-map
    restart: unless-stopped
    ports:
      - "8080:8080"
    environment:
      KUMA_URL: https://kuma.example.com      # alamat Uptime Kuma
      KUMA_API_KEY: uk1_xxxxxxxx              # Uptime Kuma → Settings → API Keys
      APP_USERNAME: admin
      APP_PASSWORD: password-yang-panjang     # wajib (tulis $$ untuk tanda $ literal)
    volumes:
      - ./data:/data                          # semua state ada di sini
```

```bash
docker compose up -d
```

Buka <http://localhost:8080>, login, klik **Edit**, lalu tambahkan monitor dari daftar di kiri (**Add all to this map** menaruh semuanya sekaligus sebagai grid).

Untuk update: `docker compose pull && docker compose up -d`. Untuk menetapkan versi, pakai tag seperti `:0.4.1` alih-alih `:latest`. Map kamu tersimpan di `./data`.

### Cara 2 — build dari source

```bash
git clone https://github.com/nimdasx/uptime-kuma-ehc.git
cd uptime-kuma-ehc
cp .env.example .env     # lalu isi KUMA_URL, KUMA_API_KEY, APP_PASSWORD
docker compose up -d --build
```

> Aplikasi menolak start tanpa `APP_PASSWORD`. Jika memang tidak ingin ada login (mis. sudah di belakang SSO), set `AUTH_DISABLED=true`.

## Konfigurasi

Daftar variabel lengkap ada di [README bahasa Inggris](README.md#configuration) dan di `.env.example`. Yang utama: `KUMA_URL`, `KUMA_API_KEY` (atau `KUMA_USERNAME`/`KUMA_PASSWORD`), `APP_USERNAME`, `APP_PASSWORD`, opsional `EDIT_PASSWORD`, `POLL_SECONDS`, `PORT`.

Dengan API key, data dibaca lewat polling `/metrics` (tertunda hingga `POLL_SECONDS`; info grup monitor dan pesan error tidak tersedia). Dengan username/password, data dibaca lewat Socket.IO secara real time.

## Keamanan

- Semua halaman dan API wajib login; sesi memakai cookie `HttpOnly` + `SameSite=Strict`. Sesi disimpan di memori, jadi restart container mengeluarkan semua pengguna.
- Login gagal diperlambat dan dikunci sementara setelah 10 kali gagal dalam 5 menit (batas ini global, bukan per IP).
- **Gunakan HTTPS** bila dapat diakses di luar jaringan tepercaya (reverse proxy). Cookie otomatis diberi flag `Secure` jika proxy mengirim `X-Forwarded-Proto: https`.
- Satu akun bersama; belum ada peran per pengguna selain password edit opsional.

## Upgrade, backup, dan downgrade

**Upgrade**: tarik image baru (atau build ulang) lalu restart. Baca catatan *Migrasi* tiap rilis di [CHANGELOG.md](CHANGELOG.md) lebih dulu.

- Database menyimpan versi skema (`PRAGMA user_version`). Bila rilis baru mengubah skema, migrasi berjalan otomatis saat start, tiap langkah dalam satu transaksi (langkah yang gagal dibatalkan).
- **Sebelum migrasi apa pun, backup ditulis** ke `data/backups/` (`map.db.v<lama>-<tanggal>.bak`, ditambah berkas yang disentuh migrasi). 10 terakhir disimpan. Untuk memulihkan: hentikan container, salin berkas `.bak` ke `data/map.db` (hapus `map.db-wal` dan `map.db-shm` di sebelahnya).
- **Downgrade ditolak.** Jika database ditulis rilis yang lebih baru, rilis lama berhenti dengan pesan jelas dan tidak merusak map. Pulihkan dari backup bila memang harus kembali.
- Di produksi, pakai tag versi (mis. `:0.5.0`), bukan `:latest`.
- Rilis sebelum 0.5.0 belum punya penjaga downgrade; jangan jalankan pada database yang sudah disentuh rilis lebih baru.

**Pindah server**: semua state ada di `./data`. Hentikan container, salin folder itu beserta compose/`.env`, lalu jalankan di server baru.

## Pengembangan dan disclaimer

Lihat [README bahasa Inggris](README.md#development) dan [CHANGELOG.md](CHANGELOG.md). Kuma Map adalah proyek independen dan **tidak berafiliasi dengan Uptime Kuma**.

## Lisensi

[MIT](LICENSE) © 2026 nimdasx
