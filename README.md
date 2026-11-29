# Finansal Hesaplayıcı — Rust

[![Lisans: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![CI (Rust)](https://github.com/ArdaEkiz0/finansal-hesaplayici/actions/workflows/ci.yml/badge.svg)](https://github.com/ArdaEkiz0/finansal-hesaplayici/actions/workflows/ci.yml)

![Finansal Hesaplayıcı logosu](build/logo.png)

Türk mali hesaplamaları için sıfırdan Rust ile yazılmış, çevrimdışı çalışan Windows masaüstü
uygulaması. 20 hesaplama modu; tüm para matematiği `rust_decimal` ile ondalık hassasiyette,
`ROUND_HALF_UP` yuvarlama ile yapılır.

## Kimler için

Birincil kullanıcı: Türkçe konuşan SMMM'ler ve mali müşavirlik ofisleri — saniyeler içinde
KDV/stopaj/tevkifat hesabı yapan, aynı anda birden fazla mükellef dosyası açık çalışan kişiler.
İkincil kullanıcı: kendi muhasebesini yapan küçük işletme sahipleri.

## Özellikler

- **20 hesaplama modu** (5 grupta): KDV hesaplama, stopaj/tevkifat, KDV tevkifatı, fiyat
  etiketi, KDV karşılaştırma, zincirleme indirim, damga vergisi, emlak vergisi (KDV & Stopaj);
  marj/kâr oranı ile fiyat, yüzde, net→brüt (Kâr & Yüzde); bileşik faiz, gecikme faizi,
  amortisman (Faiz & Zaman); kredi taksiti, basit faiz (Faiz & Kredi); döviz çevirme, toplu
  hesaplama, dönem KDV (Diğer).
- Dönem arşivi ve yıllık özet, cari kartlar, vergi takvimi.
- E-fatura CSV içe aktarma, CSV dışa aktarma.
- Güvenli yedek al/yükle (sanitizasyonlu).
- Koyu / açık / sistem tema, A−/A+ yazı ölçeği (0.85–1.25).
- Ctrl+K komut paleti, daima üstte ayrı pencere widget, yazdırma.
- SHA-256 doğrulamalı, tek tıkla uygulama içi güncelleme (installer çalıştırmaz).

## Kurulum (Windows)

En son sürümü GitHub Releases üzerinden indir:

[https://github.com/ArdaEkiz0/finansal-hesaplayici/releases/latest](https://github.com/ArdaEkiz0/finansal-hesaplayici/releases/latest)

Her sürüm iki çalıştırılabilir dosya olarak yayınlanır: `kurulum.exe` (Inno Setup ile tek tık
kurulum) ve taşınabilir `portable.exe`. Ayrıca uygulama içi güncelleme için `update.zip` ve
`update.zip.sha256` eklenir.

## Kaynaktan derleme

Gereksinim: Rust stable (edition 2024).

```powershell
cargo build --release
.\target\release\Finansal Hesaplayici.exe
```

Kurulum paketi (isteğe bağlı, Inno Setup 6 gerektirir):

```powershell
& "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" "/DSurum=<Cargo.toml sürümü>" "Kurulum\FH_kurulum.iss"
```

## Test

```powershell
cargo test --workspace
```

400'den fazla test: tüm 20 mod, yedek/CSV/takvim/ayarlar, güncelleme bütünlüğü.

## Mimari

| Crate | İş |
|---|---|
| `fh-core` | 20 hesaplama modu, `rust_decimal` para matematiği, Türkçe biçim/para yazısı |
| `fh-data` | Vergi takvimi, dönem arşivi, yedek sanitizasyonu, CSV, e-fatura ayrıştırma |
| `fh-updater` | GitHub sürüm kontrolü, SHA-256 bütünlük, host allowlist |
| `fh-ui` | eframe/egui arayüz, tema, klavye, widget, yazdırma |

Ortak API sözleşmesi: `CONTRACT.md`. Tanıtım sayfası: `docs/index.html` (GitHub Pages).

## Güvenlik ve gizlilik

- Uygulama **çevrimdışı** çalışır; kullanıcı verisi yalnızca cihazda, `%APPDATA%` altında
  saklanır ve depoya/hiçbir yere gönderilmez.
- Güncellemeler GitHub releases üzerinden indirilir ve SHA-256 ile doğrulanır; allowlist dışı
  hostlar reddedilir. Güncelleme kontrolü Ayarlar → Hakkında'dan kapatılabilir; kapalıyken
  hiç ağ isteği yapılmaz.
- Yedek dosyaları dışa aktarılmadan önce sanitizasyondan geçer.
- Kod imzalama sertifikası olmadığı için Windows SmartScreen uyarısı görünebilir.
- Güvenlik açığı bildirmek için `SECURITY.md` dosyasına bak.

## Yol haritası

- Gömülü font: egui'nin gömülü yazı tipinin Türkçe glif uyumu (süs glif çakışmaları) iyileştirilecek.
- Dar ekran (<1040 px) düzeninin daha da iyileştirilmesi.
- Güncelleme öncesi otomatik yedek alma.

## Lisans

[MIT](LICENSE).

## Katkı

Katkı kuralları, geliştirme ortamı ve "iyi ilk katkı" fikirleri için [CONTRIBUTING.md](CONTRIBUTING.md)'ye
bak. Davranış kuralları: [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).

---

## English

**Finansal Hesaplayıcı** ("Financial Calculator") is an offline Windows desktop app written
in Rust for Turkish tax and finance calculations. It ships **20 calculation modes** (VAT,
withholding, VAT fraction, price tags, compound/simple interest, loan installments, stamp and
property tax, currency conversion, batch and period VAT), with all money math done in
`rust_decimal` (`ROUND_HALF_UP`). Built for freelance accountants (SMMM) and accounting offices.

- Download (Windows): [GitHub Releases](https://github.com/ArdaEkiz0/finansal-hesaplayici/releases/latest)
- Build from source: `cargo build --release` — tests: `cargo test --workspace`
- Fully offline: user data stays on the device (`%APPDATA%`); updates are SHA-256 verified
- License: [MIT](LICENSE) — contributions welcome, see [CONTRIBUTING.md](CONTRIBUTING.md)
