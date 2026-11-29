# Güvenlik Açığı Bildirimi

Finansal Hesaplayıcı'nın güvenliğini ciddiye alıyoruz. Bir güvenlik açığı bulursan lütfen
bunu herkese açık issue olarak yazma.

## Bildirim yolu

Güvenlik açıklarını **GitHub Security Advisories** üzerinden, özel (private) olarak bildir:

[https://github.com/ArdaEkiz0/finansal-hesaplayici/security/advisories/new](https://github.com/ArdaEkiz0/finansal-hesaplayici/security/advisories/new)

Bu sayede açık, publicationsa geçmeden önce düzeltme ve koordineli açıklama yapılabilir.

## Kapsam

- Uygulama çevrimdışı çalışır ve kullanıcı verisi cihazda (`%APPDATA%`) kalır.
- Güncelleme mekanizması (`fh-updater`) SHA-256 bütünlük doğrulaması kullanır ve yalnızca
  allowlist'teki hostlara (github.com, objects.githubusercontent.com) bağlanır.
- Yedek dosyaları dışa aktarılmadan önce sanitizasyondan geçer.

## Yanıt

Bildirimi aldıktan sonra en geç 7 gün içinde ilk geri dönüş yapılır; açığın doğrulanması,
düzeltmesi ve (gerekirse) koordineli duyurusu bu sayfa üzerinden izlenir.

---

## English (short)

Please report security vulnerabilities privately via
[GitHub Security Advisories](https://github.com/ArdaEkiz0/finansal-hesaplayici/security/advisories/new) —
do not open a public issue. You will receive an initial response within 7 days.
