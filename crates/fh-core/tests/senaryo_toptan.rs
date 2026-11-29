//! Muhasebeci günlük senaryoları — toplu işler ve fiyatlandırma ekseni.
//!
//! Toplu KDV/stopaj hesabı (satır listesi), zincirleme indirim, marj/emti
//! farkı, yüzde hesabı ve amortisman. Beklenen değerler yorumdaki elle hesaptan.

use fh_core::{Girdi, HesapSonucu, hesapla};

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

// ----------------------------------------------------------- Toplu hesap

#[test]
fn toptan_batch_karisik_oranli_faturalar() {
    // Satırlar: 1.000,00 @%20 → 1.200,00 | 2.500,00 @%10 → 2.750,00 |
    // 500,00 (varsayılan %20) → 600,00. Toplam matrah 4.000,00, KDV 550,00,
    // toplam sonuç 4.550,00.
    let g = Girdi {
        ek: vec!["1.000;20".into(), "2.500;10".into(), "500".into()],
        ..girdi("", "", "20")
    };
    let r = sonuc("batch", &g);
    assert_eq!(r.ana, "4550");
    assert_eq!(r.alt, "550");
    assert_eq!(satir(&r, "Geçerli satır"), "3");
    assert_eq!(satir(&r, "Toplam matrah"), "4000");
    assert_eq!(satir(&r, "Toplam vergi"), "550");
    assert_eq!(satir(&r, "1.000;20 → 1.200,00"), "1200");
}

#[test]
fn toptan_batch_stopaj_alt_modu() {
    // Stopaj alt modu: 10.000,00 brüt, %20 → kesinti 2.000,00, net 8.000,00.
    let g = Girdi {
        ek: vec!["10.000".into()],
        tevkifat_kod: "stopaj".into(),
        ..girdi("", "", "20")
    };
    let r = sonuc("batch", &g);
    assert_eq!(r.ana, "8000");
    assert_eq!(r.alt, "2000");
}

#[test]
fn toptan_batch_tevkifat_alt_modu() {
    // Tevkifat alt modu, 9/10: matrah 1.000,00 → KDV 200,00 → tevkifat 180,00,
    // satıcıya ödenen 1.020,00.
    let g = Girdi {
        ek: vec!["1.000".into()],
        tevkifat_kod: "tevkifat".into(),
        tevkifat_pay: 9,
        ..girdi("", "", "20")
    };
    let r = sonuc("batch", &g);
    assert_eq!(r.ana, "1020");
    assert_eq!(r.alt, "180");
    // Alt modda pay 1..10 dışıysa hiç hesap yapılmaz (sessiz "tevkifat yok" olmaz).
    let g = Girdi {
        ek: vec!["1.000".into()],
        tevkifat_kod: "tevkifat".into(),
        ..girdi("", "", "20")
    };
    assert_eq!(hesapla("batch", &g), None);
}

#[test]
fn toptan_batch_bozuk_satirlar_atlanir_sayilir() {
    // Geçersiz satırlar sessizce toplama katılmaz AMA geçerli sayısı raporlanır:
    // "abc;20" (harf), boş satır, "500;150" (%150 oran) atlanır; yalnız
    // 1.000,00 @%20 geçerli → 1.200,00 / KDV 200,00 / 1 geçerli satır.
    let g = Girdi {
        ek: vec![
            "abc;20".into(),
            "".into(),
            "500;150".into(),
            "1.000;20".into(),
        ],
        ..girdi("", "", "")
    };
    let r = sonuc("batch", &g);
    assert_eq!(r.ana, "1200");
    assert_eq!(r.alt, "200");
    assert_eq!(satir(&r, "Geçerli satır"), "1");
    // Hiç geçerli satır yoksa sonuç yok (0,00 uydurulmaz).
    let g = Girdi {
        ek: vec!["abc".into(), "500;150".into()],
        ..girdi("", "", "20")
    };
    assert_eq!(hesapla("batch", &g), None);
}

