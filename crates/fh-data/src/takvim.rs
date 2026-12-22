//! Statik vergi takvimi — masaüstü offline. Kural: özel duyuru yoksa standart VUK süreleri.
//! Electron `src/data/takvim.ts` portu (4. dönem dahil; beyan günü 17).
//!
//! VUK md. 18: sürenin son günü tatile rastlarsa süre, tatili takip eden ilk iş gününün
//! mesai bitiminde biter. Cumartesi, Pazar, ulusal bayramlar ve dini bayram günleri tatil
//! sayılır; son günü bunlara denk gelen kayıt ilk iş gününe kaydırılır.
//!
//! Arife (yarım gün): süre kaymaz; VUK md. 18/3 gereği son günün tatil saatinde, yani
//! arifede saat 13.00'te biter. GİB'in ayrıca sirkülerle verdiği süre uzatmaları
//! (ör. VUK-199, Mayıs 2026) statik takvimde yer almaz.

use chrono::{Datelike, Duration, NaiveDate, Weekday};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TakvimKayit {
    pub id: String,
    pub ad: String,
    pub tip: String,
    /// ISO "2026-05-28"
    pub tarih: String,
    pub donemi: String,
    pub aciklama: String,
}

const AY_KISA: [&str; 13] = [
    "Aralık", "Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül",
    "Ekim", "Kasım", "Aralık",
];

fn iso(y: i32, m1: u32, gun: u32) -> String {
    format!("{y:04}-{m1:02}-{gun:02}")
}

