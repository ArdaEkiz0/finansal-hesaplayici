//! Muhasebeci günlük senaryoları — faiz/kredi/döviz ekseni.
//!
//! Kredi taksiti (annüite), basit faiz, gecikme faizi, bileşik faiz ve döviz
//! çevrimi. Beklenen değerler yorumdaki elle hesaptan; 2 hane `ROUND_HALF_UP`
//! (efektif oran 4 hane).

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

// ----------------------------------------------------------------- Kredi

#[test]
fn finans_kredi_konut_aylik_15_12_ay() {
    // Aylık %1,5, 12 ay, anapara 100.000,00:
    //   q = 1,015^12 = 1,195618171461…
    //   taksit = 100.000 × 0,015 × q / (q − 1) = 1.793,427 / 0,195618 = 9.168,00
    //   toplam = 9.168,00 × 12 = 110.016,00; faiz = 110.016 − 100.000 = 10.016,00
    let g = Girdi {
        ay: 12,
        ..girdi("100.000", "", "1,5")
    };
    let r = sonuc("kredi", &g);
    assert_eq!(r.ana, "9168");
    assert_eq!(r.alt, "110016");
    assert_eq!(satir(&r, "Aylık taksit"), "9168");
    assert_eq!(satir(&r, "Toplam faiz"), "10016");
}

#[test]
fn finans_kredi_aylik_2_12_ay_kusuratli_taksit() {
    // Aylık %2, 12 ay, 10.000,00: q = 1,02^12 = 1,268241794…
    // taksit = 200 × 1,2682418 / 0,2682418 = 945,60; toplam 11.347,20; faiz 1.347,20.
    let g = Girdi {
        ay: 12,
        ..girdi("10.000", "", "2")
    };
    let r = sonuc("kredi", &g);
    assert_eq!(r.ana, "945.6");
    assert_eq!(r.alt, "11347.2");
    assert_eq!(satir(&r, "Toplam faiz"), "1347.2");
}

#[test]
fn finans_kredi_uc_ondalikli_aylik_oran() {
    // Aylık %2,5, 12 ay, 10.000,00 → taksit 974,87; toplam 11.698,44; faiz 1.698,44.
    let g = Girdi {
        ay: 12,
        ..girdi("10.000", "", "2,5")
    };
    let r = sonuc("kredi", &g);
    assert_eq!(r.ana, "974.87");
    assert_eq!(r.alt, "11698.44");
}

#[test]
fn finans_kredi_faizsiz_ve_vade_siniri() {
    // %0 faiz: taksit = 12.000 / 12 = 1.000,00; toplam = anapara; faiz 0.
    let g = Girdi {
        ay: 12,
        ..girdi("12.000", "", "0")
    };
    let r = sonuc("kredi", &g);
    assert_eq!((r.ana.as_str(), r.alt.as_str()), ("1000", "12000"));
    assert_eq!(satir(&r, "Toplam faiz"), "0");
    // Vade 1..360 dışında hesap yok; negatif faiz de yok.
    for ay in [0, 361, -12] {
        let g = Girdi {
            ay,
            ..girdi("10.000", "", "2")
        };
        assert_eq!(hesapla("kredi", &g), None, "vade {ay} reddedilmeli");
    }
    let g = Girdi {
        ay: 12,
        ..girdi("10.000", "", "-2")
    };
    assert_eq!(hesapla("kredi", &g), None);
}

// ------------------------------------------------------------- Basit faiz

#[test]
fn finans_basit_faiz_ticari_avans_90_gun() {
    // 50.000,00 × %24 / 100 × 90 / 365 = 12.000 × 0,246575 = 2.958,90; toplam 52.958,90.
    let g = Girdi {
        gun: 90,
        ..girdi("50.000", "", "24")
    };
    let r = sonuc("basitFaiz", &g);
    assert_eq!(r.ana, "2958.9");
    assert_eq!(r.alt, "52958.9");
    assert_eq!(satir(&r, "Faiz tutarı"), "2958.9");
}

#[test]
fn finans_basit_faiz_aylik_bir_ay() {
    // 10.000,00 × %36 × 30 / 365 = 3.600 × 0,0821918 = 295,89.
    let g = Girdi {
        gun: 30,
        ..girdi("10.000", "", "36")
    };
    assert_eq!(sonuc("basitFaiz", &g).ana, "295.89");
}

#[test]
fn finans_basit_faiz_gun_siniri() {
    // 1 gün geçerli, 0 ve 3.651 gün geçersiz (sessiz 0 üretilmez).
    let bir = Girdi {
        gun: 1,
        ..girdi("50.000", "", "24")
    };
    assert_eq!(sonuc("basitFaiz", &bir).ana, "32.88");
    for gun in [0, 3651, -1] {
        let g = Girdi {
            gun,
            ..girdi("50.000", "", "24")
        };
        assert_eq!(hesapla("basitFaiz", &g), None, "gün {gun} reddedilmeli");
    }
}

// --------------------------------------------------------- Gecikme faizi

#[test]
fn finans_gecikme_aylik_5_45_gun() {
    // 10.000,00 × %5 / 100 × 45 / 30 = 500 × 1,5 = 750,00; toplam 10.750,00.
    let g = Girdi {
        gun: 45,
        ..girdi("10.000", "", "5")
    };
    let r = sonuc("gecikme", &g);
    assert_eq!(r.ana, "750");
    assert_eq!(r.alt, "10750");
    assert_eq!(satir(&r, "Toplam (anapara + faiz)"), "10750");
}

