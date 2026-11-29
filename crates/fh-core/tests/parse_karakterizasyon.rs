//! Karakterizasyon testleri: `parse_tr` sözleşmesini tr-sayi entegrasyonundan
//! ÖNCE kilitler. Bu dosyadaki beklentiler eski (elle yazılmış) çözümleyicinin
//! gerçek çıktıları ölçülerek yazıldı; entegrasyondan sonra da aynen geçmelidir.
//!
//! Tek sayı yolunu tr-sayi'ye devrettikten sonra bilerek değişen girdiler bu
//! dosyada DEĞİL, `davranis_degisti` bölümünde (aynı dosya, ayrı test) durur.

use fh_core::parse_tr;
use rust_decimal::Decimal;
use std::str::FromStr;

fn d(s: &str) -> Decimal {
    Decimal::from_str(s).unwrap()
}

/// (girdi, beklenen) — tek sayı yolu, bugünkü davranış.
const TEK_SAYI: &[(&str, Option<&str>)] = &[
    ("1", Some("1")),
    ("0", Some("0")),
    ("1234", Some("1234")),
    ("1234,56", Some("1234.56")),
    ("1.234,56", Some("1234.56")),
    ("1.234", Some("1234")),
    ("1.000", Some("1000")),
    ("10.000", Some("10000")),
    ("1.234.567", Some("1234567")),
    ("1,234", Some("1.234")),
    ("578,612", Some("578.612")),
    ("12,5", Some("12.5")),
    ("0,5", Some("0.5")),
    ("0.5", Some("0.5")),
    ("0.001", Some("0.001")),
    ("0.01", Some("0.01")),
    ("0.0001", Some("0.0001")),
    ("0,001", Some("0.001")),
    ("000.123", Some("0.123")),
    ("1.2", Some("1.2")),
    ("1.2345", Some("1.2345")),
    ("1234.56", Some("1234.56")),
    ("12345.678", Some("12345.678")),
    ("1234567890.12", Some("1234567890.12")),
    ("100.000,5", Some("100000.5")),
    ("12.345.678", Some("12345678")),
    ("1,234.56", Some("1234.56")),
    ("100.000,50", Some("100000.50")),
    (".5", Some("0.5")),
    (",5", Some("0.5")),
    ("5,", Some("5")),
    ("5.", Some("5")),
    ("1.234,56,7", None),
    ("12,345,67", None),
    ("1e5", None),
    ("", None),
    ("   ", None),
    ("abc", None),
    ("-", None),
    (",", None),
    // Para birimi/süsleme bu katmanda yok: tr-sayi çözse bile fh sözleşmesi None.
    ("₺1.234,56", None),
    ("TL 1.234,56", None),
];

#[test]
fn tek_sayi_sozlesmesi_kilitli() {
    for (girdi, beklenen) in TEK_SAYI {
        let beklenen = beklenen.map(d);
        assert_eq!(parse_tr(girdi), beklenen, "girdi: {girdi:?}");
    }
}

/// İfade değerlendirici tr-sayi'ye DEVREDİLMEZ; bu yüzden bu satırlar
/// entegrasyondan sonra da bit bit aynı olmalı.
#[test]
fn ifade_yolu_kilitli() {
    assert_eq!(parse_tr("100+50*2"), Some(d("200")));
    assert_eq!(parse_tr("(100+50)*2"), Some(d("300")));
    assert_eq!(parse_tr("100-30-20"), Some(d("50")));
    assert_eq!(parse_tr("10/4"), Some(d("2.5")));
    assert_eq!(parse_tr("-30"), Some(d("-30")));
    assert_eq!(parse_tr("-(20+10)"), Some(d("-30")));
    assert_eq!(parse_tr("50%"), Some(d("0.5")));
    assert_eq!(parse_tr("200+10%"), Some(d("200.1")));
    assert_eq!(parse_tr("1.234,56+2"), Some(d("1236.56")));
    assert_eq!(parse_tr("10,5*2"), Some(d("21")));
    assert_eq!(parse_tr("-1.234,56"), Some(d("-1234.56")));
    // Parantez fh'de çarpma/negatif değil: ifade değerlendirici içinde gruplama.
    assert_eq!(parse_tr("(1.234,56)"), Some(d("1234.56")));
    // İfade içindeki token da tek sayı çözümleyicisini kullanır.
    assert_eq!(parse_tr("1.234,56+1,5"), Some(d("1236.06")));
}
