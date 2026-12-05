//! Çizim (render) arka ucu seçimi ve yedeğe düşme.
//!
//! Sorun: Uygulama yalnızca OpenGL (glow) ile çiziyordu. Ekran kartı sürücüsü
//! olmayan / yalnızca "Microsoft Temel Görüntü Bağdaştırıcısı" bulunan, uzak
//! masaüstü veya sanal makine gibi ortamlarda Windows yalnızca OpenGL 1.1
//! (GDI Generic) sunar; egui ise en az OpenGL 2.0 ister. Bu durumda
//! `run_native` hata ile döner ve pencere hiç açılmadan süreç kapanırdı.
//!
//! Çözüm: Sırayla birden fazla arka uç denenir:
//! 1. `glow` (OpenGL) — bugüne kadar çalışan makinelerde davranış aynı kalır.
//! 2. `wgpu` — Windows'ta DirectX 12 / Vulkan. Donanım GPU'su yoksa DirectX'in
//!    Windows 10+ ile gelen yazılımsal rasterleştiricisi WARP ("Microsoft Basic
//!    Render Driver") kullanılır; yani ekran kartı olmadan da pencere açılır.
//!
//! Bir arka uç başarısız olup diğeri çalışırsa tercih diske yazılır; sonraki
//! açılışlarda doğrudan çalışan arka uçla başlanır (boşuna bekleme olmaz).
//! `FH_RENDER=glow|wgpu|yazilim` ortam değişkeniyle sıra elle zorlanabilir.
//!
//! Bu modül saf mantığı (sıra, tercih dosyası, bağdaştırıcı sıralaması) içerir;
//! testler pencere açmadan bunu doğrular.

use std::path::{Path, PathBuf};

/// Denenebilecek çizim arka uçları.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arkauc {
    /// OpenGL (eframe `glow`).
    Glow,
    /// wgpu: DirectX 12 / Vulkan; donanım yoksa WARP yazılım çizimi.
    Wgpu,
    /// wgpu, yalnızca yazılımsal (CPU) bağdaştırıcıyla. Son çare.
    Yazilim,
}

impl Arkauc {
    pub fn ad(self) -> &'static str {
        match self {
            Arkauc::Glow => "glow",
            Arkauc::Wgpu => "wgpu",
            Arkauc::Yazilim => "yazilim",
        }
    }

    pub fn ayristir(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "glow" | "opengl" | "gl" => Some(Arkauc::Glow),
            "wgpu" | "dx12" | "directx" => Some(Arkauc::Wgpu),
            "yazilim" | "yazılım" | "software" | "warp" | "cpu" => Some(Arkauc::Yazilim),
            _ => None,
        }
    }
}

/// Varsayılan deneme sırası: önce mevcut davranış (OpenGL), sonra wgpu,
/// en son zorunlu yazılım çizimi.
pub const VARSAYILAN_SIRA: [Arkauc; 3] = [Arkauc::Glow, Arkauc::Wgpu, Arkauc::Yazilim];

/// Deneme sırasını belirler. `zorla` (ortam değişkeni) verilmişse yalnız o
/// arka uç ve ardından kalanlar; yoksa kayıtlı `tercih` öne alınır.
pub fn deneme_sirasi(zorla: Option<Arkauc>, tercih: Option<Arkauc>) -> Vec<Arkauc> {
    let mut sira = Vec::with_capacity(VARSAYILAN_SIRA.len());
    if let Some(a) = zorla.or(tercih) {
        sira.push(a);
    }
    for a in VARSAYILAN_SIRA {
        if !sira.contains(&a) {
            sira.push(a);
        }
    }
    sira
}

/// `%APPDATA%/FinansalHesaplayici/render.txt`
pub fn tercih_dosyasi() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("FinansalHesaplayici").join("render.txt")
}

pub fn tercih_oku(yol: &Path) -> Option<Arkauc> {
    std::fs::read_to_string(yol)
        .ok()
        .and_then(|s| Arkauc::ayristir(&s))
}

/// Başarılı arka ucu kaydeder. Varsayılan (glow) ile açıldıysa dosya silinir,
/// böylece sürücü sonradan kurulursa yine OpenGL ile açılır.
pub fn tercih_yaz(yol: &Path, a: Arkauc) -> std::io::Result<()> {
    if a == VARSAYILAN_SIRA[0] {
        match std::fs::remove_file(yol) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => return Ok(()),
        }
    }
    if let Some(ust) = yol.parent() {
        std::fs::create_dir_all(ust)?;
    }
    std::fs::write(yol, a.ad())
}

/// Bağdaştırıcı türü (wgpu `DeviceType` sadeleştirmesi; test edilebilir olsun diye).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CihazTuru {
    Harici,
    Tumlesik,
    Sanal,
    Diger,
    Yazilim,
}

/// Küçük sayı = daha çok tercih edilir. `yalniz_yazilim` iken yazılım
/// dışındaki bağdaştırıcılar elenir (`None`).
pub fn bagdastirici_puani(tur: CihazTuru, opengl: bool, yalniz_yazilim: bool) -> Option<u32> {
    if yalniz_yazilim && tur != CihazTuru::Yazilim {
        return None;
    }
    let tur_puani = match tur {
        CihazTuru::Harici => 0,
        CihazTuru::Tumlesik => 1,
        CihazTuru::Sanal => 2,
        CihazTuru::Diger => 3,
        CihazTuru::Yazilim => 4,
    };
    // Aynı türde DirectX 12 / Vulkan, OpenGL'den önce gelir (eski GL sürücüleri sorunlu).
    Some(tur_puani * 2 + u32::from(opengl))
}

/// Kullanıcıya gösterilecek son çare hata metni.
pub fn hata_metni(hatalar: &[(Arkauc, String)]) -> String {
    let mut s = String::from(
        "Finansal Hesaplayıcı penceresi açılamadı: bu bilgisayarda uygun bir \
         görüntü sürücüsü bulunamadı.\n\n\
         Çözüm önerileri:\n\
         • Windows Update'i çalıştırıp ekran/grafik sürücüsünü güncelleyin.\n\
         • Windows 10 veya üzeri kullandığınızdan emin olun.\n\n\
         Teknik ayrıntılar:\n",
    );
    for (a, h) in hatalar {
        s.push_str(&format!("• {}: {}\n", a.ad(), h));
    }
    s
}
