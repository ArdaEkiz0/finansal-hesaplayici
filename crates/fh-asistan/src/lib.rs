//! fh-asistan — Claude (Anthropic Messages API) ile hesap asistanı.
//!
//! Gizlilik: uygulamanın geri kalanı çevrimdışıdır. Bu crate YALNIZCA
//! kullanıcı asistan penceresinde bir soru gönderdiğinde ağa çıkar; o
//! anda o soru ve ekrandaki hesap özeti `api.anthropic.com`'a gider.
//!
//! API anahtarı koda gömülmez ve hiçbir yere yazılmaz. Sırasıyla:
//!   1. `ANTHROPIC_API_KEY` ortam değişkeni,
//!   2. `%APPDATA%/FinansalHesaplayici/anthropic_api_key.txt` (depo dışı,
//!      kullanıcının kendi oluşturduğu yerel dosya)
//! okunur. İkisi de yoksa `AnahtarYok` hatası döner ve arayüz kurulum
//! talimatını gösterir.
//!
//! Testler çevrimdışıdır; ağ çağrısı yapan tek fonksiyon `gonder`dir.

use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Value, json};

pub const API_URL: &str = "https://api.anthropic.com/v1/messages";
pub const API_SURUMU: &str = "2026-10-21";
/// Ret (refusal) durumunda isteği sunucu tarafında uygun modele aktarır.
pub const BETA_FALLBACK: &str = "server-side-fallback-2026-07-01";
pub const MODEL: &str = "claude-opus-5-5";
pub const MAX_TOKENS: u32 = 16000;
pub const ORTAM_DEGISKENI: &str = "ANTHROPIC_API_KEY";
pub const ANAHTAR_DOSYASI: &str = "anthropic_api_key.txt";

const SISTEM: &str = "Sen Finansal Hesaplayıcı masaüstü uygulamasının içindeki asistansın. \
Kullanıcı Türkiye'de çalışan bir muhasebeci ya da işletme sahibidir. Türkçe, kısa ve net yanıt ver. \
Kullanıcının mesajında 'Ekrandaki hesap' başlığıyla uygulamanın o anki modu, girdileri ve sonucu \
verilebilir; soruyu bu bağlamla yanıtla, hesabın nasıl yapıldığını adım adım açıkla. \
Uygulamanın kendi sonucunu esas al; kendi hesabın farklı çıkarsa bunu açıkça söyle. \
Para tutarlarını Türk biçiminde yaz (1.234.567,89 TL). \
Vergi oranları ve mevzuat değişebileceği için güncel olmayabilecek bilgilerde bunu belirt ve \
kesin kararlar için mali müşavire danışmayı öner. Yanıtlarında Markdown başlıkları ve tablolar \
kullanma; düz metin ve kısa listeler yeterli.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AsistanHatasi {
    /// Ne ortam değişkeni ne de yerel anahtar dosyası var.
    AnahtarYok,
    /// API anahtarı geçersiz ya da yetkisiz (401/403).
    Yetki(String),
    /// Hız/kota sınırı (429) veya aşırı yük (529).
    Sinir(String),
    /// Diğer HTTP hataları.
    Api(u16, String),
    /// Ağa ulaşılamadı.
    Ag(String),
    /// Model isteği yanıtlamayı reddetti (`stop_reason: refusal`).
    Ret,
    /// Yanıt beklenen biçimde değil.
    Bicim(String),
}

impl std::fmt::Display for AsistanHatasi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AnahtarYok => write!(
                f,
                "Claude API anahtarı bulunamadı. {ORTAM_DEGISKENI} ortam değişkenini ayarlayıp uygulamayı yeniden başlatın."
            ),
            Self::Yetki(m) => write!(f, "API anahtarı reddedildi: {m}"),
            Self::Sinir(m) => write!(f, "Claude şu an yoğun ya da kota doldu, biraz sonra tekrar deneyin: {m}"),
            Self::Api(k, m) => write!(f, "Claude API hatası ({k}): {m}"),
            Self::Ag(m) => write!(f, "Claude'a bağlanılamadı (internet?): {m}"),
            Self::Ret => write!(f, "Claude bu soruyu yanıtlamadı. Soruyu farklı ifade etmeyi deneyin."),
            Self::Bicim(m) => write!(f, "Beklenmeyen yanıt: {m}"),
        }
    }
}

