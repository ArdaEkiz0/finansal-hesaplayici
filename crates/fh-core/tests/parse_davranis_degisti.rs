//! DAVRANIŞ DEĞİŞTİ: tek sayı yolu tr-sayi'ye devredildi (dal mac/fh-trsayi).
//!
//! Bu dosya YALNIZ bilerek değişen girdileri içerir. Hepsi aynı sınıfta:
//! kanonik olmayan gruplama / bozuk biçim. Eski çözümleyici bunları sessizce
//! birleştirip yanlış (ya da uydurma) bir sayı üretiyordu; yenisi açık Türkçe
//! hata verir (`parse_tr` → `None`, `parse_tr_hata` → ileti).
//!
//! Korunan davranış `parse_karakterizasyon.rs` dosyasında kilitli.

use fh_core::{parse_tr, parse_tr_hata};

/// (girdi, ESKİ sessiz sonuç) — hepsi artık hata.
const DEGISEN: &[(&str, &str)] = &[
    // DAVRANIŞ DEĞİŞTİ: bozuk binlik gruplama ("234" + "56"), eskiden noktalar
    // silinip 123456 oluyordu — 100 kat sessiz hata.
    ("1.234.56", "123456"),
    // DAVRANIŞ DEĞİŞTİ: kanonik olmayan gruplama; eskiden 1234567.
    ("12.34.567", "1234567"),
    // DAVRANIŞ DEĞİŞTİ: kanonik olmayan gruplama; eskiden 123456.
    ("1.23.456", "123456"),
    // DAVRANIŞ DEĞİŞTİ: "10.5,50" — ondalık kısımdan önce tek haneli "binlik"
    // grubu; eskiden 105.50 diye tahmin ediliyordu.
    ("10.5,50", "105.50"),
    // DAVRANIŞ DEĞİŞTİ: tarih, sayı değil; eskiden 1112026 oluyordu.
    ("01.11.2026", "1112026"),
    // DAVRANIŞ DEĞİŞTİ: çift sondaki ayraç; eskiden 5 diye kırpılıyordu.
    ("5..", "5"),
];

#[test]
fn sessiz_yanlis_sayi_yerine_acik_turkce_hata() {
    for (girdi, eski) in DEGISEN {
        assert_eq!(
            parse_tr(girdi),
            None,
            "girdi {girdi:?} eskiden sessizce {eski} oluyordu, artık hata olmalı"
        );
        let ileti = parse_tr_hata(girdi).expect("Türkçe hata iletisi bekleniyordu");
        assert!(
            ileti.contains("gruplama"),
            "girdi {girdi:?}: ileti gruplamayı adlandırmalı, gelen: {ileti}"
        );
        // İleti girdinin kendisini taşır: kullanıcı hangi alanın bozuk olduğunu görür.
        assert!(
            ileti.contains(girdi),
            "girdi {girdi:?}: ileti girdiyi taşımalı, gelen: {ileti}"
        );
    }
}

/// Tr-sayi'nin Türkçe iletisi "gruplama" diyor ve eski sessiz sonucu andırmıyor;
/// bu, rapor tablosundaki "yeni davranış" sütununun kanıtı.
#[test]
fn hata_metni_ornegi() {
    assert_eq!(
        parse_tr_hata("1.234.56").as_deref(),
        Some(
            "Geçersiz binlik gruplama: '1.234.56' (ilk grup 1-3 hane, sonra tam 3 haneli gruplar olmalı)"
        )
    );
}

/// Değişmeyen komşular: aynı aileden olup sessizce doğru sonuç veren girdiler
/// hata vermez (kapsam genişlemesi olmadığının kanıtı).
#[test]
fn komsu_girdiler_etkilenmedi() {
    assert_eq!(parse_tr_hata("1.234"), None);
    assert_eq!(parse_tr_hata("1234.56"), None);
    assert_eq!(parse_tr_hata("0.001"), None);
    assert_eq!(parse_tr_hata("1,234.56"), None);
    assert_eq!(parse_tr_hata("5,"), None);
}
