//! The slimes' looks, built into the program: Jelly (the default), Ink and
//! Retro, from assets/jelly, assets/ink and assets/retro. Their pictures are
//! rendered by art/ (see there); nothing else goes in.

use crate::anim::Gait;
use eframe::egui::{
    self, ColorImage, Rect, TextureFilter, TextureHandle, TextureOptions, TextureWrapMode, Vec2, pos2, vec2,
};

mod files {
    include!(concat!(env!("OUT_DIR"), "/assets.rs"));
}

const ALL_SKINS: [(&str, &str); 3] = [(JELLY, "Jelly"), (INK, "Ink"), (RETRO, "Retro")];
const JELLY: &str = "jelly";
const INK: &str = "ink";
const RETRO: &str = "retro";
/// The Retro look's poses besides "rest" (art/src/retro.rs)
pub const POSES: [&str; 9] = ["squash", "stretch", "splat", "recover", "melt1", "melt2", "melt3", "sel1", "sel2"];
/// Different bodies for the same player, so that a full board looks alive
pub const FORMS: usize = 3;
pub const DIRS: usize = 4; // 0 up, 1 right, 2 down, 3 left
/// Where a jelly slime stands in its picture, as a part of the height from
/// the top (art/src/slime.rs: 0.5 + CENTRE / SPAN).
pub const FOOT: f32 = 0.654;

fn file(name: &str) -> Option<&'static [u8]> {
    files::FILES.iter().find(|(n, _)| *n == name).map(|(_, b)| *b)
}

/// The looks built into this copy: (folder, menu label).
pub fn skins() -> Vec<(&'static str, &'static str)> {
    let first = |id| match id {
        RETRO => "1-rest.png",
        INK => "1-calm0.png",
        _ => "1-calm.png",
    };
    ALL_SKINS.into_iter().filter(|(id, _)| file(&format!("{id}/{}", first(*id))).is_some()).collect()
}

pub fn has_skin(id: &str) -> bool {
    skins().iter().any(|(s, _)| *s == id)
}

pub fn default_skin() -> &'static str {
    JELLY
}

/// A built-in picture, by its path in assets/.
pub fn picture(name: &str) -> Option<ColorImage> {
    let img = image::load_from_memory_with_format(file(name)?, image::ImageFormat::Png).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, img.as_raw()))
}

#[derive(Clone)]
pub struct Sprite {
    pub tex: TextureHandle,
    pub size: Vec2,
    /// The part of the picture that is not empty (0..1)
    used: Rect,
}

impl Sprite {
    fn load(ctx: &egui::Context, path: String) -> Option<Sprite> {
        // pixel art (Retro) stays sharp when scaled up; the other
        // pictures are scaled smoothly, down to icon size
        let options = if path == "retro/backdrop.png" {
            TextureOptions { wrap_mode: TextureWrapMode::Repeat, ..TextureOptions::NEAREST }
        } else if path.starts_with("retro/") {
            TextureOptions::NEAREST
        } else {
            TextureOptions { mipmap_mode: Some(TextureFilter::Linear), ..TextureOptions::LINEAR }
        };
        let img = picture(&path)?;
        let [w, h] = img.resolution();
        let (mut min, mut max) = ((w, h), (0, 0));
        for (i, _) in img.pixels().iter().enumerate().filter(|(_, p)| p.a() > 8) {
            let (x, y) = (i % w, i / w);
            min = (min.0.min(x), min.1.min(y));
            max = (max.0.max(x + 1), max.1.max(y + 1));
        }
        let part = |(x, y): (usize, usize)| pos2(x as f32 / w as f32, y as f32 / h as f32);
        let used = if max.0 > 0 {
            Rect::from_min_max(part(min), part(max))
        } else {
            Rect::from_min_max(part((0, 0)), part((w, h)))
        };
        Some(Sprite { tex: ctx.load_texture(path, img, options), size: vec2(w as f32, h as f32), used })
    }

    /// The slime as a small picture `h` high, next to a player's name.
    pub fn icon(&self, h: f32) -> egui::Image<'static> {
        let shown = self.used.size() * self.size;
        egui::Image::new((self.tex.id(), vec2(h * shown.x / shown.y, h))).uv(self.used)
    }
}

pub struct Skin {
    pub name: String,
    pub gait: Gait,
    /// The player's picture beside their name
    pub icon: [Option<Sprite>; 2],
    /// The two kinds of square, in a chequered pattern
    pub tile: [Option<Sprite>; 2],
    /// 0, 1: player 1 and 2; 2, 3: the same, selected
    pub slime: [[Option<Sprite>; FORMS]; 4],
    /// not for ink: the shadow on the ground
    pub shadow: [[Option<Sprite>; FORMS]; 2],
    /// jelly only: eyes closed
    pub blink: [Option<Sprite>; 2],
    /// Retro only: its poses (POSES) for each player, and the sky behind the
    /// board
    pub poses: Vec<[Option<Sprite>; 2]>,
    pub backdrop: Option<Sprite>,
    /// jelly: [player][direction] while hopping
    walk: Vec<Option<Sprite>>,
}

