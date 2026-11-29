//! Muhasebeci günlük senaryoları — girdi biçimleri, ifade değerlendirici ve yuvarlama.
//!
//! Kullanıcı Türkçe biçimde yazar (`1.234,56`, `%20` yerine `20`), sonucu TR
//! biçimde okur. Bozuk girdide sessiz sayı değil, adlandırılmış Türkçe hata gelir.

use fh_core::{Girdi, HesapSonucu, format_tr, hesapla, machine, parse_tr, parse_tr_hata};
use rust_decimal::Decimal;
use std::str::FromStr;

fn d(s: &str) -> Decimal {
    Decimal::from_str(s).unwrap()
}

fn girdi(birinci: &str, ikinci: &str, oran: &str) -> Girdi {
    Girdi {
        birinci: birinci.to_string(),
        ikinci: ikinci.to_string(),
        oran: oran.to_string(),
        ..Girdi::default()
    }
}

fn sonuc(mod_: &str, g: &Girdi) -> HesapSonucu {
    hesapla(mod_, g).unwrap_or_else(|| panic!("{mod_} None döndü: {g:?}"))
}

// ------------------------------------------------------ Türkçe sayı girdisi

#[test]
fn girdi_turkce_bicimler_cozulur() {
    // (yazılan, beklenen) — muhasebecinin günlük yazımı.
    let durumlar = [
        ("1.234,56", "1234.56"),
        ("1.000,5", "1000.5"),
        ("12,5", "12.5"),
        ("0,03", "0.03"),
        ("1.234.567,89", "1234567.89"),
        ("1.234", "1234"),         // tek başına nokta binlik ayraç
        ("1234.56", "1234.56"),    // makine biçimi de kabul
        ("1.234,567", "1234.567"), // 3 ondalık korunur (yuvarlama sonuçta)
        ("0", "0"),
        ("-1.234,56", "-1234.56"),
    ];
    for (yazilan, beklenen) in durumlar {
        assert_eq!(parse_tr(yazilan), Some(d(beklenen)), "girdi: {yazilan:?}");
    }
}

#[test]
fn girdi_bosluk_ve_susleme_davranisi() {
    // Baştaki/sondaki ve aradaki boşluk yok sayılır (kopyala-yapıştır).
    assert_eq!(parse_tr("  1.234,56  "), Some(d("1234.56")));
    assert_eq!(parse_tr("1 234,56"), Some(d("1234.56")));
    // Para birimi simgesi bu katmanın sözleşmesi dışında: sessiz sayıya dönmez.
    assert_eq!(parse_tr("₺1.234,56"), None);
    assert_eq!(parse_tr("1.234,56 TL"), None);
}

#[test]
fn girdi_uc_ondalikli_tutar_sonuca_yuvarlanir() {
    // 1.000,555 girilince makine biçiminde 3 hane korunur, sonuç 2 haneye iner.
    let r = sonuc("kdv", &girdi("1.000,555", "", "20"));
    assert_eq!(r.ana, "200.11");
    // Aynı değeri ifade olarak göndermek sonucu değiştirmez: 1.000,5 + 0,055.
    let r2 = sonuc("kdv", &girdi("1.000,5+0,055", "", "20"));
    assert_eq!(r2.ana, r.ana);
}

// ------------------------------------------------------------ TR gösterim

#[test]
fn girdi_format_tr_binlik_ve_kurus() {
    assert_eq!(format_tr(d("1234.56"), 2), "1.234,56");
    assert_eq!(format_tr(d("1000.5"), 2), "1.000,50");
    assert_eq!(format_tr(d("1234567.891"), 2), "1.234.567,89");
    assert_eq!(format_tr(d("-30"), 2), "-30,00");
    assert_eq!(format_tr(d("0"), 2), "0,00");
    assert_eq!(format_tr(d("1234567"), 0), "1.234.567");
}

#[test]
fn girdi_machine_bicimi_sondaki_sifirlari_atar() {
    // Sonuç alanları makine biçiminde saklanır; kuruş sıfırı taşınmaz.
    assert_eq!(machine(d("1234.560")), "1234.56");
    assert_eq!(machine(d("1200.00")), "1200");
    assert_eq!(machine(d("-30.00")), "-30");
    // "-0" gösterimi "0" olur (ekranda -0,00 çıkmaz).
    assert_eq!(machine(d("-0.0")), "0");
    assert_eq!(format_tr(d("-0.004"), 2), "0,00");
}

// ------------------------------------------------------ Yuvarlama kuralı

