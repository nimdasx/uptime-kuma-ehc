# Changelog

Format mengikuti [Keep a Changelog](https://keepachangelog.com/). Versi mengikuti `Cargo.toml`.

## [Unreleased]

### Ditambahkan
- `AGENTS.md` (minimalis): tiga aturan untuk agen AI (tanpa baris `Co-Authored-By` pada commit,
  tanpa hardcode, changelog wajib diperbarui sebelum commit); selebihnya menunjuk ke README.
- `CLAUDE.md` yang menunjuk ke `AGENTS.md`.

## [0.5.1] - 2026-12-15

### Diubah
- **Build image di GitHub Actions kini native per arsitektur** (amd64 di `ubuntu-latest`, arm64 di
  `ubuntu-24.04-arm`) lalu digabung menjadi satu tag multi-arch lewat job `merge`
  (`docker buildx imagetools create`). Sebelumnya arm64 dibangun lewat emulasi QEMU sehingga satu
  run memakan 30 menit lebih; sekarang hanya beberapa menit. Hasil bagi pengguna sama: satu tag
  yang bekerja di amd64 dan arm64.
- Run yang sedang menerbitkan dari `main` atau tag tidak lagi dibatalkan oleh push berikutnya
  (pembatalan otomatis hanya untuk pull request).
- `actions/checkout` dinaikkan ke v5 (Node 24).

## [0.5.0] - 2026-12-15

### Ditambahkan
- **Migrasi skema database bernomor** (`PRAGMA user_version`): tiap perubahan skema adalah satu
  migrasi yang berjalan berurutan saat start, masing-masing dalam transaksi (gagal = rollback).
  Migrasi yang ada (v1 baseline v0.1.0, v2 multi-map) dibungkus ulang dengan cara ini.
- **Backup otomatis sebelum migrasi** ke `data/backups/` (`map.db.v<lama>-<waktu>.bak`, dibuat
  dengan `VACUUM INTO` sehingga konsisten pada mode WAL, plus berkas yang disentuh migrasi);
  10 backup terakhir disimpan.
- **Penjaga downgrade**: database dengan versi skema lebih baru dari yang dikenal aplikasi ditolak
  dengan pesan jelas, bukan dirusak.
- Uji otomatis migrasi (`cargo test`): instalasi baru, migrasi dari fixture v0.1.0 (data dan
  background ikut, backup bisa dibuka), database 0.2-0.4 tanpa versi, penolakan database lebih
  baru, idempotensi, dan operasi map pada database hasil migrasi.
- Job `test` di GitHub Actions; build image kini menunggu uji lulus.
- `Cargo.lock` di-commit dan dipakai di Dockerfile untuk build yang dapat direproduksi.
- README: bagian "Upgrading, backups and downgrades".

### Migrasi
- Database 0.2-0.4 (tanpa penanda versi) dikenali otomatis sebagai v2: hanya penanda versi yang
  ditulis, **data tidak berubah dan tidak ada backup** (tidak ada migrasi yang perlu dijalankan).
- Database 0.1.0 dibackup lalu dimigrasi seperti sebelumnya (menjadi map "Utama").
- Setelah database ditulis rilis ini, rilis < 0.5.0 masih dapat membukanya (skema v2 sama dengan
  0.2-0.4) tetapi tidak punya penjaga downgrade; hindari mencampur versi.

### Diubah
- Gagal membuka/memigrasi database kini menghentikan aplikasi dengan pesan error (sebelumnya panic).

## [0.4.1] - 2026-12-15

### Ditambahkan
- **GitHub Actions** (`.github/workflows/docker.yml`): membangun image multi-arsitektur
  (linux/amd64 dan linux/arm64) dan menerbitkannya ke `ghcr.io/nimdasx/uptime-kuma-ehc` pada push
  ke `main` (tag `latest` dan `sha-…`) dan pada tag `v*` (tag `X.Y.Z` dan `X.Y`). Pull request
  hanya menguji bahwa image bisa dibangun, tanpa menerbitkan.
- `docker-compose.image.yml` untuk menjalankan image jadi tanpa build lokal.
- Panduan "Quick start" di README untuk menjalankan tanpa clone repo: cukup satu
  `docker-compose.yml` berisi image GHCR dan variabel `environment` (juga di `README.id.md`).

### Diketahui
- Package di GHCR bersifat privat saat pertama kali terbit; ubah ke publik lewat pengaturan
  package agar bisa di-pull tanpa login.
- Build arm64 berjalan lewat emulasi QEMU sehingga build pertama lambat (puluhan menit);
  build berikutnya memakai cache.
- Action dipin ke tag mayor (`@v4`, dst.), bukan ke SHA commit.

## [0.4.0] - 2026-12-15

### Ditambahkan
- **README bahasa Inggris** (`README.md`) dengan screenshot, tabel konfigurasi, perbandingan sumber
  data, catatan keamanan, dan disclaimer "tidak berafiliasi dengan Uptime Kuma". Versi Indonesia
  dipindah ke `README.id.md`.
- Screenshot di `docs/screenshots/` (terang, gelap, mode edit, multi map) dibuat dari data demo
  fiktif, bukan dari instalasi nyata.
- **UI dua bahasa**: Inggris (bawaan) dan Indonesia, mengikuti bahasa browser; paksa dengan
  `?lang=en` atau `?lang=id`. Berlaku juga untuk halaman login.
- Panel DOWN diberi label "all maps" bila ada lebih dari satu map.

- Lisensi **MIT** (`LICENSE`, field `license` di `Cargo.toml`, bagian License di README).

### Diubah
- **Bahasa bawaan UI kini Inggris** (sebelumnya Indonesia). Browser berbahasa Indonesia tetap
  mendapat UI Indonesia.
- Pesan error API, log server, komentar kode, dan `.env.example` diterjemahkan ke Inggris.
- `Fit` menyisakan ruang di bawah agar node tidak tertutup panel DOWN dan legenda; batas zoom
  otomatis diturunkan dari 1.5 ke 1.1 agar map kecil tidak terlalu besar.

## [0.3.0] - 2026-12-14

### Ditambahkan
- **Login wajib** untuk seluruh aplikasi: halaman, API, stream live (SSE), dan gambar background.
  Halaman `/login.html`, sesi lewat cookie `HttpOnly` + `SameSite=Strict` (30 hari, `Secure` bila
  di balik proxy HTTPS dengan `X-Forwarded-Proto`), tombol **Keluar**.
- Variabel `APP_USERNAME` (default `admin`) dan `APP_PASSWORD`.
- Pembatasan percobaan login: 10 gagal dalam 5 menit mengunci login sementara (HTTP 429);
  tiap kegagalan ditunda 1 detik. Perbandingan kredensial dilakukan constant-time.
- `EDIT_PASSWORD` tetap ada sebagai lapisan tambahan opsional khusus mode Edit.

### Diubah (breaking)
- Aplikasi **menolak start** bila `APP_PASSWORD` kosong. Untuk menonaktifkan login secara eksplisit
  (mis. sudah dilindungi reverse proxy/SSO) set `AUTH_DISABLED=true`.
- `/healthz` tetap terbuka (untuk healthcheck).

### Diketahui
- Sesi disimpan di memori: restart container mengeluarkan semua pengguna.
- Satu akun bersama; belum ada multi-user atau peran (hanya lihat vs edit).
- Kunci percobaan login bersifat global (bukan per IP), sehingga percobaan salah beruntun dapat
  menahan login sah selama maksimal 5 menit.

## [0.2.0] - 2026-12-14

### Ditambahkan
- **Multi map**: tab map di bawah header (muncul bila ada lebih dari satu map, atau saat mode
  Edit). Tiap map punya layout dan gambar background sendiri. Tab menampilkan jumlah node DOWN
  per map. Mode Edit: `+ map`, Ganti nama, Hapus map (map terakhir tidak bisa dihapus).
- Panel DOWN sekarang lintas map; klik item untuk pindah ke map-nya dan memusatkan node.
- Sidebar monitor: secara default hanya monitor yang belum ada di map mana pun; opsi
  "sertakan yang sudah ada di map lain". "Tambah semua" menaruh ke map yang sedang dibuka.
- Posisi pan/zoom diingat per map selama sesi; map terakhir yang dibuka diingat di browser.

### Diubah
- API: `PUT /api/layout` dan `/api/background` diganti `PUT /api/maps/:id/layout` dan
  `/api/maps/:id/background`; baru: `POST /api/maps`, `PUT|DELETE /api/maps/:id`.
  `GET /api/state` kini mengembalikan `maps[]` (berisi nodes dan links masing-masing).
- File background disimpan sebagai `data/background-<id>.bin`.

### Migrasi
- Otomatis saat start: data v0.1.0 (node, link, background) masuk ke map **"Utama"**.
  Tidak perlu tindakan; backup `data/` sebelum upgrade tetap disarankan.

### Diketahui / belum diuji
- Backend multi map dan migrasi sudah diuji lewat API (buat, ganti nama, hapus, simpan layout,
  tolak map terakhir, map tidak ada). UI tab/multi map belum sempat dilihat di browser.
- Urutan tab belum bisa diubah.

## [0.1.0] - 2026-12-14

Rilis awal (tahap 1): peta topologi live untuk Uptime Kuma v2, berjalan sebagai service
terpisah tanpa mengubah source Uptime Kuma.

### Ditambahkan
- **Backend Rust** (axum + SQLite) dengan satu container Docker; state hanya di `./data`
  (`map.db` + gambar background) sehingga mudah dipindah server.
- **Sumber data dari Uptime Kuma**
  - Mode API key (default bila `KUMA_API_KEY` diisi): polling `/metrics` tiap `POLL_SECONDS`
    (default 10 dtk) dengan Basic Auth. Dipakai karena Kuma 2.5.x belum menerima API key
    untuk Socket.IO.
  - Mode Socket.IO (read-only) dengan username/password (`KUMA_USERNAME`, `KUMA_PASSWORD`,
    opsional `KUMA_TOTP`), atau API key via header (`KUMA_MODE=socket`) untuk versi Kuma
    yang mendukungnya. Reconnect otomatis.
- **Peta**: satu map (tanpa submap), node monitor dan node label bebas, link antar node,
  gambar background (png/jpeg/webp/gif), 12 ikon garis, pan/zoom, snap grid 10px.
- **Status live** via SSE: up / down / pending / maintenance / n/a, ping di tiap node,
  link merah putus-putus bila salah satu ujungnya down, panel daftar DOWN, klik node
  untuk membuka monitor di Kuma.
- **Mode Edit**: sidebar monitor yang belum di map (+ filter, "Tambah semua"), inspector
  label dan ikon, alat Pilih/Link, pintasan `V` `L` `F` `Del` `Esc`.
- **Proteksi edit** opsional lewat `EDIT_PASSWORD` (token Bearer di memori server).
- `docker-compose.yml`, `Dockerfile` multi-stage, `.env.example`, `README.md`.
- Endpoint `/healthz` dan healthcheck container.

### Antarmuka
- Tampilan bergaya konsol operasi jaringan: monospace, sudut kotak, tema terang/gelap
  mengikuti sistem, tanpa emoji dan tanpa efek dekoratif.

### Diketahui / belum diuji
- Dengan mode `/metrics`: pesan error heartbeat dan info grup monitor tidak tersedia;
  pembaruan status tertunda hingga satu interval polling.
- Drag node, mode Link, dan upload background sudah dikodekan tetapi belum diuji lewat
  klik di browser; koneksi Socket.IO ke Kuma asli (username/password) hanya diuji dengan
  server tiruan.
- `EDIT_PASSWORD` kosong berarti siapa pun yang dapat membuka port dapat mengubah layout.
- Penyimpanan layout bersifat last-write-wins (belum ada penanganan edit bersamaan).

### Rencana
- Urutan tab bisa diatur; node "pintu" yang menaut ke map lain (map bertingkat).
- Tombol "Tambah semua" per kelompok; undo.
- Info grup monitor pada mode `/metrics`.
