//! Muhasebeci günlük senaryoları — fatura ekseni (KDV, tevkifat, etiket, dönem).
//!
//! Her testte beklenen değer, yorumda gösterilen elle hesaptan gelir; para
//! matematiği `Decimal` / `ROUND_HALF_UP`, 2 hane. Makine biçimi ile karşılaştırılır
//! (`"1234.56"`), kullanıcıya gösterim `format_tr` ile ayrıca doğrulanır.

use fh_core::{Girdi, HesapSonucu, format_tr, hesapla, parse_tr};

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

fn satir(r: &HesapSonucu, etiket: &str) -> String {
    r.satirlar
        .iter()
        .find(|(k, _)| k == etiket)
        .unwrap_or_else(|| panic!("satır yok: {etiket} — mevcut: {:?}", r.satirlar))
        .1
        .clone()
}

fn goster(v: &str) -> String {
    format_tr(parse_tr(v).unwrap(), 2)
}

// ------------------------------------------------------------------ KDV

#[test]
fn fatura_kdv_haric_20() {
    // 1.234,56 × %20 = 246,912 → 246,91 KDV; toplam 1.234,56 + 246,91 = 1.481,47.
    let r = sonuc("kdv", &girdi("1.234,56", "", "20"));
    assert_eq!(r.ana, "246.91");
    assert_eq!(r.alt, "1481.47");
    assert_eq!(satir(&r, "Toplam"), "1481.47");
    // Kullanıcıya aynı değerler TR biçiminde görünür.
    assert_eq!(goster(&r.ana), "246,91");
    assert_eq!(goster(&r.alt), "1.481,47");
}

#[test]
fn fatura_kdv_dahil_18_temiz_bolunur() {
    // 1.180,00 brüt içinde %18: net = 1180 / 1,18 = 1.000,00; KDV = 180,00.
    let mut g = girdi("1.180,00", "dahil", "18");
    let r = sonuc("kdv", &g);
    assert_eq!(r.ana, "180");
    assert_eq!(r.alt, "1000");
    // Bayrak `ek` içinde de kabul edilir (UI'ın kullandığı yol).
    g.ikinci.clear();
    g.ek = vec!["extract".into()];
    assert_eq!(sonuc("kdv", &g).alt, "1000");
}

#[test]
fn fatura_kdv_dahil_yuvarlama_kacagi_yok() {
    // 1.180,00 / 1,20 = 983,333… → net 983,33; KDV = 1.180,00 − 983,33 = 196,67.
    // Yuvarlanan iki parça toplamı girdiyi tutmalı (kuruş kaybolmaz).
    let r = sonuc("kdv", &girdi("1180", "dahil", "20"));
    assert_eq!(r.alt, "983.33");
    assert_eq!(r.ana, "196.67");
    let net = parse_tr(&r.alt).unwrap();
    let kdv = parse_tr(&r.ana).unwrap();
    assert_eq!(net + kdv, parse_tr("1180").unwrap());
}

#[test]
fn fatura_kdv_uc_ondalikli_matrah() {
    // 1.000,555 × %20 = 200,111 → 200,11; toplam 1.000,555 + 200,11 = 1.200,665 → 1.200,67.
    let r = sonuc("kdv", &girdi("1.000,555", "", "20"));
    assert_eq!(r.ana, "200.11");
    assert_eq!(r.alt, "1200.67");
}

#[test]
fn fatura_kdv_sifir_ve_yuzde_yuz() {
    // %0 KDV: vergi yok, toplam matrah.
    let r = sonuc("kdv", &girdi("1000", "", "0"));
    assert_eq!((r.ana.as_str(), r.alt.as_str()), ("0", "1000"));
    // %100 (sınır, geçerli): KDV = matrah; toplam 2 × matrah.
    let r = sonuc("kdv", &girdi("1000", "", "100"));
    assert_eq!((r.ana.as_str(), r.alt.as_str()), ("1000", "2000"));
    // Tutar 0: sonuç 0, bölme/None yok.
    let r = sonuc("kdv", &girdi("0", "", "20"));
    assert_eq!((r.ana.as_str(), r.alt.as_str()), ("0", "0"));
}

