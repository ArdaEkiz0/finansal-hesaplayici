//! Muhasebeci günlük senaryoları — bordro/kaynakta kesinti ekseni.
//!
//! Stopaj (brütten net ve netten brüt), netten brüte, damga vergisi ve emlak
//! vergisi. Beklenen değerler yorumdaki elle hesaptan; 2 hane `ROUND_HALF_UP`.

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

// --------------------------------------------------------------- Stopaj

#[test]
fn bordro_stopaj_brutten_net_kira() {
    // Brüt kira 12.500,00 × %20 = 2.500,00 kesinti; net ödenen 10.000,00.
    let r = sonuc("stopaj", &girdi("12.500", "", "20"));
    assert_eq!(r.ana, "2500");
    assert_eq!(r.alt, "10000");
    assert_eq!(satir(&r, "Net Ödenen"), "10000");
    assert_eq!(format_tr(parse_tr(&r.ana).unwrap(), 2), "2.500,00");
}

#[test]
fn bordro_stopaj_netten_brut() {
    // Ele geçen 8.000,00, stopaj %20: brüt = 8.000 / 0,80 = 10.000,00;
    // kesinti = 10.000 − 8.000 = 2.000,00.
    let mut g = girdi("8.000", "", "20");
    g.ek = vec!["netten".into()];
    let r = sonuc("stopaj", &g);
    assert_eq!(r.ana, "2000");
    assert_eq!(r.alt, "10000");
    assert_eq!(satir(&r, "Brüt"), "10000");
    // Aynı yön `tevkifat_kod` alanıyla da seçilebilir (UI geri yükleme yolu).
    let mut g = girdi("8.000", "", "20");
    g.tevkifat_kod = "reverse".into();
    assert_eq!(sonuc("stopaj", &g).alt, "10000");
}

#[test]
fn bordro_stopaj_yuzde_yuz_sinirinda_boldurme_yok() {
    // %100 stopajda net = 0; "netten" yönü tanımsız (0'a bölme) → sonuç yok.
    let r = sonuc("stopaj", &girdi("1000", "", "100"));
    assert_eq!((r.ana.as_str(), r.alt.as_str()), ("1000", "0"));
    let g = Girdi {
        ek: vec!["netten".into()],
        ..girdi("1000", "", "100")
    };
    assert_eq!(hesapla("stopaj", &g), None);
}

#[test]
fn bordro_stopaj_kesirli_oran_turkce_bicim() {
    // Brüt 9.750,50 × %15 = 1.462,575 → 1.462,58 kesinti; net 8.287,92.
    let r = sonuc("stopaj", &girdi("9.750,50", "", "15"));
    assert_eq!(r.ana, "1462.58");
    assert_eq!(r.alt, "8287.92");
    // Kesirli oran: brüt 4.000,00 × %17,5 = 700,00 kesinti; net 3.300,00.
    let r = sonuc("stopaj", &girdi("4.000", "", "17,5"));
    assert_eq!((r.ana.as_str(), r.alt.as_str()), ("700", "3300"));
}

// ------------------------------------------------------- Netten brüte

#[test]
fn bordro_netten_brute_on_bes() {
    // Net 8.500,00, stopaj %15: brüt = 8.500 / 0,85 = 10.000,00; stopaj 1.500,00.
    let r = sonuc("netBrut", &girdi("8.500", "", "15"));
    assert_eq!(r.ana, "10000");
    assert_eq!(r.alt, "1500");
    assert_eq!(satir(&r, "Net (girdiğiniz)"), "8500");
}

#[test]
fn bordro_netten_brute_kusuratli() {
    // Net 1.000,00, stopaj %20: brüt = 1.000 / 0,80 = 1.250,00; stopaj 250,00.
    let r = sonuc("netBrut", &girdi("1.000", "", "20"));
    assert_eq!((r.ana.as_str(), r.alt.as_str()), ("1250", "250"));
    // Net 1.001,00, stopaj %20: brüt = 1.251,25; stopaj = 250,25.
    let r = sonuc("netBrut", &girdi("1.001", "", "20"));
    assert_eq!((r.ana.as_str(), r.alt.as_str()), ("1251.25", "250.25"));
}

#[test]
fn bordro_netten_brute_oran_siniri() {
    // %100 ve üstü stopajda brüt tanımsız; negatif stopaj da reddedilir.
    for oran in ["100", "120", "-5"] {
        assert_eq!(
            hesapla("netBrut", &girdi("1000", "", oran)),
            None,
            "oran {oran} reddedilmeli"
        );
    }
    // %0 stopaj: brüt = net.
    let r = sonuc("netBrut", &girdi("1000", "", "0"));
    assert_eq!((r.ana.as_str(), r.alt.as_str()), ("1000", "0"));
}

// ---------------------------------------------------------- Damga vergisi

#[test]
fn bordro_damga_sozlesme_binde_948() {
    // 250.000,00 × 9,48‰ / 1000 = 2.370,00.
    let r = sonuc("damga", &girdi("250.000", "", "9,48"));
    assert_eq!(r.ana, "2370");
    assert_eq!(satir(&r, "Matrah"), "250000");
    // Detay metni oranı makine biçiminde taşır (rapora "gözlem" olarak yazıldı).
    assert!(r.detay.contains("9.48‰"), "detay: {}", r.detay);
}

#[test]
fn bordro_damga_kira_sozlesmesi_binde_113() {
    // Kira sözleşmesi: 12.500,00 × 1,13‰ / 1000 = 14,125 → 14,13 (yarım yukarı).
    let r = sonuc("damga", &girdi("12.500", "", "1,13"));
    assert_eq!(r.ana, "14.13");
}

#[test]
fn bordro_damga_sifir_oran_ve_bozuk_matrah() {
    // %0 oran: vergi 0, matrah korunur.
    let r = sonuc("damga", &girdi("100.000", "", "0"));
    assert_eq!((r.ana.as_str(), r.alt.as_str()), ("0", ""));
    // Bozuk matrah sessizce 0 sayılmaz.
    assert_eq!(hesapla("damga", &girdi("12.50.000", "", "9,48")), None);
    assert_eq!(hesapla("damga", &girdi("", "", "9,48")), None);
}

// ---------------------------------------------------------- Emlak vergisi

#[test]
fn bordro_emlak_konut_ve_isyeri() {
    // Konut: 250.000,00 × 2‰ / 1000 = 500,00.
    let r = sonuc("emlak", &girdi("250.000", "", "2"));
    assert_eq!(r.ana, "500");
    // İş yeri: aynı matrah × 4‰ / 1000 = 1.000,00.
    let r = sonuc("emlak", &girdi("250.000", "", "4"));
    assert_eq!(r.ana, "1000");
    // Arsa üç ondalıklı oran: 80.000,00 × 3,5‰ / 1000 = 280,00.
    let r = sonuc("emlak", &girdi("80.000", "", "3,5"));
    assert_eq!(r.ana, "280");
}

#[test]
fn bordro_emlak_bozuk_oran_reddedilir() {
    // Binde oranı okunamayan girdi sonuç üretmez (sessiz 0 yok).
    // Aynı aile: "2,5,0" çift ondalık ayracı, "abc" harf.
    assert_eq!(hesapla("emlak", &girdi("250.000", "", "2,5,0")), None);
    assert_eq!(hesapla("emlak", &girdi("250.000", "", "abc")), None);
}