impl Skin {
    pub fn load(ctx: &egui::Context, name: &str) -> Skin {
        let load = |file: String| Sprite::load(ctx, format!("{name}/{file}"));
        let same = |s: Option<Sprite>| -> [Option<Sprite>; FORMS] { std::array::from_fn(|_| s.clone()) };
        let mut walk = Vec::new();
        if name == RETRO {
            let pose = |what: &str| [1, 2].map(|p| load(format!("{p}-{what}.png")));
            let [a, b] = pose("rest");
            let [c, d] = pose("sel1");
            let shadow = load("shadow.png".into());
            return Skin {
                name: name.to_string(),
                gait: Gait::Cels,
                icon: [a.clone(), b.clone()],
                tile: [0, 1].map(|i| load(format!("tile{i}.png"))),
                slime: [a, b, c, d].map(same),
                shadow: [same(shadow.clone()), same(shadow)],
                blink: [None, None],
                poses: POSES.iter().map(|p| pose(p)).collect(),
                backdrop: load("backdrop.png".into()),
                walk,
            };
        }
        if name == INK {
            let forms = |p: usize, what: &str| std::array::from_fn(|v| load(format!("{p}-{what}{v}.png")));
            let slime: [[Option<Sprite>; FORMS]; 4] =
                [forms(1, "calm"), forms(2, "calm"), forms(1, "awake"), forms(2, "awake")];
            return Skin {
                name: name.to_string(),
                gait: Gait::Soak,
                // on a scrap of its paper, as black would not show
                icon: [1, 2].map(|p| load(format!("{p}-icon.png"))),
                tile: [0, 1].map(|i| load(format!("tile{i}.png"))),
                slime,
                shadow: [forms(1, "shadow"), forms(2, "shadow")],
                blink: [None, None],
                poses: Vec::new(),
                backdrop: None,
                walk,
            };
        }
        // Jelly
        let both = |what: &str| [1, 2].map(|p| load(format!("{p}-{what}.png")));
        let ([a, b], [c, d]) = (both("calm"), both("eager"));
        for p in 1..=2 {
            for dir in ["back", "right", "calm", "left"] {
                // one picture each: the hop does the rest
                walk.push(load(format!("{p}-{dir}.png")));
            }
        }
        Skin {
            name: name.to_string(),
            gait: Gait::Hop,
            icon: [a.clone(), b.clone()],
            tile: [0, 1].map(|i| load(format!("tile{i}.png"))),
            slime: [a, b, c, d].map(same),
            blink: both("blink"),
            shadow: both("shadow").map(same),
            poses: Vec::new(),
            backdrop: None,
            walk,
        }
    }

    /// A Retro pose (POSES) of player `p`.
    pub fn pose(&self, name: &str, p: usize) -> Option<&Sprite> {
        let i = POSES.iter().position(|n| *n == name)?;
        self.poses.get(i)?[p].as_ref()
    }

    /// A jelly slime hopping in direction `dir`.
    pub fn walk(&self, player: usize, dir: usize) -> Option<&Sprite> {
        self.walk.get(player * DIRS + dir)?.as_ref()
    }
}

/// Window icon: both jelly slimes.
pub fn icon() -> Option<egui::IconData> {
    let img = picture("icon.png")?;
    Some(egui::IconData {
        rgba: img.pixels().iter().flat_map(|c| c.to_srgba_unmultiplied()).collect(),
        width: img.resolution()[0] as u32,
        height: img.resolution()[1] as u32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rendered_sets_are_complete() {
        assert!(has_skin(default_skin()));
        for p in 1..=2 {
            for what in ["calm", "blink", "eager", "left", "right", "back", "shadow"] {
                assert!(picture(&format!("jelly/{p}-{what}.png")).is_some(), "{p}-{what}");
            }
        }
        assert!(picture("jelly/tile0.png").is_some() && picture("jelly/tile1.png").is_some());
        for p in 1..=2 {
            assert!(picture(&format!("ink/{p}-icon.png")).is_some());
            assert!(picture(&format!("ink/tile{}.png", p - 1)).is_some());
            for v in 0..FORMS {
                assert!(picture(&format!("ink/{p}-calm{v}.png")).is_some());
                assert!(picture(&format!("ink/{p}-awake{v}.png")).is_some());
            }
        }
        for p in 1..=2 {
            for pose in POSES.iter().chain(&["rest"]) {
                assert!(picture(&format!("retro/{p}-{pose}.png")).is_some(), "{pose}");
            }
        }
        for f in ["shadow", "tile0", "tile1", "backdrop"] {
            assert!(picture(&format!("retro/{f}.png")).is_some());
        }
        assert!(icon().is_some());
    }
}