#[test]
fn fatura_kdv_negatif_duzeltme_kaydi() {
    // İade/ters kayıt: −1.000,00 × %20 = −200,00; toplam −1.200,00.
    let r = sonuc("kdv", &girdi("-1.000", "", "20"));
    assert_eq!(r.ana, "-200");
    assert_eq!(r.alt, "-1200");
}

#[test]
fn fatura_kdv_cok_buyuk_ama_tasmayan_tutar() {
    // 999.999.999.999.999,99 × %20 = 199.999.999.999.999,998 → 200.000.000.000.000,00.
    let r = sonuc("kdv", &girdi("999.999.999.999.999,99", "", "20"));
    assert_eq!(r.ana, "200000000000000");
    assert_eq!(r.alt, "1199999999999999.99");
}

#[test]
fn fatura_kdv_ifadeli_matrah() {
    // Matrah alanına dört işlem yazılabiliyor: (1.000 + 500) × 2 = 3.000; %20 → 600,00.
    let r = sonuc("kdv", &girdi("(1.000+500)*2", "", "20"));
    assert_eq!(r.ana, "600");
    assert_eq!(r.alt, "3600");
}

// -------------------------------------------------------------- Tevkifat

#[test]
fn fatura_tevkifat_9_10_kdv2() {
    // Matrah 10.000,00, KDV %20 → 2.000,00; tevkifat 9/10 → 1.800,00.
    // Satıcıya ödenen = 10.000 + 2.000 − 1.800 = 10.200,00.
    let mut g = Girdi {
        tevkifat_pay: 9,
        tevkifat_kod: "624".into(),
        ..girdi("10.000", "", "20")
    };
    let r = sonuc("tevkifat", &g);
    assert_eq!(r.ana, "1800");
    assert_eq!(r.alt, "10200");
    assert_eq!(satir(&r, "2 No'lu Beyan"), "1800");
    assert_eq!(satir(&r, "İşlem kodu"), "624");
    // Kod boşsa satır eklenmez, hesap değişmez.
    g.tevkifat_kod.clear();
    let r = sonuc("tevkifat", &g);
    assert!(r.satirlar.iter().all(|(k, _)| k != "İşlem kodu"));
    assert_eq!(r.ana, "1800");
}

#[test]
fn fatura_tevkifat_5_10_kdv10() {
    // Matrah 1.500,00, KDV %10 → 150,00; tevkifat 5/10 → 75,00.
    // Satıcıya ödenen = 1.500 + 150 − 75 = 1.575,00.
    let g = Girdi {
        tevkifat_pay: 5,
        ..girdi("1.500", "", "10")
    };
    let r = sonuc("tevkifat", &g);
    assert_eq!(r.ana, "75");
    assert_eq!(r.alt, "1575");
}

#[test]
fn fatura_tevkifat_uc_ondalikli_matrah() {
    // KDV = 1.000,555 × %20 = 200,111 → 200,11; tevkifat 9/10 = 180,099 → 180,10.
    // Satıcıya ödenen = 1.000,555 + 200,11 − 180,10 = 1.020,565 → 1.020,57.
    let g = Girdi {
        tevkifat_pay: 9,
        ..girdi("1.000,555", "", "20")
    };
    let r = sonuc("tevkifat", &g);
    assert_eq!(r.ana, "180.1");
    assert_eq!(r.alt, "1020.57");
}

#[test]
fn fatura_tevkifat_tam_devir_ve_pay_siniri() {
    // 10/10 tevkifat: KDV'nin tamamı beyan edilir, satıcıya yalnız matrah ödenir.
    let g = Girdi {
        tevkifat_pay: 10,
        ..girdi("1000", "", "20")
    };
    let r = sonuc("tevkifat", &g);
    assert_eq!((r.ana.as_str(), r.alt.as_str()), ("200", "1000"));
    // Pay 0 veya 11 geçersiz: sessizce "tevkifat yok" hesaplanmaz, sonuç yok.
    for pay in [0, 11, -1] {
        let g = Girdi {
            tevkifat_pay: pay,
            ..girdi("1000", "", "20")
        };
        assert_eq!(hesapla("tevkifat", &g), None, "pay {pay} reddedilmeli");
    }
}

