//! Çizim arka ucu seçimi (GUI'siz, test edilebilir kısım).
//!
//! Uygulama önce wgpu ile açılır: Windows'ta DirectX 12 kullanır, ekran kartı
//! sürücüsü yoksa Windows'un yazılım çizicisi WARP'a ("Microsoft Basic Render
//! Driver") düşer. Bu sayede sanal makine, Uzak Masaüstü ve temel sürücülü
//! PC'lerde de açılır. wgpu açılamazsa eski yol glow (OpenGL 2+) denenir.
//!
//! Destek için `FH_CIZICI` ortam değişkeni sırayı zorlar:
//! `glow` → yalnız OpenGL, `wgpu` → yalnız wgpu. Başka değerler yok sayılır.

/// Denenecek arka uç.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cizici {
    Wgpu,
    Glow,
}

impl Cizici {
    pub fn ad(self) -> &'static str {
        match self {
            Cizici::Wgpu => "wgpu (DirectX 12 / WARP)",
            Cizici::Glow => "glow (OpenGL)",
        }
    }
}

/// `FH_CIZICI` değerine göre deneme sırası.
pub fn deneme_sirasi(ortam: Option<&str>) -> Vec<Cizici> {
    match ortam.map(|d| d.trim().to_ascii_lowercase()).as_deref() {
        Some("glow") | Some("opengl") | Some("gl") => vec![Cizici::Glow],
        Some("wgpu") | Some("dx12") => vec![Cizici::Wgpu],
        _ => vec![Cizici::Wgpu, Cizici::Glow],
    }
}

/// Hiçbir arka uç açılamadığında kullanıcıya gösterilecek metin.
/// `hatalar`: (arka uç adı, teknik hata) çiftleri.
pub fn acilamadi_metni(surum: &str, hatalar: &[(&str, String)]) -> String {
    let mut m = String::from(
        "Finansal Hesaplayıcı ekranı çizemediği için açılamadı.\n\n\
         Bu genellikle ekran kartı sürücüsü eksik ya da çok eski olduğunda olur \
         (sanal makine, Uzak Masaüstü veya \"Microsoft Temel Görüntü Bağdaştırıcısı\" \
         kullanan bilgisayarlar).\n\n\
         Çözüm önerileri:\n\
         • Windows Update'ten ya da üreticinin sitesinden ekran kartı sürücüsünü güncelleyin.\n\
         • Uzak Masaüstü ile bağlıysanız uygulamayı bilgisayarın kendisinde açmayı deneyin.\n\n\
         Destek için bu pencereyi Ctrl+C ile kopyalayıp gönderebilirsiniz.\n\n",
    );
    m.push_str(&format!("Sürüm: {surum}\n"));
    for (ad, hata) in hatalar {
        m.push_str(&format!("{ad}: {hata}\n"));
    }
    m
}
