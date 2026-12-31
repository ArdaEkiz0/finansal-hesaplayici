//! 21 modun formülleri. Tüm para matematiği `Decimal`, yuvarlama HALF_UP.
//!
//! Girdi eşlemesi (bkz. CONTRACT.md):
//! - damga: birinci=matrah, oran=binde (‰) → matrah*oran/1000
//! - emlak: birinci=matrah, oran=binde (‰) → matrah*oran/1000
//! - kredi: birinci=anapara, oran=aylık %, ay=vade(1..360) → annüite taksiti
//! - basitFaiz: birinci=anapara, oran=yıllık %, gun=1..3650 → P*oran/100*gun/365
//! - netBrut: birinci=net, oran=stopaj %(0..100) → net/(1-oran/100)
//! - kdv: birinci=tutar, oran=KDV %, ikinci/ek="dahil"/"extract" bayrağı
//! - stopaj: birinci=brüt, oran=stopaj %, ek[0]="netten"/"reverse"
//! - tevkifat: birinci=matrah, oran=KDV %, tevkifat_pay=pay/10, tevkifat_kod=kod
//! - fiyat: birinci=etiket, oran=KDV %, ek=indirim oranları
//! - kdvCompare: birinci=tutar, oran=KDV %
//! - margin/markup: birinci=maliyet, ikinci=hedef oran
//! - discount: birinci=orijinal, ek=indirim oranları
//! - percent: birinci=yüzde, ikinci=değer
//! - compound: birinci=anapara, ikinci=yıllık %, ek[0]=yıl, ek[1]=yılda bileşme
//! - gecikme: birinci=anapara, ikinci=aylık %, gun=gün
//! - amortisman: birinci=maliyet, oran/ikinci=oran (boşsa 100/yıl), yil=yıl, ek[1]=method
//! - doviz: birinci=tutar, ikinci=kur, ek[0]/tevkifat_kod=yön (toTL|fromTL)
//! - batch: ek=satırlar, tevkifat_kod=alt mod, oran=varsayılan oran
//! - donem: birinci=satış, ikinci=aliş, oran=KDV %, ek[0]=devreden
//! - bordro: birinci=ücret, tevkifat_kod="net"→netten brüte (yoksa brütten nete),
//!   yil=2026|2027 (diğer → 2027), ay=1..12 (0 → 1), ek[0]=önceki aylar kümülatif GV matrahı
//!   (boşsa aynı ücretin önceki aylarda da ödendiği varsayılır)

use crate::format::{dp2, dp4, format_tr, machine, parse_tr};
use crate::{Girdi, HesapSonucu};
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::{Decimal, MathematicalOps};

fn dec(n: i64) -> Decimal {
    Decimal::from(n)
}

fn amount(s: &str) -> Option<Decimal> {
    parse_tr(s)
}

fn rate(g: &Girdi) -> Option<Decimal> {
    parse_tr(&g.oran).or_else(|| parse_tr(&g.ikinci))
}

/// Yüzde bazlı oranların (KDV, stopaj, indirim, amortisman…) makul aralığı.
/// Aralık dışı değer sessizce 0 üretmemeli; mod `None` döndürmeli.
fn yuzde_gecerli(r: Decimal) -> bool {
    r >= Decimal::ZERO && r <= dec(100)
}

fn flag(s: &str) -> bool {
    matches!(
        s.trim().to_lowercase().as_str(),
        "1" | "true"
            | "evet"
            | "extract"
            | "dahil"
            | "netten"
            | "reverse"
            | "ters"
            | "cikar"
            | "çıkar"
            | "-1"
    )
}

fn any_flag(g: &Girdi) -> bool {
    flag(&g.ikinci) || flag(&g.tevkifat_kod) || g.ek.iter().any(|s| flag(s))
}

fn ek(g: &Girdi, index: usize) -> Option<Decimal> {
    g.ek.get(index).and_then(|s| parse_tr(s))
}

/// ek içindeki indirim token'larını çözer. Çözülemeyen token'lar `gecersiz`
/// olarak döner; çağrıyan bunları döküme Türkçe uyarı satırı olarak ekler
/// (B07: geçersiz indirim sessizce düşürülmesin).
fn indirim_tokenlari(tokenlar: &[String]) -> (Vec<Decimal>, Vec<String>) {
    let mut gecerli = Vec::new();
    let mut gecersiz = Vec::new();
    for s in tokenlar {
        match parse_tr(s) {
            Some(d) => gecerli.push(d),
            None => gecersiz.push(s.clone()),
        }
    }
    (gecerli, gecersiz)
}

/// Geçersiz indirim token'ları için döküm uyarı satırı üretir.
fn uyari_satiri(gecersiz: &[String]) -> Option<(String, String)> {
    if gecersiz.is_empty() {
        None
    } else {
        Some(row_raw(
            "Uyarı: geçersiz indirim".to_string(),
            format!("uygulanmadı: {}", gecersiz.join(", ")),
        ))
    }
}

fn out(
    ana: Decimal,
    alt: Option<Decimal>,
    satirlar: Vec<(String, String)>,
    detay: String,
) -> HesapSonucu {
    HesapSonucu {
        ana: machine(ana),
        alt: alt.map(machine).unwrap_or_default(),
        satirlar,
        detay,
    }
}

fn row(label: impl Into<String>, value: Decimal) -> (String, String) {
    (label.into(), machine(dp2(value)))
}

fn row_raw(label: String, value: String) -> (String, String) {
    (label, value)
}

/// Zincirleme indirim: her adım bir önceki fiyattan hesaplanır.
fn chained(
    original: Decimal,
    discounts: &[Decimal],
) -> Option<(Decimal, Decimal, Vec<(Decimal, Decimal)>)> {
    // Her indirim 0..=100 aralığında olmalı; aksi halde zincir geçersiz.
    // Örn. %150 indirim negatif fiyat, %-10 indirim ise zam üretiyordu.
    if !discounts.iter().all(|&d| yuzde_gecerli(d)) {
        return None;
    }
    let mut price = original;
    let mut steps = Vec::with_capacity(discounts.len());
    for &d in discounts {
        price -= price * d / dec(100);
        let price = dp2(price);
        steps.push((d, price));
    }
    let price = dp2(price);
    Some((price, dp2(original - price), steps))
}

/// Üs alma. `rust_decimal`ın `powd`/`exp` metotları taşmada **panic** atar;
/// `checked_*` karşılıkları `None` döner. Ayrıca negatif taban ve tam sayı
/// üs için `powd` doğru işaretli sonucu verir (eski kod burada 0 döndürüyordu).
fn power(base: Decimal, exponent: Decimal) -> Option<Decimal> {
    if exponent.fract() != Decimal::ZERO || exponent.abs() > dec(1000) {
        // Kesirli üs VEYA büyük üs (örn. compound'ta freq*years > 1000):
        // pozitif taban için ln/exp ile hesapla. checked_* taşmada None döner;
        // eski kod gibi sessizce None/"0" üretip hesabı kaybetmeyelim.
        if base <= Decimal::ZERO {
            return None;
        }
        return base.checked_ln()?.checked_mul(exponent)?.checked_exp();
    }
    base.checked_powd(exponent)
}

