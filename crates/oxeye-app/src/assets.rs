//! Fonts and icons, embedded in the binary.

use std::collections::HashMap;

use eframe::egui::{self, ColorImage, FontData, FontDefinitions, FontFamily, TextureHandle, TextureOptions};

macro_rules! icon {
    ($name:literal) => {
        include_bytes!(concat!("../assets/icons/", $name))
    };
}

use oxeye_services::assets::{EXIT_ICON, INFO_ICON, LOCK_ICON, MINIMIZE_ICON, OPEN_SANS, SETTINGS_ICON, WARNING_ICON};
pub const APP_ICON: &[u8] = include_bytes!("../assets/icon/png/oxeye-256.png");

pub fn window_icon() -> Option<egui::IconData> {
    let image = image::load_from_memory(APP_ICON).ok()?.to_rgba8();
    Some(egui::IconData { width: image.width(), height: image.height(), rgba: image.into_raw() })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    Exit,
    Minimize,
    Settings,
    Notifications,
    Lock,
    Info,
    Warning,
    BoatGray,
    BoatBlue,
    BoatGreen,
    BoatRed,
    Mod360,
    Stronghold,
    Spawn,
    Outpost,
    Monument,
    DeepDark,
    ShulkerTransport,
    CityQuery,
    GeneralLocation,
}

impl Icon {
    const ALL: [Icon; 20] = [
        Icon::Exit,
        Icon::Minimize,
        Icon::Settings,
        Icon::Notifications,
        Icon::Lock,
        Icon::Info,
        Icon::Warning,
        Icon::BoatGray,
        Icon::BoatBlue,
        Icon::BoatGreen,
        Icon::BoatRed,
        Icon::Mod360,
        Icon::Stronghold,
        Icon::Spawn,
        Icon::Outpost,
        Icon::Monument,
        Icon::DeepDark,
        Icon::ShulkerTransport,
        Icon::CityQuery,
        Icon::GeneralLocation,
    ];

    fn bytes(self) -> &'static [u8] {
        match self {
            Icon::Exit => EXIT_ICON,
            Icon::Minimize => MINIMIZE_ICON,
            Icon::Settings => SETTINGS_ICON,
            Icon::Notifications => icon!("notifications_icon.png"),
            Icon::Lock => LOCK_ICON,
            Icon::Info => INFO_ICON,
            Icon::Warning => WARNING_ICON,
            Icon::BoatGray => icon!("boat_gray.png"),
            Icon::BoatBlue => icon!("boat_blue.png"),
            Icon::BoatGreen => icon!("boat_green.png"),
            Icon::BoatRed => icon!("boat_red.png"),
            Icon::Mod360 => icon!("nether_portal_with_pearl.png"),
            Icon::Stronghold => icon!("stronghold_icon.png"),
            Icon::Spawn => icon!("spawn_icon.png"),
            Icon::Outpost => icon!("outpost_icon.png"),
            Icon::Monument => icon!("monument_icon.png"),
            Icon::DeepDark => icon!("deep_dark_icon.png"),
            Icon::ShulkerTransport => icon!("shulker_transport_icon.png"),
            Icon::CityQuery => icon!("city_query_icon.png"),
            Icon::GeneralLocation => icon!("general_location_icon.png"),
        }
    }
}

/// Decoded icons as GPU textures, sized in points (one texel per point like Java's unscaled `ImageIcon`s).
pub struct Icons {
    textures: HashMap<Icon, TextureHandle>,
}

pub fn decode_png(bytes: &[u8]) -> ColorImage {
    let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .expect("bundled icon is a valid PNG")
        .to_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    ColorImage::from_rgba_unmultiplied(size, image.as_raw())
}

impl Icons {
    pub fn load(ctx: &egui::Context) -> Self {
        let textures = Icon::ALL
            .iter()
            .map(|&icon| {
                (icon, ctx.load_texture(format!("{icon:?}"), decode_png(icon.bytes()), TextureOptions::LINEAR))
            })
            .collect();
        Self { textures }
    }

    pub fn get(&self, icon: Icon) -> &TextureHandle {
        &self.textures[&icon]
    }
}

const NOTO_CJK: [&str; 3] = [
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
];

/// Where to look for glyphs Open Sans lacks (CJK), best first. No macOS or Windows font covers all of these languages.
fn system_fallback_fonts(language_tag: &str) -> Vec<&'static str> {
    let own: &[&str] = match language_tag {
        "ja" | "ja-JP" => &[
            "/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc",
            "/System/Library/Fonts/Hiragino Sans GB.ttc",
            r"C:\Windows\Fonts\YuGothM.ttc",
            r"C:\Windows\Fonts\meiryo.ttc",
            r"C:\Windows\Fonts\msgothic.ttc",
        ],
        "ko-KR" => &["/System/Library/Fonts/AppleSDGothicNeo.ttc", r"C:\Windows\Fonts\malgun.ttf"],
        "zh-CN" => &[
            "/System/Library/Fonts/PingFang.ttc",
            "/System/Library/Fonts/Hiragino Sans GB.ttc",
            r"C:\Windows\Fonts\msyh.ttc",
        ],
        "zh-TW" => &[
            "/System/Library/Fonts/PingFang.ttc",
            "/System/Library/Fonts/Hiragino Sans GB.ttc",
            r"C:\Windows\Fonts\msjh.ttc",
            r"C:\Windows\Fonts\msyh.ttc",
        ],
        _ => return Vec::new(),
    };
    own.iter().chain(&NOTO_CJK).copied().collect()
}

/// Whether this computer has a font for the language.
pub fn has_font_for(language_tag: &str) -> bool {
    let fonts = system_fallback_fonts(language_tag);
    fonts.is_empty() || fonts.iter().any(|path| std::path::Path::new(path).exists())
}

pub fn install_fonts(ctx: &egui::Context, language_tag: &str) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert("open_sans".into(), std::sync::Arc::new(FontData::from_static(OPEN_SANS)));
    let proportional = fonts.families.entry(FontFamily::Proportional).or_default();
    proportional.insert(0, "open_sans".into());
    if let Some((path, data)) =
        system_fallback_fonts(language_tag).iter().find_map(|p| Some((*p, std::fs::read(p).ok()?)))
    {
        fonts.font_data.insert(path.into(), std::sync::Arc::new(FontData::from_owned(data)));
        fonts.families.entry(FontFamily::Proportional).or_default().push(path.into());
    }
    ctx.set_fonts(fonts);
}