#[test]
fn finans_gecikme_uc_ay_90_gun() {
    // 25.000,00 × %4,5 × 90 / 30 = 1.125 × 3 = 3.375,00.
    let g = Girdi {
        gun: 90,
        ..girdi("25.000", "", "4,5")
    };
    assert_eq!(sonuc("gecikme", &g).ana, "3375");
}

#[test]
fn finans_gecikme_gun_bos_ise_otuz_gun() {
    // Gün girilmezse 30 gün varsayılır: 1.000,00 × %5 = 50,00.
    let r = sonuc("gecikme", &girdi("1.000", "", "5"));
    assert_eq!(r.ana, "50");
    // Gün `ek[0]` alanından da gelebilir (kayıttan geri yükleme yolu).
    let g = Girdi {
        ek: vec!["10".into()],
        ..girdi("1.000", "", "5")
    };
    assert_eq!(sonuc("gecikme", &g).ana, "16.67");
    // Negatif gün: `ek[0]` yolunda reddedilir. `gun` alanındaki negatif değer ise
    // sessizce 30 güne düşüyor; bu ayrı dosyada `KIRMIZI` olarak duruyor.
    let g = Girdi {
        ek: vec!["-5".into()],
        ..girdi("1.000", "", "5")
    };
    assert_eq!(hesapla("gecikme", &g), None);
}

// -------------------------------------------------------------- Bileşik

#[test]
fn finans_compound_yillik_12_aylik_bilesik_5_yil() {
    // 10.000,00 × (1 + 0,12/12)^(12×5) = 10.000 × 1,01^60 = 18.166,97.
    // Faiz = 8.166,97; efektif = (18.166,97/10.000 − 1) × 100 = %81,6697.
    let g = Girdi {
        ek: vec!["5".into(), "12".into()],
        ..girdi("10.000", "12", "")
    };
    let r = sonuc("compound", &g);
    assert_eq!(r.ana, "18166.97");
    assert_eq!(r.alt, "8166.97");
    assert_eq!(satir(&r, "Efektif Oran"), "81.6697");
}

#[test]
fn finans_compound_yilda_bir_bilesik_3_yil() {
    // 50.000,00 × 1,24^3 = 50.000 × 1,906624 = 95.331,20; faiz 45.331,20;
    // efektif %90,6624.
    let g = Girdi {
        ek: vec!["3".into(), "1".into()],
        ..girdi("50.000", "24", "")
    };
    let r = sonuc("compound", &g);
    assert_eq!(r.ana, "95331.2");
    assert_eq!(r.alt, "45331.2");
    assert_eq!(satir(&r, "Efektif Oran"), "90.6624");
}

#[test]
fn finans_compound_sifir_yil_veya_sifir_bilesik_yok() {
    for (yil, freq) in [("0", "12"), ("5", "0"), ("-1", "12")] {
        let g = Girdi {
            ek: vec![yil.into(), freq.into()],
            ..girdi("10.000", "12", "")
        };
        assert_eq!(
            hesapla("compound", &g),
            None,
            "yıl {yil} / bileşik {freq} reddedilmeli"
        );
    }
}

// ---------------------------------------------------------------- Döviz

#[test]
fn finans_doviz_usd_den_tl_ye() {
    // 1.000,00 USD × 34,56 = 34.560,00 TL.
    let g = Girdi {
        ek: vec!["toTL".into()],
        tevkifat_kod: "USD".into(),
        ..girdi("1.000", "34,56", "")
    };
    let r = sonuc("doviz", &g);
    assert_eq!(r.ana, "34560");
    assert_eq!(satir(&r, "Kur (1 USD)"), "34.56");
    assert!(r.detay.contains("USD → TL"));
}

#[test]
fn finans_doviz_tl_den_usd_ye_ters() {
    // 34.560,00 TL / 34,56 = 1.000,00 USD.
    let g = Girdi {
        tevkifat_kod: "fromTL".into(),
        ..girdi("34.560", "34,56", "")
    };
    assert_eq!(sonuc("doviz", &g).ana, "1000");
}

#[test]
fn finans_doviz_dort_ondalikli_kur() {
    // 250,00 × 34,5612 = 8.640,30 TL (kur 4 hane korunur, sonuç 2 hane).
    let g = girdi("250", "34,5612", "");
    assert_eq!(sonuc("doviz", &g).ana, "8640.3");
}

#[test]
fn finans_doviz_kur_gecersiz_ise_sonuc_yok() {
    // Kur 0 veya negatif: bölme/çevrim anlamsız, sessiz 0 üretilmez.
    for kur in ["0", "-34,56"] {
        assert_eq!(
            hesapla("doviz", &girdi("100", kur, "")),
            None,
            "kur {kur} reddedilmeli"
        );
    }
    // Kur alanı bozuk yazılmışsa da sonuç yok; `parse_tr` hatası sessiz sayıya dönmez.
    assert_eq!(hesapla("doviz", &girdi("100", "34.56.12", "")), None);
    // Kur `oran` alanından da okunur (kayıttan geri yükleme): 1.000 × 34,56 = 34.560,00.
    assert_eq!(sonuc("doviz", &girdi("1000", "", "34,56")).ana, "34560");
}