pub(super) fn run(mod_: &str, g: &Girdi) -> Option<HesapSonucu> {
    match mod_.trim().to_ascii_lowercase().as_str() {
        "kdv" => kdv(g),
        "stopaj" => stopaj(g),
        "tevkifat" => tevkifat(g),
        "fiyat" => fiyat(g),
        "kdvcompare" => kdv_compare(g),
        "margin" => margin(g),
        "markup" => markup(g),
        "discount" => discount(g),
        "percent" => percent(g),
        "compound" => compound(g),
        "gecikme" => gecikme(g),
        "amortisman" => amortisman(g),
        "doviz" => doviz(g),
        "batch" => batch(g),
        "donem" => donem(g),
        "damga" => damga(g),
        "emlak" => emlak(g),
        "kredi" => kredi(g),
        "basitfaiz" => basit_faiz(g),
        "netbrut" => net_brut(g),
        "bordro" => bordro(g),
        _ => None,
    }
}

/// Damga vergisi: matrah × oran(‰) / 1000.
fn damga(g: &Girdi) -> Option<HesapSonucu> {
    let matrah = amount(&g.birinci)?;
    let oran = rate(g)?;
    let vergi = dp2(matrah.checked_mul(oran)?.checked_div(dec(1000))?);
    Some(out(
        vergi,
        None,
        vec![row("Damga vergisi", vergi), row("Matrah", matrah)],
        format!(
            "Damga vergisi — {}‰ × {} • Vergi {}",
            machine(oran),
            format_tr(matrah, 2),
            format_tr(vergi, 2)
        ),
    ))
}

/// Emlak vergisi: matrah × oran(‰) / 1000.
fn emlak(g: &Girdi) -> Option<HesapSonucu> {
    let matrah = amount(&g.birinci)?;
    let oran = rate(g)?;
    let vergi = dp2(matrah.checked_mul(oran)?.checked_div(dec(1000))?);
    Some(out(
        vergi,
        None,
        vec![row("Emlak vergisi", vergi), row("Matrah", matrah)],
        format!(
            "Emlak vergisi — {}‰ × {} • Vergi {}",
            machine(oran),
            format_tr(matrah, 2),
            format_tr(vergi, 2)
        ),
    ))
}

/// Kredi: aylık taksit = P·r·(1+r)^n / ((1+r)^n − 1); r==0 ise P/n.
/// r = aylık faiz/100, n = vade (ay, 1..360).
fn kredi(g: &Girdi) -> Option<HesapSonucu> {
    let principal = amount(&g.birinci)?;
    let oran = rate(g)?;
    let n = g.ay;
    if !(1..=360).contains(&n) {
        return None;
    }
    let n_dec = dec(n as i64);
    let r = oran.checked_div(dec(100))?;
    // r negatif olamaz; (1+r) <= 0 ise üs/ bölme tanımsız.
    if r < Decimal::ZERO {
        return None;
    }
    let taksit = if r.is_zero() {
        dp2(principal.checked_div(n_dec)?)
    } else {
        let bir_art_r = Decimal::ONE.checked_add(r)?;
        let us = power(bir_art_r, n_dec)?;
        let payda = us.checked_sub(Decimal::ONE)?;
        if payda.is_zero() {
            return None;
        }
        let raw = principal
            .checked_mul(r)?
            .checked_mul(us)?
            .checked_div(payda)?;
        dp2(raw)
    };
    let toplam = dp2(taksit.checked_mul(n_dec)?);
    let faiz = dp2(toplam.checked_sub(principal)?);
    Some(out(
        taksit,
        Some(toplam),
        vec![
            row("Aylık taksit", taksit),
            row("Toplam ödeme", toplam),
            row("Toplam faiz", faiz),
            row("Anapara", principal),
        ],
        format!(
            "Kredi — {} ay, aylık %{} • Taksit {}",
            n,
            machine(oran),
            format_tr(taksit, 2)
        ),
    ))
}

/// Basit faiz: faiz = P × yıllık%/100 × gün/365; gün 1..3650.
fn basit_faiz(g: &Girdi) -> Option<HesapSonucu> {
    let principal = amount(&g.birinci)?;
    let oran = rate(g)?;
    let gun = g.gun;
    if !(1..=3650).contains(&gun) {
        return None;
    }
    let gun_dec = dec(gun as i64);
    let faiz = dp2(principal
        .checked_mul(oran)?
        .checked_div(dec(100))?
        .checked_mul(gun_dec)?
        .checked_div(dec(365))?);
    let toplam = dp2(principal.checked_add(faiz)?);
    Some(out(
        faiz,
        Some(toplam),
        vec![
            row("Faiz tutarı", faiz),
            row("Anapara", principal),
            row("Toplam", toplam),
        ],
        format!(
            "Basit faiz — yıllık %{}, {} gün • Faiz {}",
            machine(oran),
            gun,
            format_tr(faiz, 2)
        ),
    ))
}

/// Netten brüte: brüt = net / (1 − stopaj%/100); 0 <= oran < 100.
fn net_brut(g: &Girdi) -> Option<HesapSonucu> {
    let net = amount(&g.birinci)?;
    let oran = rate(g)?;
    if oran < Decimal::ZERO || oran >= dec(100) {
        return None;
    }
    let divisor = Decimal::ONE.checked_sub(oran.checked_div(dec(100))?)?;
    if divisor.is_zero() {
        return None;
    }
    let brut = dp2(net.checked_div(divisor)?);
    let stopaj = dp2(brut.checked_sub(net)?);
    Some(out(
        brut,
        Some(stopaj),
        vec![
            row("Brüt tutar", brut),
            row("Stopaj", stopaj),
            row("Net (girdiğiniz)", net),
        ],
        format!(
            "Netten Brüt — %{} Stopaj • Brüt {} • Stopaj {}",
            machine(oran),
            format_tr(brut, 2),
            format_tr(stopaj, 2)
        ),
    ))
}

fn kdv(g: &Girdi) -> Option<HesapSonucu> {
    let a = amount(&g.birinci)?;
    let r = rate(g)?;
    if !yuzde_gecerli(r) {
        return None;
    }
    let extract = any_flag(g);
    let divisor = Decimal::ONE + r / dec(100);
    if divisor <= Decimal::ZERO {
        return None;
    }
    if extract {
        let net = dp2(a / divisor);
        let tax = dp2(a - net);
        Some(out(
            tax,
            Some(net),
            vec![
                row("% KDV", tax),
                row("Net Tutar", net),
                row("Brüt (girdiğiniz)", a),
            ],
            format!(
                "Dahilden Hariç — %{} KDV • KDV {} • Net {}",
                machine(r),
                format_tr(tax, 2),
                format_tr(net, 2)
            ),
        ))
    } else {
        let tax = dp2(a * r / dec(100));
        let total = dp2(a + tax);
        Some(out(
            tax,
            Some(total),
            vec![
                row("% KDV", tax),
                row("Net (girdiğiniz)", a),
                row("Toplam", total),
            ],
            format!(
                "Hariciden Dahil — %{} KDV • KDV {} • Toplam {}",
                machine(r),
                format_tr(tax, 2),
                format_tr(total, 2)
            ),
        ))
    }
}