/// Yerel anahtar dosyasının yolu: `%APPDATA%/FinansalHesaplayici/anthropic_api_key.txt`.
pub fn anahtar_dosyasi() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("FinansalHesaplayici")
        .join(ANAHTAR_DOSYASI)
}

/// Boşlukları kırpar; boş değeri yok sayar.
fn temiz(deger: Option<String>) -> Option<String> {
    deger
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Saf karar: önce ortam değişkeni, sonra dosya içeriği.
pub fn anahtar_sec(ortam: Option<String>, dosya: Option<String>) -> Option<String> {
    temiz(ortam).or_else(|| temiz(dosya))
}

/// Anahtarı ortamdan ya da yerel dosyadan okur. Anahtar loglanmaz.
pub fn anahtar_bul() -> Option<String> {
    anahtar_sec(
        std::env::var(ORTAM_DEGISKENI).ok(),
        std::fs::read_to_string(anahtar_dosyasi()).ok(),
    )
}

/// Arayüzde göstermek için anahtarın kaynağı (anahtarın kendisi değil).
pub fn anahtar_kaynagi() -> Option<&'static str> {
    if temiz(std::env::var(ORTAM_DEGISKENI).ok()).is_some() {
        Some("ortam değişkeni")
    } else if temiz(std::fs::read_to_string(anahtar_dosyasi()).ok()).is_some() {
        Some("yerel anahtar dosyası")
    } else {
        None
    }
}

/// Kullanıcı mesajı: isteğe bağlı ekran bağlamı + soru.
pub fn kullanici_mesaji(soru: &str, baglam: Option<&str>) -> Value {
    let metin = match baglam {
        Some(b) if !b.trim().is_empty() => {
            format!("Ekrandaki hesap:\n{}\n\nSoru: {}", b.trim(), soru.trim())
        }
        _ => soru.trim().to_string(),
    };
    json!({ "role": "user", "content": metin })
}

/// Messages API istek gövdesi.
pub fn istek_govdesi(mesajlar: &[Value]) -> Value {
    json!({
        "model": MODEL,
        "max_tokens": MAX_TOKENS,
        "system": SISTEM,
        "thinking": { "type": "adaptive" },
        "output_config": { "effort": "medium" },
        "fallbacks": "default",
        "messages": mesajlar,
    })
}

/// Başarılı bir yanıt: kullanıcıya gösterilecek metin + geçmişe olduğu gibi
/// eklenecek asistan mesajı (içerik blokları değiştirilmeden geri gönderilir).
#[derive(Debug, Clone, PartialEq)]
pub struct Yanit {
    pub metin: String,
    pub asistan_mesaji: Value,
    pub yarim_kaldi: bool,
}

/// Yanıt gövdesini çözer. Önce `stop_reason` kontrol edilir.
pub fn yanit_coz(govde: &Value) -> Result<Yanit, AsistanHatasi> {
    let durma = govde.get("stop_reason").and_then(Value::as_str).unwrap_or("");
    if durma == "refusal" {
        return Err(AsistanHatasi::Ret);
    }
    let icerik = govde
        .get("content")
        .and_then(Value::as_array)
        .ok_or_else(|| AsistanHatasi::Bicim("content alanı yok".into()))?;
    let metin = icerik
        .iter()
        .filter(|b| b.get("type").and_then(Value::as_str) == Some("text"))
        .filter_map(|b| b.get("text").and_then(Value::as_str))
        .collect::<Vec<_>>()
        .join("")
        .trim()
        .to_string();
    if metin.is_empty() {
        return Err(AsistanHatasi::Bicim("boş yanıt".into()));
    }
    Ok(Yanit {
        metin,
        asistan_mesaji: json!({ "role": "assistant", "content": icerik }),
        yarim_kaldi: durma == "max_tokens",
    })
}