#[test]
fn toptan_batch_metin_blok_olarak_girilir() {
    // Arayüz satırları `birinci` içinde çok satırlı metin olarak da gönderebilir.
    let g = girdi("1.000;20\n2.500;10\n500", "", "20");
    let r = sonuc("batch", &g);
    assert_eq!(r.ana, "4550");
    assert_eq!(satir(&r, "Geçerli satır"), "3");
}

// -------------------------------------------------------- Zincir indirim

#[test]
fn toptan_discount_iki_kademeli_indirim() {
    // 2.000,00; %25 → 1.500,00; %10 → 1.350,00. Tasarruf 650,00;
    // etkin indirim = 650 / 2.000 × 100 = %32,50.
    let g = Girdi {
        ek: vec!["25".into(), "10".into()],
        ..girdi("2.000", "", "")
    };
    let r = sonuc("discount", &g);
    assert_eq!(r.ana, "1350");
    assert_eq!(r.alt, "650");
    assert_eq!(satir(&r, "Etkin İndirim"), "32.5");
    assert_eq!(satir(&r, "Adım 1 (%25)"), "1500");
}

#[test]
fn toptan_discount_tek_oran_ikinci_alandan() {
    // %33,33 indirim 900,00 üzerinde: 900 × 0,6667 = 600,03 (2 hane);
    // tasarruf 299,97; etkin indirim %33,33.
    let r = sonuc("discount", &girdi("900", "33,33", ""));
    assert_eq!(r.ana, "600.03");
    assert_eq!(r.alt, "299.97");
    assert_eq!(satir(&r, "Etkin İndirim"), "33.33");
}

#[test]
fn toptan_discount_bozuk_token_uyari_olur() {
    // "x" çözülemez: indirim uygulanmaz ama sessizce yutulmaz, Türkçe uyarı satırı
    // düşer; geçerli %20 hâlâ uygulanır → 1.000,00 → 800,00.
    let g = Girdi {
        ek: vec!["20".into(), "x".into()],
        ..girdi("1.000", "", "")
    };
    let r = sonuc("discount", &g);
    assert_eq!(r.ana, "800");
    let uyari = r
        .satirlar
        .iter()
        .find(|(k, _)| k.contains("geçersiz indirim"))
        .expect("uyarı satırı yok");
    assert!(uyari.1.contains('x'));
}

#[test]
fn toptan_discount_yuzde_yuz_ve_aralik_disi() {
    // %100 indirim: sonuç 0,00 (negatif fiyat yok).
    let g = Girdi {
        ek: vec!["100".into()],
        ..girdi("1.000", "", "")
    };
    assert_eq!(sonuc("discount", &g).ana, "0");
    // %150 indirim ve negatif oran hesap dışı.
    for oran in ["150", "-10"] {
        let g = Girdi {
            ek: vec![oran.into()],
            ..girdi("1.000", "", "")
        };
        assert_eq!(hesapla("discount", &g), None, "oran {oran} reddedilmeli");
    }
}

// -------------------------------------------------------- Marj / emtia

#[test]
fn toptan_margin_hedef_marj_25() {
    // Maliyet 750,00, hedef marj %25: satış = 750 / 0,75 = 1.000,00;
    // kâr 250,00; gerçek marj %25.
    let r = sonuc("margin", &girdi("750", "25", ""));
    assert_eq!(r.ana, "1000");
    assert_eq!(r.alt, "250");
    assert_eq!(satir(&r, "Gerçek Marj"), "25");
}

#[test]
fn toptan_margin_kdv_sonrasi_fiyat_kontrolu() {
    // Maliyet 800,00, hedef marj %20: satış 1.000,00; kâr 200,00.
    // (KDV hariç fiyattır; KDV eklemek için `kdv`/`fiyat` modu kullanılır.)
    let r = sonuc("margin", &girdi("800", "20", ""));
    assert_eq!(r.ana, "1000");
    assert_eq!(r.alt, "200");
}

#[test]
fn toptan_markup_kar_orani_20() {
    // Maliyet 750,00, kâr oranı %20: kâr 150,00; satış 900,00;
    // marj karşılığı = 150 / 900 × 100 = %16,6667.
    let r = sonuc("markup", &girdi("750", "20", ""));
    assert_eq!(r.ana, "900");
    assert_eq!(r.alt, "150");
    assert_eq!(satir(&r, "Marj Karşılığı"), "16.6667");
}