fn stopaj(g: &Girdi) -> Option<HesapSonucu> {
    let gross = amount(&g.birinci)?;
    let r = rate(g)?;
    if !yuzde_gecerli(r) {
        return None;
    }
    let reverse = flag(&g.tevkifat_kod)
        || g.ek
            .iter()
            .any(|s| matches!(s.trim().to_lowercase().as_str(), "netten" | "reverse" | "1"));
    if reverse {
        let divisor = Decimal::ONE - r / dec(100);
        if divisor <= Decimal::ZERO {
            return None;
        }
        let brut = gross / divisor;
        let cut = dp2(brut - gross);
        Some(out(
            cut,
            Some(dp2(brut)),
            vec![
                row("% Kesinti", cut),
                row("Brüt", brut),
                row("Net (girdiğiniz)", gross),
            ],
            format!(
                "Netten Brüt — %{} Stopaj • Kesinti {}",
                machine(r),
                format_tr(cut, 2)
            ),
        ))
    } else {
        let cut = dp2(gross * r / dec(100));
        let net = dp2(gross - cut);
        Some(out(
            cut,
            Some(net),
            vec![
                row("% Kesinti", cut),
                row("Net Ödenen", net),
                row("Brüt (girdiğiniz)", gross),
            ],
            format!(
                "Brütten Net — %{} Stopaj • Kesinti {} • Net {}",
                machine(r),
                format_tr(cut, 2),
                format_tr(net, 2)
            ),
        ))
    }
}

fn tevkifat(g: &Girdi) -> Option<HesapSonucu> {
    let matrah = amount(&g.birinci)?;
    let oran = rate(g)?;
    if !yuzde_gecerli(oran) {
        return None;
    }
    let pay = g.tevkifat_pay;
    if !(1..=10).contains(&pay) {
        return None;
    }
    let kdv = dp2(matrah * oran / dec(100));
    let tev = dp2(kdv * dec(pay as i64) / dec(10));
    let saticiya = dp2(matrah + kdv - tev);
    let mut rows = vec![
        row("Matrah", matrah),
        row(format!("%{} KDV", machine(oran)), kdv),
        row(format!("Tevkifat ({pay}/10)"), tev),
        row("Satıcıya Ödenen", saticiya),
        row("2 No'lu Beyan", tev),
    ];
    if !g.tevkifat_kod.trim().is_empty() {
        rows.push(row_raw("İşlem kodu".to_string(), g.tevkifat_kod.clone()));
    }
    let code = if g.tevkifat_kod.is_empty() {
        String::new()
    } else {
        format!(" • Kod {}", g.tevkifat_kod)
    };
    Some(out(
        tev,
        Some(saticiya),
        rows,
        format!(
            "Tevkifat {pay}/10 — %{} KDV{code} • Tevkifat {} • Satıcıya {}",
            machine(oran),
            format_tr(tev, 2),
            format_tr(saticiya, 2)
        ),
    ))
}

fn fiyat(g: &Girdi) -> Option<HesapSonucu> {
    let etiket = amount(&g.birinci)?;
    let oran = rate(g)?;
    if !yuzde_gecerli(oran) {
        return None;
    }
    let extract = flag(&g.ikinci) || flag(&g.tevkifat_kod);
    // B07: çözülemeyen indirim token'ı sessizce atılmaz, uyarı satırı olur.
    let (discounts, gecersiz_indirimler) = indirim_tokenlari(&g.ek);
    let (matrah, saved, steps) = chained(etiket, &discounts)?;
    let divisor = Decimal::ONE + oran / dec(100);
    if divisor <= Decimal::ZERO {
        return None;
    }
    let (sonuc, tax, label) = if extract {
        let net = dp2(matrah / divisor);
        (net, dp2(matrah - net), "Ödenecek")
    } else {
        let tax = dp2(matrah * oran / dec(100));
        (dp2(matrah + tax), tax, "Toplam")
    };
    let mut rows = vec![
        row(label, sonuc),
        row("Etiket", etiket),
        row("Matrah", matrah),
    ];
    if !discounts.is_empty() {
        rows.push(row("Tasarruf", saved));
        for (i, (d, p)) in steps.iter().enumerate() {
            rows.push(row(&format!("Adım {} (%{})", i + 1, machine(*d)), *p));
        }
    }
    rows.push(row(format!("%{} KDV", machine(oran)), tax));
    if let Some(u) = uyari_satiri(&gecersiz_indirimler) {
        rows.push(u);
    }
    Some(out(
        sonuc,
        Some(tax),
        rows,
        format!(
            "Fiyat — {} • %{} KDV • {}",
            if extract {
                "KDV dahil etiket"
            } else {
                "KDV hariç matrah"
            },
            machine(oran),
            format_tr(sonuc, 2)
        ),
    ))
}

fn kdv_compare(g: &Girdi) -> Option<HesapSonucu> {
    let a = amount(&g.birinci)?;
    let oran = rate(g)?;
    if !yuzde_gecerli(oran) {
        return None;
    }
    let divisor = Decimal::ONE + oran / dec(100);
    if divisor <= Decimal::ZERO {
        return None;
    }
    let extract_net = dp2(a / divisor);
    let extract_tax = dp2(a - extract_net);
    let inject_tax = dp2(a * oran / dec(100));
    let inject_total = dp2(a + inject_tax);
    let diff = dp2(inject_tax - extract_tax);
    Some(out(
        diff,
        Some(inject_total),
        vec![
            row("Hariciden Dahil Toplam", inject_total),
            row("Dahilden Hariç Net", extract_net),
            row("Dahildeki KDV", extract_tax),
            row("Haricideki KDV", inject_tax),
            row("KDV Farkı", diff),
        ],
        format!(
            "Karşılaştırma — %{} • Dahil KDV {} • Hariç KDV {} • Fark {}",
            machine(oran),
            format_tr(extract_tax, 2),
            format_tr(inject_tax, 2),
            format_tr(diff, 2)
        ),
    ))
}

