# Katkı Kılavuzu

Finansal Hesaplayıcı'ya katkı memnuniyetle karşılanır. Bu depo herkese açıktır; lütfen
[CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) kurallarına uy.

## Geliştirme ortamı

- Windows 10/11, Rust stable toolchain (proje edition 2024 kullanır).
- Depoyu klonla: `git clone https://github.com/ArdaEkiz0/finansal-hesaplayici.git`
- Çalışma dalı: `mac/<konu>` biçiminde konu dalı aç, `master`'a doğrudan push yapma.

## Test ve kalite kontrolleri

Her katkıdan önce şunların geçmesi gerekir:

```powershell
cargo test --workspace
cargo fmt --check
cargo clippy --workspace -- -D warnings
cargo build --release
```

## Kod stili

- Biçim: `cargo fmt` (elle biçimleme yapma).
- Lint: `cargo clippy` temiz olmalı.
- Para matematiğinde daima `rust_decimal::Decimal` ve `ROUND_HALF_UP`; arayüzde (`fh-ui`)
  formül yazma — tüm hesaplama `fh-core`, veri kuralları `fh-data` üzerinden (bkz. `CONTRACT.md`).
- Arayüz metinleri tamamen Türkçe; gösterim biçimi `1.234.567,89`.

## Commit ve pull request kuralları

- Her commit tek bir konuyu içermeli; commit mesajı Türkçe, kısa ve açıklayıcı olsun.
- PR açıklamasında değişiklikerin ne olduğunu ve testlerin nasıl çalıştırıldığını yaz.
- PR'lar en az bir incelemeden sonra `master`'a merge edilir.

## İyi ilk katkı fikirleri

Bu listeye fikir yaz (issue açma — dosyaya ekle):

- Yeni bir hesaplama modu önerisi (önce `fh-core` API'sine uyan bir formül, sonra `fh-ui` mod tanımı).
- Türkçe karakter ve biçim testleri: `parse_tr`/`format_tr` kenar durumları (ş, ğ, İ, binlik ayraçlar).
- Belge iyileştirmeleri: README/CONTRIBUTING okunabilirliği, eksik bölümler, bozuk bağlantılar.
- Hata mesajlarının ve boş durum metinlerinin Türkçeleştirilmesi/iyileştirilmesi.

## English (short)

See the commands above: run `cargo test --workspace`, `cargo fmt --check` and
`cargo clippy --workspace -- -D warnings` before opening a PR. Work on a `mac/<topic>`
branch, keep commits focused, write Turkish UI strings, and never put calculation
formulas in `fh-ui` — use the `fh-core`/`fh-data` APIs described in `CONTRACT.md`.