fn artik_yil(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn ay_sonu(y: i32, m1: u32) -> u32 {
    match m1 {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if artik_yil(y) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

/// Her yıl aynı güne düşen ulusal bayram ve genel tatiller (ay, gün).
const SABIT_TATILLER: [(u32, u32); 7] = [
    (1, 1),   // Yılbaşı
    (4, 23),  // Ulusal Egemenlik ve Çocuk Bayramı
    (5, 1),   // Emek ve Dayanışma Günü
    (5, 19),  // Atatürk'ü Anma, Gençlik ve Spor Bayramı
    (7, 15),  // Demokrasi ve Millî Birlik Günü
    (8, 30),  // Zafer Bayramı
    (10, 29), // Cumhuriyet Bayramı
];

/// Dini bayramların ilk günü ve süresi (arife hariç), Diyanet takvimine göre.
/// (yıl, ay, gün, gün sayısı). Yeni yıllar Diyanet takvimi açıklandıkça eklenmeli;
/// tabloda olmayan yıllarda yalnızca hafta sonu ve sabit tatiller dikkate alınır.
const DINI_BAYRAMLAR: [(i32, u32, u32, i64); 12] = [
    (2024, 4, 10, 3), // Ramazan Bayramı
    (2024, 6, 16, 4), // Kurban Bayramı
    (2025, 3, 30, 3),
    (2025, 6, 6, 4),
    (2026, 3, 20, 3),
    (2026, 5, 27, 4),
    (2027, 3, 9, 3),
    (2027, 5, 16, 4),
    (2028, 2, 26, 3),
    (2028, 5, 5, 4),
    (2029, 2, 14, 3),
    (2029, 4, 24, 4),
];

/// O yılın dini bayram tarihleri tabloda var mı? Yoksa takvim yalnızca hafta sonu ve
/// sabit tatilleri dikkate alır; arayüz bunu kullanıcıya uyarı olarak gösterir.
pub fn bayram_tarihleri_var(yil: i32) -> bool {
    DINI_BAYRAMLAR.iter().any(|&(y, ..)| y == yil)
}

/// Dini bayram arifesi mi (yarım gün tatil, 13.00'ten sonra)?
pub fn arife_mi(t: NaiveDate) -> bool {
    DINI_BAYRAMLAR.iter().any(|&(y, m, g, _)| {
        NaiveDate::from_ymd_opt(y, m, g).is_some_and(|ilk| t + Duration::days(1) == ilk)
    })
}

/// Hafta sonu, sabit resmi tatil ya da dini bayram günü mü?
pub fn tatil_mi(t: NaiveDate) -> bool {
    if matches!(t.weekday(), Weekday::Sat | Weekday::Sun) {
        return true;
    }
    if SABIT_TATILLER.contains(&(t.month(), t.day())) {
        return true;
    }
    DINI_BAYRAMLAR.iter().any(|&(y, m, g, n)| {
        NaiveDate::from_ymd_opt(y, m, g).is_some_and(|ilk| t >= ilk && t < ilk + Duration::days(n))
    })
}

/// Tatil değilse tarihin kendisi, tatilse takip eden ilk iş günü.
pub fn ilk_is_gunu(mut t: NaiveDate) -> NaiveDate {
    while tatil_mi(t) {
        t += Duration::days(1);
    }
    t
}

const AY_UZUN: [&str; 12] = [
    "Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim",
    "Kasım", "Aralık",
];

/// Yasal son günü tatile göre kaydırıp kaydı üretir; kaydıysa açıklamaya not düşer.
fn kayit(
    id: String,
    ad: &str,
    tip: &str,
    (y, m1, gun): (i32, u32, u32),
    donemi: String,
    aciklama: String,
) -> TakvimKayit {
    let yasal = NaiveDate::from_ymd_opt(y, m1, gun).expect("takvim tarihi geçerli olmalı");
    let son = ilk_is_gunu(yasal);
    let aciklama = if son != yasal {
        format!(
            "{aciklama} (asıl son gün {} {} tatile denk geldiği için ilk iş gününe kaydı)",
            yasal.day(),
            AY_UZUN[yasal.month0() as usize]
        )
    } else {
        aciklama
    };
    let aciklama = if arife_mi(son) {
        format!("{aciklama} (arife: süre saat 13.00'te biter)")
    } else {
        aciklama
    };
    TakvimKayit {
        id,
        ad: ad.to_string(),
        tip: tip.to_string(),
        tarih: iso(son.year(), son.month(), son.day()),
        donemi,
        aciklama,
    }
}

fn donem_adi(m1: u32, y: i32) -> String {
    format!("{} {}", AY_KISA[m1 as usize], y)
}

/// Bir yılın tüm son gün kayıtları: her ay için takip eden dönemin beyanları.
fn kelimeleri_olustur(y: i32) -> Vec<TakvimKayit> {
    let mut out = Vec::new();
    for m1 in 1..=12u32 {
        let pm = m1 - 1;
        let py = if pm == 0 { y - 1 } else { y };
        let pm_ad = donem_adi(if pm == 0 { 12 } else { pm }, py);

        out.push(kayit(
            format!("kdv-{y}-{m1}"),
            "KDV Beyannamesi",
            "kdv",
            (y, m1, 28),
            pm_ad.clone(),
            format!("{pm_ad} KDV beyannamesi verilir ve KDV ödemesi yapılır"),
        ));

        out.push(kayit(
            format!("mpd-{y}-{m1}"),
            "Muhtasar & Prim Hizmet",
            "mpd",
            (y, m1, 26),
            pm_ad.clone(),
            format!("{pm_ad} gelir tevkifatı ve SGK prim beyannamesi"),
        ));

        out.push(kayit(
            format!("dv-{y}-{m1}"),
            "Damga Vergisi",
            "dV",
            (y, m1, 26),
            pm_ad.clone(),
            format!("{pm_ad} damga vergisi beyannamesi"),
        ));

        out.push(kayit(
            format!("babs-{y}-{m1}"),
            "Ba-Bs Formları",
            "babs",
            (y, m1, ay_sonu(y, m1)),
            pm_ad.clone(),
            format!("{pm_ad} Ba/Bs formu bilgileri"),
        ));

        // Geçici vergi: 3 aylık dönem sonu Mart/Haziran/Eylül/Aralık → beyan: 2 ay sonranın 17'si.
        // pm=0 (Aralık dönemi, m1=1) → 17 Şubat: 4. dönem 7566 sayılı Kanun'la geri geldi (2025 dönemi ve sonrası).
        if pm == 3 || pm == 6 || pm == 9 || pm == 0 {
            let beyan_ay = if m1 + 1 <= 12 { m1 + 1 } else { 1 };
            let beyan_yil = if beyan_ay == 1 { y + 1 } else { y };
            let ceyrek_ad = match pm {
                0 => format!("4. çeyrek (Ekim–Aralık) {py}"),
                3 => format!("1. çeyrek (Ocak–Mart) {py}"),
                6 => format!("2. çeyrek (Nisan–Haziran) {py}"),
                9 => format!("3. çeyrek (Temmuz–Eylül) {py}"),
                _ => String::new(),
            };
            out.push(kayit(
                format!("gvv-{beyan_yil}-{beyan_ay}"),
                "Geçici Vergi",
                "gVV",
                (beyan_yil, beyan_ay, 17),
                ceyrek_ad,
                "Geçici vergi beyannamesi; vergi beyandan itibaren 7 gün içinde ödenir".to_string(),
            ));
        }
    }
    out
}

/// Bugünden sonrası: sıralı yaklaşan takvim (bu yıl + gelecek yıl şablonu).
pub fn takvim_listesi(bugun: NaiveDate) -> Vec<TakvimKayit> {
    let y = bugun.year();
    let mut sablon = kelimeleri_olustur(y);
    sablon.extend(kelimeleri_olustur(y + 1));
    let bugun_key = iso(bugun.year(), bugun.month(), bugun.day());
    let mut out: Vec<TakvimKayit> = sablon
        .into_iter()
        .filter(|k| k.tarih.as_str() >= bugun_key.as_str())
        .collect();
    out.sort_by(|a, b| a.tarih.cmp(&b.tarih));
    out
}

/// Bugün ile tarih arasındaki gün farkı (negatif olabilir). Bozuk tarih → 0.
pub fn gun_kaldi(tarih: &str, bugun: NaiveDate) -> i32 {
    let t = NaiveDate::parse_from_str(tarih, "%Y-%m-%d")
        .ok()
        .or_else(|| {
            tarih
                .get(0..10)
                .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
        });
    match t {
        Some(d) => d.signed_duration_since(bugun).num_days() as i32,
        None => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn kdv_ayin_28inde() {
        let all = kelimeleri_olustur(2026);
        let k = all.iter().find(|k| k.id == "kdv-2026-4").unwrap();
        assert_eq!(k.tarih, "2026-04-28");
        assert_eq!(k.tip, "kdv");
        assert_eq!(k.donemi, "Mart 2026");
        assert!(!k.aciklama.contains("kaydı"));
    }

    #[test]
    fn kdv_kurban_bayramina_denk_gelirse_ilk_is_gunune_kayar() {
        // 28 Mayıs 2026 Kurban Bayramı 2. günü; 30-31 Mayıs hafta sonu → 1 Haziran Pazartesi.
        let all = kelimeleri_olustur(2026);
        let k = all.iter().find(|k| k.id == "kdv-2026-5").unwrap();
        assert_eq!(k.tarih, "2026-06-01");
        assert_eq!(k.donemi, "Nisan 2026");
        assert!(k.aciklama.contains("asıl son gün 28 Mayıs"));
    }

    #[test]
    fn arifede_sure_kaymaz_saat_13te_biter() {
        // 26 Mayıs 2026 Kurban arifesi (Salı): muhtasar süresi kaymaz, 13.00'te biter.
        let all = kelimeleri_olustur(2026);
        let k = all.iter().find(|k| k.id == "mpd-2026-5").unwrap();
        assert_eq!(k.tarih, "2026-05-26");
        assert!(k.aciklama.contains("arife: süre saat 13.00'te biter"));
        assert!(arife_mi(d("2026-05-26")));
        assert!(arife_mi(d("2027-03-08")));
        assert!(!arife_mi(d("2026-05-25")));
        // Arife olmayan sıradan bir son gün not almaz.
        let m = all.iter().find(|k| k.id == "mpd-2026-3").unwrap();
        assert!(!m.aciklama.contains("arife"));
    }

    #[test]
    fn bayram_tablosu_2024_2029() {
        for y in 2024..=2029 {
            assert!(bayram_tarihleri_var(y), "{y}");
        }
        assert!(!bayram_tarihleri_var(2030));
        assert!(tatil_mi(d("2028-05-08"))); // Kurban 4. gün (Pazartesi)
        assert!(tatil_mi(d("2029-02-14"))); // Ramazan 1. gün (Çarşamba)
        assert!(!tatil_mi(d("2029-02-13"))); // arife
        // 26 Nisan 2029 Kurban 3. günü → 30 Nisan Pazartesi.
        let all = kelimeleri_olustur(2029);
        assert_eq!(
            all.iter().find(|k| k.id == "mpd-2029-4").unwrap().tarih,
            "2029-04-30"
        );
    }

    #[test]
    fn hafta_sonu_pazartesiye_kayar() {
        // 28 Şubat 2027 Pazar → 1 Mart Pazartesi (KDV); 26 Haziran 2027 Cumartesi → 28 Haziran.
        let all = kelimeleri_olustur(2027);
        assert_eq!(
            all.iter().find(|k| k.id == "kdv-2027-2").unwrap().tarih,
            "2027-03-01"
        );
        assert_eq!(
            all.iter().find(|k| k.id == "mpd-2027-6").unwrap().tarih,
            "2027-06-28"
        );
    }

    #[test]
    fn sabit_resmi_tatil_kaydirir() {
        // 2027: 17 Mayıs Kurban 2. günü, 19 Mayıs hem bayram hem resmi tatil → 20 Mayıs Perşembe.
        let all = kelimeleri_olustur(2027);
        let g = all.iter().find(|k| k.id == "gvv-2027-5").unwrap();
        assert_eq!(g.tarih, "2027-05-20");
        // 29 Ekim 2027 Cuma (Cumhuriyet Bayramı) + hafta sonu → 1 Kasım Pazartesi.
        assert!(tatil_mi(d("2027-10-29")));
        assert_eq!(ilk_is_gunu(d("2027-10-29")), d("2027-11-01"));
    }

    #[test]
    fn tatil_mi_temel_durumlar() {
        assert!(!tatil_mi(d("2026-12-22"))); // Salı
        assert!(tatil_mi(d("2026-12-26"))); // Cumartesi
        assert!(tatil_mi(d("2026-12-27"))); // Pazar
        assert!(tatil_mi(d("2027-01-01"))); // Yılbaşı
        assert!(tatil_mi(d("2026-03-20"))); // Ramazan Bayramı 1. gün
        assert!(!tatil_mi(d("2026-03-19"))); // arife
        assert!(tatil_mi(d("2026-05-30"))); // Kurban 4. gün
        assert!(!tatil_mi(d("2026-06-01")));
        assert_eq!(ilk_is_gunu(d("2026-06-01")), d("2026-06-01"));
    }

    #[test]
    fn muhtasar_ayin_26sinda() {
        let all = kelimeleri_olustur(2026);
        let k = all.iter().find(|k| k.id == "mpd-2026-3").unwrap();
        assert_eq!(k.tarih, "2026-03-26");
    }

    #[test]
    fn damga_ayin_26sinda() {
        let all = kelimeleri_olustur(2026);
        let k = all.iter().find(|k| k.id == "dv-2026-8").unwrap();
        assert_eq!(k.tarih, "2026-08-26");
        assert_eq!(k.tip, "dV");
    }

    #[test]
    fn babs_artik_yil_subat_29() {
        let all = kelimeleri_olustur(2024);
        let k = all.iter().find(|k| k.id == "babs-2024-2").unwrap();
        assert_eq!(k.tarih, "2024-02-29");
    }

    #[test]
    fn babs_normal_yil_subat_28() {
        let all = kelimeleri_olustur(2023);
        let k = all.iter().find(|k| k.id == "babs-2023-2").unwrap();
        assert_eq!(k.tarih, "2023-02-28");
    }

    #[test]
    fn babs_otuz_bir_cekuyen_ay() {
        let all = kelimeleri_olustur(2026);
        let k = all.iter().find(|k| k.id == "babs-2026-8").unwrap();
        assert_eq!(k.tarih, "2026-08-31");
    }

    #[test]
    fn gecici_vergi_birinci_ceyrek_mayis_17() {
        let all = kelimeleri_olustur(2026);
        let g = all.iter().find(|k| k.id == "gvv-2026-5").unwrap();
        // 17 Mayıs 2026 Pazar → 18 Mayıs Pazartesi.
        assert_eq!(g.tarih, "2026-05-18");
        assert_eq!(g.donemi, "1. çeyrek (Ocak–Mart) 2026");
        assert_eq!(g.id, "gvv-2026-5");
    }

    #[test]
    fn gecici_vergi_dortuncu_ceyrek_subat_17() {
        let all = kelimeleri_olustur(2026);
        let g = all
            .iter()
            .find(|k| k.tip == "gVV" && k.tarih == "2026-02-17")
            .unwrap();
        assert_eq!(g.donemi, "4. çeyrek (Ekim–Aralık) 2025");
    }

    #[test]
    fn takvim_listesi_gecmisi_atar_ve_siralar() {
        let list = takvim_listesi(d("2026-05-20"));
        assert!(!list.is_empty());
        assert!(list.iter().all(|k| k.tarih.as_str() >= "2026-05-20"));
        for w in list.windows(2) {
            assert!(w[0].tarih <= w[1].tarih);
        }
        assert_eq!(list[0].tarih, "2026-05-26");
    }

    #[test]
    fn gun_kaldi_pozitif_ve_negatif() {
        assert_eq!(gun_kaldi("2026-05-28", d("2026-05-20")), 8);
        assert_eq!(gun_kaldi("2026-05-20", d("2026-05-28")), -8);
        assert_eq!(gun_kaldi("2026-05-20", d("2026-05-20")), 0);
    }

    #[test]
    fn gun_kaldi_bosuk_tarih() {
        assert_eq!(gun_kaldi("bozuk", d("2026-05-20")), 0);
    }

    #[test]
    fn yil_sonu_aralik_donemi_onceki_yili_gosterir() {
        let all = kelimeleri_olustur(2026);
        let k = all.iter().find(|k| k.id == "kdv-2026-1").unwrap();
        assert_eq!(k.donemi, "Aralık 2025");
    }
}
