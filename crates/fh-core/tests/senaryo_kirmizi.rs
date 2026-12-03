//! KIRMIZI: ürün hataları. Düzeltme YAPILMADI; her test beklenen (doğru)
//! davranışı yazar ve bugünkü kodda düşer. Kapsam dışı bırakılmadı, ayrı
//! commit'te bırakıldı: rapor `vibe-ciktilar/fh-senaryo-rapor.md`.
//!
//! Hepsi muhasebecinin günlük kullanımında ulaşılabilir girdiler:
//! 1) oran alanına "%20" yazımı (Türkçe'de yaygın) KDV'yi 100 kat küçük hesaplıyor,
//! 2) çok büyük (yapıştırılmış) tutarda `Decimal` taşması panic atıyor — CONTRACT
//!    "bozuk girdi → None (panic yok)" diyor,
//! 3) gecikme modunda negatif gün `gun` alanından gelince sessizce 30 güne düşüyor.

use fh_core::{Girdi, hesapla};

fn girdi(birinci: &str, ikinci: &str, oran: &str) -> Girdi {
    Girdi {
        birinci: birinci.to_string(),
        ikinci: ikinci.to_string(),
        oran: oran.to_string(),
        ..Girdi::default()
    }
}

/// KIRMIZI: oran alanına "%20" yazan kullanıcı 200,00 KDV bekler; bugün 2,00
/// alıyor. `parse_tr("20%")` ifade değerlendiricisinde "bölü yüz" olarak
/// çözülüyor (0,20), `yuzde_gecerli` 0,20'yi geçerli sayıyor ve sonuç sessizce
/// 100 kat küçük çıkıyor. "%20" öneki ise reddediliyor — iki yazım iki farklı
/// davranış veriyor.
#[test]
fn kirmizi_oran_alaninda_yuzde_isareti_yuz_kat_sapma() {
    let r = hesapla("kdv", &girdi("1000", "", "20%")).expect("sonuç dönmeli");
    assert_eq!(
        r.ana, "200",
        "KIRMIZI: '20%' oranı 0,20 sayılıyor, KDV 200,00 yerine {} çıktı",
        r.ana
    );
    assert_eq!(r.alt, "1200", "KIRMIZI: toplam 1.200,00 olmalı");
}

/// DÜZELTİLDİ: 29 haneli (yapıştırılmış) tutar `parse_tr`'den geçiyor, sonra
/// `kdv` modunda eskiden `a * r` taşıp panic atıyordu. CONTRACT: "Bozuk girdi
/// → None (panic yok)". Aynı sınıf `stopaj`, `tevkifat`, `fiyat`, `donem`,
/// `batch`, `gecikme` içindeki çarpımlar da `checked_*`'a geçirildi — artık
/// hepsi taşmada panic atmadan `None` döner.
#[test]
fn kirmizi_cok_buyuk_tutar_panik_vermemeli() {
    let g = girdi("79228162514264337593543950335", "", "20");
    let onceki = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let sonuc = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| hesapla("kdv", &g)));
    std::panic::set_hook(onceki);
    match sonuc {
        Ok(deger) => assert_eq!(
            deger, None,
            "taşan tutar artık panic atmıyor ama None de dönmedi: {deger:?}"
        ),
        Err(_) => panic!("taşan tutarda hâlâ panic atılıyor, None beklenirdi"),
    }
}

/// KIRMIZI: gecikme modunda gün sayısı `gun` alanından negatif gelirse
/// `days < 0` koruması atlanıyor (0'dan büyük değil → varsayılan 30 gün) ve
/// hesap sessizce 30 günlük faiz üretiyor. Aynı değer `ek[0]` ile verilince
/// `None` dönüyor: iki yol aynı girdiye farklı cevap veriyor.
#[test]
fn kirmizi_gecikme_negatif_gun_sessizce_otuz_gun_olmamali() {
    let g = Girdi {
        gun: -5,
        ..girdi("1.000", "", "5")
    };
    let sonuc = hesapla("gecikme", &g);
    let ozet = sonuc.clone().map(|r| r.ana);
    assert_eq!(
        sonuc, None,
        "KIRMIZI: gün -5 iken 30 günlük faiz hesaplandı: {ozet:?}"
    );
}