fn margin(g: &Girdi) -> Option<HesapSonucu> {
    let cost = amount(&g.birinci)?;
    let target = parse_tr(&g.ikinci).or_else(|| parse_tr(&g.oran))?;
    let divisor = Decimal::ONE - target / dec(100);
    if target >= dec(100) || target < Decimal::ZERO || divisor <= Decimal::ZERO {
        return Some(out(
            Decimal::ZERO,
            Some(Decimal::ZERO),
            vec![
                row("Satış Fiyatı", Decimal::ZERO),
                row("Maliyet", cost),
                row("Kâr", Decimal::ZERO),
            ],
            "Geçersiz hedef marj".to_string(),
        ));
    }
    let sp = dp2(cost / divisor);
    let profit = dp2(sp - cost);
    let mp = if sp.is_zero() {
        Decimal::ZERO
    } else {
        dp4(profit / sp * dec(100))
    };
    Some(out(
        sp,
        Some(profit),
        vec![
            row("Satış Fiyatı", sp),
            row("Maliyet", cost),
            row("Kâr", profit),
            row_raw("Gerçek Marj".to_string(), machine(mp)),
        ],
        format!("Satış Fiyatı — Marj: {}%", machine(mp)),
    ))
}

fn markup(g: &Girdi) -> Option<HesapSonucu> {
    let cost = amount(&g.birinci)?;
    let target = parse_tr(&g.ikinci).or_else(|| parse_tr(&g.oran))?;
    if target < Decimal::ZERO {
        return Some(out(
            dp2(cost),
            Some(Decimal::ZERO),
            vec![
                row("Satış Fiyatı", cost),
                row("Maliyet", cost),
                row("Kâr", Decimal::ZERO),
            ],
            "Negatif kâr oranı".to_string(),
        ));
    }
    let profit = dp2(cost * target / dec(100));
    let sp = dp2(cost + profit);
    let mp = if sp.is_zero() {
        Decimal::ZERO
    } else {
        dp4(profit / sp * dec(100))
    };
    Some(out(
        sp,
        Some(profit),
        vec![
            row("Satış Fiyatı", sp),
            row("Maliyet", cost),
            row("Kâr", profit),
            row_raw("Marj Karşılığı".to_string(), machine(mp)),
        ],
        format!("Satış Fiyatı — Kâr Oranı: {}%", machine(target)),
    ))
}

fn discount(g: &Girdi) -> Option<HesapSonucu> {
    let original = amount(&g.birinci)?;
    // B07: çözülemeyen indirim token'ı sessizce atılmaz, uyarı satırı olur.
    let (mut rates, gecersiz_indirimler) = indirim_tokenlari(&g.ek);
    if rates.is_empty() {
        rates.extend(parse_tr(&g.ikinci));
    }
    if rates.is_empty() {
        return None;
    }
    let (final_price, saved, steps) = chained(original, &rates)?;
    let effective = if original.is_zero() {
        Decimal::ZERO
    } else {
        dp4(saved / original * dec(100))
    };
    let mut rows = vec![
        row("Son Fiyat", final_price),
        row("Orijinal", original),
        row("Tasarruf", saved),
        row_raw("Etkin İndirim".to_string(), machine(effective)),
    ];
    for (i, (d, p)) in steps.iter().enumerate() {
        rows.push(row(&format!("Adım {} (%{})", i + 1, machine(*d)), *p));
    }
    if let Some(u) = uyari_satiri(&gecersiz_indirimler) {
        rows.push(u);
    }
    Some(out(
        final_price,
        Some(saved),
        rows,
        format!(
            "İndirimler: {} • Son fiyat {}",
            rates
                .iter()
                .map(|d| format!("%{}", machine(*d)))
                .collect::<Vec<_>>()
                .join(" → "),
            format_tr(final_price, 2)
        ),
    ))
}

fn percent(g: &Girdi) -> Option<HesapSonucu> {
    let p = amount(&g.birinci)?;
    let value = parse_tr(&g.ikinci).or_else(|| parse_tr(&g.oran))?;
    let of = dp4(value * p / dec(100));
    // TS calculatePercentChange(oldValue=p, newValue=value): (value−p)/|p|*100, p==0 koruması.
    let change = if p.is_zero() {
        Decimal::ZERO
    } else {
        dp2((value - p) / p.abs() * dec(100))
    };
    let reverse = if p.is_zero() || p == dec(-100) {
        dp2(value)
    } else {
        dp2(value / (p / dec(100) + Decimal::ONE))
    };
    Some(out(
        of,
        Some(change),
        vec![
            row("Sonuç", of),
            row_raw("Değişim %".to_string(), machine(change)),
            row("Ters Hesap", reverse),
        ],
        format!(
            "%{} × {} = {}",
            machine(p),
            format_tr(value, 2),
            format_tr(of, 2)
        ),
    ))
}

fn compound(g: &Girdi) -> Option<HesapSonucu> {
    let principal = amount(&g.birinci)?;
    let annual = parse_tr(&g.ikinci).or_else(|| parse_tr(&g.oran))?;
    let years = ek(g, 0).or_else(|| {
        if g.yil > 0 {
            Some(dec(g.yil as i64))
        } else {
            None
        }
    })?;
    if years <= Decimal::ZERO {
        return None;
    }
    let freq = ek(g, 1)
        .or_else(|| {
            if g.ay > 0 {
                Some(dec(g.ay as i64))
            } else {
                None
            }
        })
        .unwrap_or(dec(12));
    if freq <= Decimal::ZERO {
        return None;
    }
    let r = annual / dec(100);
    let n = freq;
    let base = Decimal::ONE.checked_add(r.checked_div(n)?)?;
    let factor = power(base, n.checked_mul(years)?)?;
    let fv = dp2(principal.checked_mul(factor)?);
    let interest = dp2(fv.checked_sub(principal)?);
    let effective = if principal.is_zero() {
        Decimal::ZERO
    } else {
        dp4(fv
            .checked_div(principal)?
            .checked_sub(Decimal::ONE)?
            .checked_mul(dec(100))?)
    };
    Some(out(
        fv,
        Some(interest),
        vec![
            row("Vade Sonu", fv),
            row("Ana Para", principal),
            row("Faiz", interest),
            row_raw("Efektif Oran".to_string(), machine(effective)),
        ],
        format!(
            "Vade Sonu — {} yıl, yılda {} bileşik • Faiz {}",
            machine(years),
            machine(freq),
            format_tr(interest, 2)
        ),
    ))
}

fn gecikme(g: &Girdi) -> Option<HesapSonucu> {
    let principal = amount(&g.birinci)?;
    let rate = parse_tr(&g.ikinci).or_else(|| parse_tr(&g.oran))?;
    let days = ek(g, 0)
        .or_else(|| {
            if g.gun > 0 {
                Some(dec(g.gun as i64))
            } else {
                None
            }
        })
        .unwrap_or(dec(30));
    if days < Decimal::ZERO {
        return None;
    }
    let interest = dp2(principal * rate / dec(100) * days / dec(30));
    let total = dp2(principal + interest);
    Some(out(
        interest,
        Some(total),
        vec![
            row("Gecikme Faizi", interest),
            row("Anapara", principal),
            row("Toplam (anapara + faiz)", total),
        ],
        format!(
            "Gecikme — %{} aylık, {} gün • Faiz {} • Toplam {}",
            machine(rate),
            machine(days),
            format_tr(interest, 2),
            format_tr(total, 2)
        ),
    ))
}