#[test]
fn toptan_markup_sifir_oran_fiyati_degistirmez() {
    // %0 kâr: satış = maliyet 1.250,00, kâr 0.
    let r = sonuc("markup", &girdi("1.250", "0", ""));
    assert_eq!((r.ana.as_str(), r.alt.as_str()), ("1250", "0"));
}

// ----------------------------------------------------------------- Yüzde

#[test]
fn toptan_percent_yirmi_yuzde_ve_degisim() {
    // "1.500,00'ün %20'si" = 300,00.
    // Değişim: (1.500 − 20) / 20 × 100 = %7.400. Ters hesap: 1.500 / 1,20 = 1.250,00.
    let r = sonuc("percent", &girdi("20", "1.500", ""));
    assert_eq!(r.ana, "300");
    assert_eq!(satir(&r, "Değişim %"), "7400");
    assert_eq!(satir(&r, "Ters Hesap"), "1250");
}

#[test]
fn toptan_percent_kesirli_yuzde_uc_ondalik() {
    // 1.000,50'nin %12,5'i = 125,0625 → sonuç satırı 125,06 (4 hane hesap, 2 hane gösterim).
    let r = sonuc("percent", &girdi("12,5", "1.000,5", ""));
    assert_eq!(r.ana, "125.0625");
    assert_eq!(satir(&r, "Sonuç"), "125.06");
}

#[test]
fn toptan_percent_sifir_taban_degisim_guvenli() {
    // Eski değer 0 iken yüzde değişim tanımsız: 0 döner (sonsuz/panic yok).
    let r = sonuc("percent", &girdi("0", "500", ""));
    assert_eq!(satir(&r, "Değişim %"), "0");
    assert_eq!(satir(&r, "Ters Hesap"), "500");
}

// ------------------------------------------------------------- Amortisman

#[test]
fn toptan_amortisman_normal_varsayilan_bes_yil() {
    // 120.000,00 maliyet, oran boş → 100/5 = %20/yıl → 24.000,00; 5 yılda 120.000,00.
    let r = sonuc("amortisman", &girdi("120.000", "", ""));
    assert_eq!(r.ana, "24000");
    assert_eq!(r.alt, "120000");
    assert_eq!(satir(&r, "Maliyet"), "120000");
    assert!(r.detay.contains("Normal"));
}

#[test]
fn toptan_amortisman_normal_on_yil_yuzde_on() {
    // 120.000,00, %10, 10 yıl → yıllık 12.000,00; toplam 120.000,00.
    let g = Girdi {
        yil: 10,
        ..girdi("120.000", "", "10")
    };
    let r = sonuc("amortisman", &g);
    assert_eq!(r.ana, "12000");
    assert_eq!(r.alt, "120000");
}

#[test]
fn toptan_amortisman_azalan_bakiyeler() {
    // 100.000,00, %20, azalan bakiyeler (çift oran), 5 yıl:
    // 40.000,00 → 24.000,00 → 14.400,00 → 8.640,00 → 5.184,00; toplam 92.224,00.
    let g = Girdi {
        ek: vec!["5".into(), "azalan".into()],
        ..girdi("100.000", "", "20")
    };
    let r = sonuc("amortisman", &g);
    assert_eq!(r.ana, "40000");
    assert_eq!(r.alt, "92224");
    assert!(r.detay.contains("Azalan bakiyeler"));
    assert_eq!(satir(&r, "Yıl 2 (kalan 36.000,00)"), "24000");
}

#[test]
fn toptan_amortisman_gecersiz_oran_reddedilir() {
    // %100 üstü amortisman oranı sessizce 0 üretmez.
    for oran in ["150", "-20"] {
        assert_eq!(
            hesapla("amortisman", &girdi("100.000", "", oran)),
            None,
            "oran {oran} reddedilmeli"
        );
    }
    // Maliyet okunamıyorsa hesap yok (bozuk gruplama sessiz sayıya dönmez).
    assert_eq!(hesapla("amortisman", &girdi("100.00.000", "", "20")), None);
}