#[test]
fn girdi_yuvarlama_yarim_yukari() {
    // ROUND_HALF_UP: tam yarım kuruş yukarı (sıfırdan uzağa).
    assert_eq!(format_tr(d("1.005"), 2), "1,01");
    assert_eq!(format_tr(d("2.675"), 2), "2,68");
    assert_eq!(format_tr(d("-1.005"), 2), "-1,01");
    assert_eq!(format_tr(d("2.5"), 0), "3");
    // 0,001 gibi kuruş altı değer 0,00'a iner, "-0,00" üretilmez.
    assert_eq!(format_tr(d("0.001"), 2), "0,00");
}

#[test]
fn girdi_kdv_de_yuvarlama_yarim_yukari() {
    // 1.000,01 × %20 = 200,002 → 200,00; 1.000,03 × %20 = 200,006 → 200,01.
    assert_eq!(sonuc("kdv", &girdi("1.000,01", "", "20")).ana, "200");
    assert_eq!(sonuc("kdv", &girdi("1.000,03", "", "20")).ana, "200.01");
}

// -------------------------------------------------- İfade değerlendirici

#[test]
fn girdi_ifade_dort_islem_ve_parantez() {
    // Muhasebeci ara toplamı yazarak girer.
    assert_eq!(parse_tr("1.234,56+500"), Some(d("1734.56")));
    assert_eq!(parse_tr("(1.000+500)*2"), Some(d("3000")));
    assert_eq!(parse_tr("1.000,50-0,50"), Some(d("1000")));
    assert_eq!(parse_tr("2*(3+4)"), Some(d("14")));
    assert_eq!(parse_tr("-(-25)"), Some(d("25")));
    // Yüzde işareti "bölü yüz" demek: 10% → 0,10; 100+50% → 100,50.
    assert_eq!(parse_tr("10%"), Some(d("0.1")));
    assert_eq!(parse_tr("100+50%"), Some(d("100.5")));
    assert_eq!(parse_tr("1.000*1,20"), Some(d("1200")));
}

#[test]
fn girdi_ifade_keyfi_kod_kabul_etmez() {
    // Yalnız dört işlem/parantez/yüzde: değişken, fonksiyon, noktalı virgül yok.
    for girdi in [
        "alert(1)", "1;2", "a+b", "1<2", "2(3)", "1/0", "1**2", "(1+2",
    ] {
        assert_eq!(parse_tr(girdi), None, "ifade reddedilmeli: {girdi:?}");
        assert!(
            parse_tr_hata(girdi).is_some(),
            "hata iletisi yok: {girdi:?}"
        );
    }
}

// ------------------------------------------------------- Bozuk girdi hatası

#[test]
fn girdi_bozuk_gruplama_turkce_hata_verir() {
    // Eski sessiz davranış "1.234.56" → 123456 idi (100 kat hata). Artık hata.
    for bozuk in ["1.234.56", "12.50.000", "1.23.456"] {
        assert_eq!(parse_tr(bozuk), None, "girdi: {bozuk:?}");
        let ileti = parse_tr_hata(bozuk).expect("Türkçe ileti bekleniyordu");
        assert!(ileti.contains("gruplama"), "ileti: {ileti}");
        assert!(ileti.contains(bozuk), "ileti girdiyi taşımalı: {ileti}");
    }
}

#[test]
fn girdi_hata_iletileri_anlasilir() {
    // Boş alan, harf, simge ve geçersiz ifade ayrı ayrı adlandırılır.
    assert_eq!(parse_tr_hata("").as_deref(), Some("Boş girdi"));
    assert!(parse_tr_hata("abc").unwrap().contains("Geçersiz karakter"));
    assert!(
        parse_tr_hata("1.234,56 TL")
            .unwrap()
            .contains("Geçersiz karakter")
    );
    assert!(parse_tr_hata("1/0").unwrap().contains("Geçersiz ifade"));
    // Geçerli girdide hata yok.
    assert_eq!(parse_tr_hata("1.234,56"), None);
    assert_eq!(parse_tr_hata("100+50*2"), None);
}

#[test]
fn girdi_mod_adi_ve_bos_girdi_davranisi() {
    // Mod adı büyük/küçük harf ve boşluk duyarsız.
    let r = sonuc("KdV", &girdi("1000", "", "20"));
    assert_eq!(r.ana, "200");
    assert_eq!(sonuc(" kdv ", &girdi("1000", "", "20")).ana, "200");
    // Bilinmeyen mod ve tamamen boş girdi: panic yok, sonuç yok.
    assert_eq!(hesapla("kdv-hesapla", &girdi("1000", "", "20")), None);
    assert_eq!(hesapla("kdv", &Girdi::default()), None);
}