fn amortisman(g: &Girdi) -> Option<HesapSonucu> {
    let cost = amount(&g.birinci)?;
    let years = ek(g, 0)
        .and_then(|d| d.to_i32())
        .or(if g.yil > 0 { Some(g.yil) } else { None })
        .unwrap_or(5)
        .clamp(1, 50);
    let years_dec = dec(years as i64);
    let oran = parse_tr(&g.oran)
        .or_else(|| parse_tr(&g.ikinci))
        .unwrap_or(dec(100) / years_dec);
    if !yuzde_gecerli(oran) {
        return None;
    }
    let declining =
        g.ek.get(1)
            .map(|s| s.trim().eq_ignore_ascii_case("azalan"))
            .unwrap_or(false)
            || g.tevkifat_kod.trim().eq_ignore_ascii_case("azalan");
    let r = oran / dec(100);
    let annual = cost * r;
    let mut book = cost;
    let mut rows = Vec::new();
    let mut total = Decimal::ZERO;
    for y in 1..=years {
        let dep = if declining {
            (book * r * dec(2)).min(book)
        } else {
            annual.min(book)
        };
        if dep <= Decimal::ZERO {
            break;
        }
        book -= dep;
        let dep = dp2(dep);
        total += dep;
        rows.push((
            format!(
                "Yıl {y} (kalan {})",
                format_tr(dp2(book.max(Decimal::ZERO)), 2)
            ),
            machine(dep),
        ));
        if book <= Decimal::ZERO {
            break;
        }
    }
    let yearly = rows
        .first()
        .map(|r| parse_tr(&r.1).unwrap_or(Decimal::ZERO))
        .unwrap_or(Decimal::ZERO);
    let total = dp2(total);
    let mut out_rows = vec![
        row("Yıllık ayrılan", yearly),
        row("Toplam ayrılan", total),
        row("Maliyet", cost),
    ];
    out_rows.extend(rows);
    Some(out(
        yearly,
        Some(total),
        out_rows,
        format!(
            "Amortisman — {}, %{} • Yıllık {} • Toplam {}",
            if declining {
                "Azalan bakiyeler"
            } else {
                "Normal"
            },
            machine(oran),
            format_tr(yearly, 2),
            format_tr(total, 2)
        ),
    ))
}

fn doviz(g: &Girdi) -> Option<HesapSonucu> {
    let a = amount(&g.birinci)?;
    let kur = parse_tr(&g.ikinci).or_else(|| parse_tr(&g.oran))?;
    if kur <= Decimal::ZERO {
        return None;
    }
    let direction = g.ek.first().map(String::as_str).unwrap_or(&g.tevkifat_kod);
    let to_tl = !direction.trim().eq_ignore_ascii_case("fromTL")
        && !direction.trim().eq_ignore_ascii_case("TLden")
        && !direction.trim().eq_ignore_ascii_case("fromtl");
    let result = dp2(if to_tl { a * kur } else { a / kur });
    let currency = if g.tevkifat_kod.trim().is_empty() {
        "DÖVİZ"
    } else {
        g.tevkifat_kod.trim()
    };
    Some(out(
        result,
        Some(kur),
        vec![
            row("Sonuç", result),
            row("Girdi", a),
            row_raw(format!("Kur (1 {currency})"), machine(kur)),
        ],
        format!(
            "{currency} → TL ({}) • Kur {} • Sonuç {}",
            if to_tl { "alış" } else { "satış" },
            machine(kur),
            format_tr(result, 2)
        ),
    ))
}

fn batch(g: &Girdi) -> Option<HesapSonucu> {
    let mode = if g.tevkifat_kod.trim().is_empty() {
        "kdv".to_string()
    } else {
        g.tevkifat_kod.trim().to_ascii_lowercase()
    };
    // Doğrudan tevkifat modunda olduğu gibi pay 1..=10 dışındaysa sonuç üretilmez;
    // aksi halde örn. pay=0 sessizce "tevkifat yok" hesaplanırdı.
    if mode == "tevkifat" && !(1..=10).contains(&g.tevkifat_pay) {
        return None;
    }
    let default_rate = parse_tr(&g.oran);
    let lines: Vec<String> = if g.ek.is_empty() {
        g.birinci.lines().map(|s| s.to_string()).collect()
    } else {
        g.ek.clone()
    };
    let mut rows = Vec::new();
    let mut base_sum = Decimal::ZERO;
    let mut tax_sum = Decimal::ZERO;
    let mut main_sum = Decimal::ZERO;
    let mut valid = 0usize;
    for line in lines {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let (value_str, line_rate) = if let Some((a, b)) = line.split_once(';') {
            (a, parse_tr(b))
        } else if let Some((a, b)) = line.split_once('|') {
            (a, parse_tr(b))
        } else {
            (line, None)
        };
        let value = match parse_tr(value_str) {
            Some(v) => v,
            None => continue,
        };
        let r = match line_rate.or(default_rate) {
            Some(r) => r,
            None => continue,
        };
        if !yuzde_gecerli(r) {
            continue; // aralık dışı oran: satır yok sayılır, 0 üretilmez
        }
        valid += 1;
        base_sum += value;
        let (main, tax) = match mode.as_str() {
            "stopaj" => {
                let t = dp2(value * r / dec(100));
                (dp2(value - t), t)
            }
            "tevkifat" => {
                let kdv = dp2(value * r / dec(100));
                let t = dp2(kdv * dec(g.tevkifat_pay as i64) / dec(10));
                (dp2(value + kdv - t), t)
            }
            _ => {
                let t = dp2(value * r / dec(100));
                (dp2(value + t), t)
            }
        };
        tax_sum += tax;
        main_sum += main;
        rows.push((format!("{} → {}", line, format_tr(main, 2)), machine(main)));
    }
    if valid == 0 {
        return None;
    }
    rows.push(("Geçerli satır".to_string(), valid.to_string()));
    rows.push(row("Toplam matrah", dp2(base_sum)));
    rows.push(row("Toplam vergi", dp2(tax_sum)));
    rows.push(row("Toplam sonuç", dp2(main_sum)));
    Some(out(
        dp2(main_sum),
        Some(dp2(tax_sum)),
        rows,
        format!(
            "Toplu hesap ({mode}) — {valid} geçerli satır • Toplam {}",
            format_tr(dp2(main_sum), 2)
        ),
    ))
}