/// Hata gövdesinden okunabilir mesajı çıkarır.
fn hata_mesaji(govde: &str) -> String {
    serde_json::from_str::<Value>(govde)
        .ok()
        .and_then(|v| {
            v.pointer("/error/message")
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .unwrap_or_else(|| govde.chars().take(200).collect())
}

pub fn durum_hatasi(kod: u16, govde: &str) -> AsistanHatasi {
    let m = hata_mesaji(govde);
    match kod {
        401 | 403 => AsistanHatasi::Yetki(m),
        429 | 529 => AsistanHatasi::Sinir(m),
        _ => AsistanHatasi::Api(kod, m),
    }
}

/// Konuşmayı Claude'a gönderir (engelleyici; arka plan iş parçacığında çağırın).
pub fn gonder(anahtar: &str, mesajlar: &[Value]) -> Result<Yanit, AsistanHatasi> {
    let istemci = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(300))
        .build();
    let sonuc = istemci
        .post(API_URL)
        .set("x-api-key", anahtar)
        .set("anthropic-version", API_SURUMU)
        .set("anthropic-beta", BETA_FALLBACK)
        .set("content-type", "application/json")
        .send_json(istek_govdesi(mesajlar));
    match sonuc {
        Ok(yanit) => {
            let govde: Value = yanit
                .into_json()
                .map_err(|e| AsistanHatasi::Bicim(e.to_string()))?;
            yanit_coz(&govde)
        }
        Err(ureq::Error::Status(kod, yanit)) => {
            let govde = yanit.into_string().unwrap_or_default();
            Err(durum_hatasi(kod, &govde))
        }
        Err(e) => Err(AsistanHatasi::Ag(e.to_string())),
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn anahtar_once_ortamdan() {
        assert_eq!(
            anahtar_sec(Some(" sk-ortam ".into()), Some("sk-dosya".into())),
            Some("sk-ortam".into())
        );
    }

    #[test]
    fn anahtar_bos_ortam_dosyaya_duser() {
        assert_eq!(
            anahtar_sec(Some("  ".into()), Some("sk-dosya\r\n".into())),
            Some("sk-dosya".into())
        );
        assert_eq!(anahtar_sec(None, None), None);
        assert_eq!(anahtar_sec(None, Some("\n".into())), None);
    }

    #[test]
    fn govde_model_ve_fallback_icerir() {
        let g = istek_govdesi(&[kullanici_mesaji("KDV nedir?", None)]);
        assert_eq!(g["model"], MODEL);
        assert_eq!(g["fallbacks"], "default");
        assert_eq!(g["thinking"]["type"], "adaptive");
        assert!(g.get("temperature").is_none());
        assert_eq!(g["messages"][0]["content"], "KDV nedir?");
    }

    #[test]
    fn baglam_mesaja_eklenir() {
        let m = kullanici_mesaji("neden?", Some("KDV: 120,00 TL"));
        let s = m["content"].as_str().unwrap();
        assert!(s.starts_with("Ekrandaki hesap:\nKDV: 120,00 TL"));
        assert!(s.ends_with("Soru: neden?"));
    }

    #[test]
    fn yanit_metni_ve_bloklar_korunur() {
        let g = json!({
            "stop_reason": "end_turn",
            "content": [
                {"type": "thinking", "thinking": "", "signature": "x"},
                {"type": "text", "text": "Merhaba "},
                {"type": "text", "text": "dünya"}
            ]
        });
        let y = yanit_coz(&g).unwrap();
        assert_eq!(y.metin, "Merhaba dünya");
        assert_eq!(y.asistan_mesaji["content"].as_array().unwrap().len(), 3);
        assert!(!y.yarim_kaldi);
    }

    #[test]
    fn ret_hata_olur() {
        let g = json!({"stop_reason": "refusal", "content": []});
        assert_eq!(yanit_coz(&g), Err(AsistanHatasi::Ret));
    }

    #[test]
    fn durum_kodlari_eslenir() {
        let g = r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#;
        assert_eq!(durum_hatasi(401, g), AsistanHatasi::Yetki("invalid x-api-key".into()));
        assert!(matches!(durum_hatasi(429, g), AsistanHatasi::Sinir(_)));
        assert!(matches!(durum_hatasi(500, "x"), AsistanHatasi::Api(500, _)));
    }
}