// ---------------------------------------------------------------- Fiyat

#[test]
fn fatura_etiket_zincirleme_indirim_ve_kdv() {
    // Etiket 1.000,00; önce %10 → 900,00; sonra %5 → 855,00 matrah.
    // Tasarruf = 1.000 − 855 = 145,00. KDV %20 = 171,00; ödenecek 1.026,00.
    let g = Girdi {
        ek: vec!["10".into(), "5".into()],
        ..girdi("1.000", "", "20")
    };
    let r = sonuc("fiyat", &g);
    assert_eq!(r.ana, "1026");
    assert_eq!(r.alt, "171");
    assert_eq!(satir(&r, "Matrah"), "855");
    assert_eq!(satir(&r, "Tasarruf"), "145");
    assert_eq!(satir(&r, "Adım 2 (%5)"), "855");
}

#[test]
fn fatura_etiket_kdv_dahil_indirimli() {
    // Etiket 1.200,00 (KDV dahil), %10 indirim → 1.080,00 ödenecek matrah.
    // İçindeki KDV = 1.080 / 1,20 = 900,00 net; KDV = 180,00; ödenecek 900,00.
    let g = Girdi {
        ek: vec!["10".into()],
        ..girdi("1.200", "dahil", "20")
    };
    let r = sonuc("fiyat", &g);
    assert_eq!(r.ana, "900");
    assert_eq!(r.alt, "180");
    assert_eq!(satir(&r, "Matrah"), "1080");
    assert_eq!(satir(&r, "%20 KDV"), "180");
    assert!(r.detay.starts_with("Fiyat — KDV dahil etiket"));
}

// ----------------------------------------------------------- KDV kıyas

#[test]
fn fatura_kdv_dahil_haric_kiyasi() {
    // 1.180,00 üzerinde %18: dahil yorumda net = 1.000,00, KDV = 180,00.
    // Hariç yorumda KDV = 212,40, toplam = 1.392,40. Fark = 32,40.
    let r = sonuc("kdvCompare", &girdi("1180", "", "18"));
    assert_eq!(r.ana, "32.4");
    assert_eq!(r.alt, "1392.4");
    assert_eq!(satir(&r, "Dahilden Hariç Net"), "1000");
    assert_eq!(satir(&r, "Haricideki KDV"), "212.4");
}

// ---------------------------------------------------------------- Dönem

#[test]
fn fatura_donem_odenecek_kdv() {
    // Satış 100.000, alış 50.000, %20: hesaplanan 20.000, indirilecek 10.000,
    // devreden yok → ödenecek 10.000,00.
    let r = sonuc("donem", &girdi("100.000", "50.000", "20"));
    assert_eq!(r.ana, "10000");
    assert_eq!(satir(&r, "Ödenecek KDV"), "10000");
    assert_eq!(satir(&r, "Hesaplanan KDV"), "20000");
    assert_eq!(satir(&r, "İndirilecek KDV"), "10000");
}

#[test]
fn fatura_donem_devreden_kdv() {
    // Aynı dönem + önceki devreden 15.000: 20.000 − 10.000 − 15.000 = −5.000,
    // yani 5.000,00 devreder; satır "Devreden KDV" olur.
    let g = Girdi {
        ek: vec!["15.000".into()],
        ..girdi("100.000", "50.000", "20")
    };
    let r = sonuc("donem", &g);
    assert_eq!(r.ana, "5000");
    assert_eq!(satir(&r, "Devreden KDV"), "5000");
    assert_eq!(satir(&r, "Önceki devreden"), "15000");
}

#[test]
fn fatura_donem_iflas_eden_oran_reddedilir() {
    // %150 KDV yok: sessizce 0 üretilmez, sonuç yok.
    assert_eq!(hesapla("donem", &girdi("1000", "500", "150")), None);
}