fn donem(g: &Girdi) -> Option<HesapSonucu> {
    let satis = amount(&g.birinci)?;
    let alis = amount(&g.ikinci).unwrap_or(Decimal::ZERO);
    let oran = parse_tr(&g.oran)?;
    if !yuzde_gecerli(oran) {
        return None;
    }
    let devreden = ek(g, 0)
        .or_else(|| parse_tr(&g.tevkifat_kod))
        .unwrap_or(Decimal::ZERO);
    let hesaplanan = dp2(satis * oran / dec(100));
    let indirilecek = dp2(alis * oran / dec(100));
    let net = dp2(hesaplanan - indirilecek - devreden);
    let odenecek = net >= Decimal::ZERO;
    let main = net.abs();
    Some(out(
        main,
        Some(devreden),
        vec![
            row(
                if odenecek {
                    "Ödenecek KDV"
                } else {
                    "Devreden KDV"
                },
                main,
            ),
            row("Satış matrahı", satis),
            row("Hesaplanan KDV", hesaplanan),
            row("Alış matrahı", alis),
            row("İndirilecek KDV", indirilecek),
            row("Önceki devreden", devreden),
        ],
        format!(
            "Dönem — %{} • {} • {}",
            machine(oran),
            if odenecek {
                "Ödenecek KDV"
            } else {
                "Devreden KDV"
            },
            format_tr(main, 2)
        ),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(birinci: &str, ikinci: &str, oran: &str) -> Girdi {
        Girdi {
            birinci: birinci.into(),
            ikinci: ikinci.into(),
            oran: oran.into(),
            ..Girdi::default()
        }
    }

    #[test]
    fn marj_gecersiz_hedef_aciklayici_mesaj_verir() {
        // Bilinçli davranış: marj (ve markup) sessiz None yerine açıklayıcı sonuç döner.
        for hedef in ["100", "120", "-5"] {
            let r = run("margin", &g("1000", hedef, "")).expect("sonuç beklenir");
            assert_eq!(r.detay, "Geçersiz hedef marj");
        }
        let r = run("markup", &g("1000", "-5", "")).expect("sonuç beklenir");
        assert_eq!(r.detay, "Negatif kâr oranı");
    }

    #[test]
    fn oran_araligi_disindaki_modlar_none() {
        // KDV: 0..=100 dışı
        assert_eq!(run("kdv", &g("1000", "", "-1")), None);
        assert_eq!(run("kdv", &g("1000", "", "101")), None);
        assert_eq!(run("kdvCompare", &g("1000", "", "150")), None);
        // Stopaj
        assert_eq!(run("stopaj", &g("1000", "", "-5")), None);
        assert_eq!(run("stopaj", &g("1000", "", "150")), None);
        // Tevkifat (KDV oranı)
        let mut tv = g("1000", "", "150");
        tv.tevkifat_pay = 5;
        assert_eq!(run("tevkifat", &tv), None);
        // Amortisman
        assert_eq!(run("amortisman", &g("1000", "", "-20")), None);
        assert_eq!(run("amortisman", &g("1000", "", "250")), None);
        // Dönem
        assert_eq!(run("donem", &g("1000", "500", "150")), None);
    }

    #[test]
    fn zincirleme_indirim_oran_araligi() {
        let mut d = g("1000", "", "");
        d.ek = vec!["-10".into()];
        assert_eq!(run("discount", &d), None);
        d.ek = vec!["120".into()];
        assert_eq!(run("discount", &d), None);
        let mut f = g("1000", "", "20");
        f.ek = vec!["101".into()];
        assert_eq!(run("fiyat", &f), None);
        f.ek = vec!["10".into()];
        f.oran = "150".into();
        assert_eq!(run("fiyat", &f), None);
        // Sınır değer (%100) geçerli olmalı.
        let mut ok = g("1000", "", "");
        ok.ek = vec!["100".into()];
        assert_eq!(run("discount", &ok).unwrap().ana, "0");
    }

    #[test]
    fn gecersiz_indirim_sessizce_dusurulmez_turkce_uyari_olur() {
        // B07: "1O" (sıfır yerine harf O) çözülemez; eskiden sessizce atılıyordu.
        let mut f = g("1000", "", "20");
        f.ek = vec!["10".into(), "1O".into()];
        let r = run("fiyat", &f).expect("geçerli indirimle sonuç dönmeli");
        let uyari = r
            .satirlar
            .iter()
            .find(|(k, _)| k.contains("geçersiz indirim"))
            .expect("B07: uyarı satırı eksik");
        assert!(uyari.1.contains("1O"), "uyarı token'ı içermeli: {uyari:?}");
        // Geçerli indirim hâlâ uygulanır: 1000 → %10 → 900 → %20 KDV → 1080.
        assert_eq!(r.ana, "1080");

        let mut d = g("1000", "", "");
        d.ek = vec!["20".into(), "x".into()];
        let r = run("discount", &d).unwrap();
        assert!(
            r.satirlar
                .iter()
                .any(|(k, v)| k.contains("geçersiz indirim") && v.contains("x"))
        );
        assert_eq!(r.ana, "800");
    }

    #[test]
    fn compound_buyuk_us_ln_exp_ile_hesaplanir() {
        // freq*years = 12*100 = 1200 > 1000: eski power() None döndürüyordu.
        let mut girdi = g("1000", "12", "");
        girdi.ek = vec!["100".into(), "12".into()];
        let r = run("compound", &girdi).expect("büyük üs sessizce kaybedilmemeli");
        assert_ne!(r.ana, "0");
        assert!(parse_tr(&r.ana).unwrap() > Decimal::ZERO);
    }

    #[test]
    fn batch_aralik_disi_oran_satiri_atlanir() {
        let mut girdi = g("", "", "150");
        girdi.ek = vec!["1000".into()];
        assert_eq!(run("batch", &girdi), None);
        girdi.ek = vec!["1000".into(), "1000;20".into()];
        let r = run("batch", &girdi).unwrap();
        assert_eq!(
            r.satirlar
                .iter()
                .find(|(k, _)| k == "Geçerli satır")
                .unwrap()
                .1,
            "1"
        );
    }

    fn degisim(birinci: &str, ikinci: &str) -> String {
        let g = Girdi {
            birinci: birinci.to_string(),
            ikinci: ikinci.to_string(),
            ..Girdi::default()
        };
        run("percent", &g)
            .unwrap()
            .satirlar
            .into_iter()
            .find(|(k, _)| k == "Değişim %")
            .unwrap()
            .1
    }

    #[test]
    fn yuzde_degisim_formulu() {
        // TS calculatePercentChange(old=p=20, new=value=500) → (500-20)/|20|*100
        assert_eq!(degisim("20", "500"), "2400");
        assert_eq!(degisim("500", "20"), "-96");
        assert_eq!(degisim("-20", "-30"), "-50");
    }

    #[test]
    fn yuzde_degisim_p_sifir_korumasi() {
        assert_eq!(degisim("0", "500"), "0");
    }
}

// ------------------------------------------------------------------ Bordro

/// Bir yılın bordro parametreleri. Oranlar yüzde, damga binde.
struct BordroYili {
    yil: i32,
    /// Brüt asgari ücret (aylık).
    asgari_brut: &'static str,
    /// SGK prime esas kazanç üst sınırı (aylık).
    sgk_tavan: &'static str,
    /// Ücret gelirleri tarifesi dilim üst sınırları (yıllık, kümülatif matrah).
    dilimler: [&'static str; 4],
    /// Resmî Gazete'de yayımlanmış mı? false → sonuçta "tahminî" uyarısı.
    resmi: bool,
}

const BORDRO_2026: BordroYili = BordroYili {
    yil: 2026,
    asgari_brut: "33030.00",
    sgk_tavan: "297270.00",
    dilimler: ["190000", "400000", "1500000", "5300000"],
    resmi: true,
};

/// 2027: asgari ücret Asgari Ücret Tespit Komisyonu'nun 22.12.2026 kararıyla brüt
/// 42.966,00 TL (net 36.521,10 TL), SGK tavanı bunun 9 katı. Tarife: Gelir Vergisi
/// Genel Tebliği Seri No 337 (RG 31.12.2026, 33477 5. mükerrer), ücret gelirleri.
const BORDRO_2027: BordroYili = BordroYili {
    yil: 2027,
    asgari_brut: "42966.00",
    sgk_tavan: "386694.00",
    dilimler: ["240000", "500000", "1900000", "6700000"],
    resmi: true,
};

const TARIFE_ORANLARI: [i64; 5] = [15, 20, 27, 35, 40];
const SGK_ISCI: i64 = 14; // %
const ISSIZLIK_ISCI: i64 = 1; // %
const SGK_ISVEREN_BINDE: i64 = 2175; // %21,75 (teşviksiz) → onbinde
const ISSIZLIK_ISVEREN: i64 = 2; // %
const DAMGA_ONBINDE: i64 = 759; // binde 7,59 → yüz binde 759

fn d(s: &str) -> Decimal {
    s.parse().expect("bordro sabiti geçerli")
}

/// Kümülatif matrah için ücret tarifesine göre toplam gelir vergisi.
fn tarife_vergisi(y: &BordroYili, matrah: Decimal) -> Decimal {
    let mut vergi = Decimal::ZERO;
    let mut alt = Decimal::ZERO;
    for (i, oran) in TARIFE_ORANLARI.iter().enumerate() {
        let ust = y.dilimler.get(i).map(|s| d(s));
        let dilim_ust = match ust {
            Some(u) if matrah > u => u,
            _ => matrah,
        };
        if dilim_ust > alt {
            vergi += (dilim_ust - alt) * dec(*oran) / dec(100);
        }
        match ust {
            Some(u) if matrah > u => alt = u,
            _ => break,
        }
    }
    vergi
}

/// O aya ait gelir vergisi: tarife(önceki + bu ay) − tarife(önceki).
fn aylik_gv(y: &BordroYili, onceki: Decimal, matrah: Decimal) -> Decimal {
    dp2(tarife_vergisi(y, onceki + matrah) - tarife_vergisi(y, onceki))
}

struct BordroSonuc {
    brut: Decimal,
    sgk: Decimal,
    issizlik: Decimal,
    gv_matrah: Decimal,
    onceki: Decimal,
    hesaplanan_gv: Decimal,
    gv_istisna: Decimal,
    gv: Decimal,
    damga: Decimal,
    net: Decimal,
    isveren_sgk: Decimal,
    isveren_issizlik: Decimal,
}

fn bordro_hesapla(
    y: &BordroYili,
    brut: Decimal,
    ay: i64,
    onceki_girilen: Option<Decimal>,
) -> BordroSonuc {
    let prim_matrah = brut.min(d(y.sgk_tavan));
    let sgk = dp2(prim_matrah * dec(SGK_ISCI) / dec(100));
    let issizlik = dp2(prim_matrah * dec(ISSIZLIK_ISCI) / dec(100));
    let gv_matrah = (brut - sgk - issizlik).max(Decimal::ZERO);
    let onceki = onceki_girilen.unwrap_or(gv_matrah * dec(ay - 1));
    let hesaplanan_gv = aylik_gv(y, onceki, gv_matrah);

    // Asgari ücret istisnası (GVK md. 23/18): asgari ücretin GV matrahına isabet eden
    // vergi, asgari ücretin kendi kümülatifi üzerinden hesaplanır.
    let asg = d(y.asgari_brut);
    let asg_matrah =
        asg - dp2(asg * dec(SGK_ISCI) / dec(100)) - dp2(asg * dec(ISSIZLIK_ISCI) / dec(100));
    let gv_istisna = aylik_gv(y, asg_matrah * dec(ay - 1), asg_matrah).min(hesaplanan_gv);
    let gv = hesaplanan_gv - gv_istisna;

    // Damga vergisi (binde 7,59); asgari ücrete isabet eden kısım istisna (DVK 9. md.).
    let damga = dp2((brut - asg).max(Decimal::ZERO) * dec(DAMGA_ONBINDE) / dec(100_000));

    let net = brut - sgk - issizlik - gv - damga;
    let isveren_sgk = dp2(prim_matrah * dec(SGK_ISVEREN_BINDE) / dec(10_000));
    let isveren_issizlik = dp2(prim_matrah * dec(ISSIZLIK_ISVEREN) / dec(100));
    BordroSonuc {
        brut,
        sgk,
        issizlik,
        gv_matrah,
        onceki,
        hesaplanan_gv,
        gv_istisna,
        gv,
        damga,
        net,
        isveren_sgk,
        isveren_issizlik,
    }
}

/// Netten brüte: ağın ücreti verdiği en küçük brütü kuruş hassasiyetinde arar
/// (net, brütün azalmayan fonksiyonu).
fn bordro_netten(
    y: &BordroYili,
    net: Decimal,
    ay: i64,
    onceki: Option<Decimal>,
) -> Option<BordroSonuc> {
    let kurus = |c: i64| Decimal::new(c, 2);
    let hedef = dp2(net);
    let mut lo = (hedef * dec(100)).to_i64()?;
    let mut hi = lo.checked_mul(3)?.checked_add(100)?;
    if bordro_hesapla(y, kurus(hi), ay, onceki).net < hedef {
        return None;
    }
    while lo < hi {
        let orta = lo + (hi - lo) / 2;
        if bordro_hesapla(y, kurus(orta), ay, onceki).net >= hedef {
            hi = orta;
        } else {
            lo = orta + 1;
        }
    }
    Some(bordro_hesapla(y, kurus(lo), ay, onceki))
}

/// Maaş bordrosu: SGK ve işsizlik işçi payı, kümülatif gelir vergisi, asgari ücret
/// GV/DV istisnası, işveren maliyeti (teşviksiz).
fn bordro(g: &Girdi) -> Option<HesapSonucu> {
    let tutar = amount(&g.birinci)?;
    if tutar <= Decimal::ZERO {
        return None;
    }
    let y = if g.yil == 2026 {
        &BORDRO_2026
    } else {
        &BORDRO_2027
    };
    let ay = match g.ay {
        0 => 1,
        1..=12 => g.ay as i64,
        _ => return None,
    };
    let onceki = match g.ek.first().map(|s| s.trim()).filter(|s| !s.is_empty()) {
        Some(s) => {
            let v = parse_tr(s)?;
            if v < Decimal::ZERO {
                return None;
            }
            Some(v)
        }
        None => None,
    };
    let netten = g.tevkifat_kod == "net";
    let r = if netten {
        bordro_netten(y, tutar, ay, onceki)?
    } else {
        bordro_hesapla(y, tutar, ay, onceki)
    };
    let isveren = r.brut + r.isveren_sgk + r.isveren_issizlik;
    let satirlar = vec![
        row("Brüt ücret", r.brut),
        row("SGK işçi payı (%14)", r.sgk),
        row("İşsizlik işçi payı (%1)", r.issizlik),
        row("Gelir vergisi matrahı", r.gv_matrah),
        row("Önceki aylar kümülatif matrah", r.onceki),
        row("Hesaplanan gelir vergisi", r.hesaplanan_gv),
        row("Asgari ücret GV istisnası", r.gv_istisna),
        row("Gelir vergisi", r.gv),
        row("Damga vergisi (istisna sonrası)", r.damga),
        row("Net ücret", r.net),
        row("İşveren SGK payı (%21,75)", r.isveren_sgk),
        row("İşveren işsizlik payı (%2)", r.isveren_issizlik),
        row("Toplam işveren maliyeti", isveren),
    ];
    let mut detay = format!(
        "Bordro {} — {}. ay • Brüt {} • Net {} • İşveren maliyeti {} (teşviksiz)",
        y.yil,
        ay,
        format_tr(r.brut, 2),
        format_tr(r.net, 2),
        format_tr(isveren, 2)
    );
    if !y.resmi {
        detay.push_str(&format!(
            " • {} tarifesi ve asgari ücret tutarı tahminîdir, Resmî Gazete'de yayımlanınca güncellenecek",
            y.yil
        ));
    }
    let (ana, alt) = if netten {
        (r.brut, r.net)
    } else {
        (r.net, r.brut)
    };
    Some(out(ana, Some(alt), satirlar, detay))
}

#[cfg(test)]
mod bordro_testleri {
    use super::*;

    fn g(birinci: &str, yil: i32, ay: i32, yon: &str, onceki: &str) -> Girdi {
        Girdi {
            birinci: birinci.into(),
            yil,
            ay,
            tevkifat_kod: yon.into(),
            ek: vec![onceki.into()],
            ..Girdi::default()
        }
    }

    fn satir(r: &HesapSonucu, ad: &str) -> String {
        r.satirlar
            .iter()
            .find(|(e, _)| e == ad)
            .map(|(_, v)| v.clone())
            .unwrap_or_else(|| panic!("{ad} satırı yok"))
    }

    #[test]
    fn asgari_ucret_2026_net_28075_50() {
        let r = run("bordro", &g("33030", 2026, 1, "", "")).unwrap();
        assert_eq!(r.ana, "28075.5");
        assert_eq!(satir(&r, "Gelir vergisi"), "0");
        assert_eq!(satir(&r, "Damga vergisi (istisna sonrası)"), "0");
        assert_eq!(satir(&r, "Toplam işveren maliyeti"), "40874.63");
    }

    #[test]
    fn asgari_ucret_2027_net_36521_10() {
        for ay in 1..=12 {
            let r = run("bordro", &g("42966", 2027, ay, "", "")).unwrap();
            assert_eq!(r.ana, "36521.1", "{ay}. ay");
        }
        let r = run("bordro", &g("42966", 2027, 1, "", "")).unwrap();
        assert!(!r.detay.contains("tahminî"));
    }

    #[test]
    fn tarife_2027_tebligdeki_birikmis_vergiler() {
        // Gelir Vergisi Genel Tebliği Seri No 337, ücret gelirleri.
        for (matrah, vergi) in [
            ("240000", "36000"),
            ("500000", "88000"),
            ("1900000", "466000"),
            ("6700000", "2146000"),
        ] {
            assert_eq!(
                tarife_vergisi(&BORDRO_2027, d(matrah)),
                d(vergi),
                "{matrah}"
            );
        }
    }

    #[test]
    fn brut_50000_2026_ocak() {
        // SGK 7000, işsizlik 500, matrah 42500, GV 6375 − istisna 4211,33 = 2163,67,
        // damga (50000−33030)×0,00759 = 128,80 → net 40207,53.
        let r = run("bordro", &g("50.000", 2026, 1, "", "")).unwrap();
        assert_eq!(satir(&r, "Hesaplanan gelir vergisi"), "6375");
        assert_eq!(satir(&r, "Asgari ücret GV istisnası"), "4211.33");
        assert_eq!(satir(&r, "Gelir vergisi"), "2163.67");
        assert_eq!(satir(&r, "Damga vergisi (istisna sonrası)"), "128.8");
        assert_eq!(r.ana, "40207.53");
    }

    #[test]
    fn kumulatif_dilim_gecisi() {
        // Aralık: önceki 11 ay × 42500 = 467500 → %27 dilimde.
        let r = run("bordro", &g("50000", 2026, 12, "", "")).unwrap();
        assert_eq!(satir(&r, "Önceki aylar kümülatif matrah"), "467500");
        assert_eq!(satir(&r, "Hesaplanan gelir vergisi"), "11475");
        // Elle girilen kümülatif öncelikli.
        let r = run("bordro", &g("50000", 2026, 12, "", "0")).unwrap();
        assert_eq!(satir(&r, "Hesaplanan gelir vergisi"), "6375");
    }

    #[test]
    fn sgk_tavani_uygulanir() {
        let r = run("bordro", &g("400000", 2026, 1, "", "")).unwrap();
        assert_eq!(satir(&r, "SGK işçi payı (%14)"), "41617.8");
    }

    #[test]
    fn netten_brute_geri_doner() {
        for (net, yil, ay) in [
            ("40207,53", 2026, 1),
            ("36521,10", 2027, 1),
            ("75000", 2027, 7),
        ] {
            let r = run("bordro", &g(net, yil, ay, "net", "")).unwrap();
            let brut = r.ana.clone();
            let geri = run("bordro", &g(&brut.replace('.', ","), yil, ay, "", "")).unwrap();
            let fark = parse_tr(&geri.ana).unwrap() - parse_tr(net).unwrap();
            assert!(
                fark >= Decimal::ZERO && fark < Decimal::new(5, 2),
                "{net}: {fark}"
            );
        }
        let r = run("bordro", &g("40207,53", 2026, 1, "net", "")).unwrap();
        assert_eq!(r.ana, "50000");
    }

    #[test]
    fn gecersiz_girdiler() {
        assert!(run("bordro", &g("", 2026, 1, "", "")).is_none());
        assert!(run("bordro", &g("-5", 2026, 1, "", "")).is_none());
        assert!(run("bordro", &g("50000", 2026, 13, "", "")).is_none());
        assert!(run("bordro", &g("50000", 2026, 1, "", "abc")).is_none());
        // Bilinmeyen yıl en güncel parametrelerle hesaplanır.
        let r = run("bordro", &g("50000", 5, 1, "", "")).unwrap();
        assert!(r.detay.starts_with("Bordro 2027"));
    }
}
