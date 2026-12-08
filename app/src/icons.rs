use std::collections::HashMap;

use egui::{ColorImage, Context, TextureFilter, TextureHandle, TextureOptions};

use crate::embedded::{coin_bytes, svg_source};

#[derive(Default)]
pub struct Icons {
    coins: HashMap<String, Option<TextureHandle>>,
    svgs: HashMap<(String, u32), Option<TextureHandle>>,
}

fn decode_png(bytes: &[u8]) -> Option<ColorImage> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];

    Some(ColorImage::from_rgba_unmultiplied(size, img.as_raw()))
}

fn rasterize(svg: &str, px: u32) -> Option<ColorImage> {
    let source = svg.replace("currentColor", "white");
    let tree = resvg::usvg::Tree::from_str(&source, &resvg::usvg::Options::default()).ok()?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(px, px)?;
    let scale = px as f32 / tree.size().width();
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());

    Some(ColorImage::from_rgba_premultiplied([px as usize, px as usize], pixmap.data()))
}

impl Icons {
    pub fn coin(&mut self, ctx: &Context, name: &str) -> Option<TextureHandle> {
        if let Some(cached) = self.coins.get(name) {
            return cached.clone();
        }

        let options = TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear));
        let texture = coin_bytes(name).and_then(decode_png).map(|img| ctx.load_texture(format!("coin-{name}"), img, options));
        self.coins.insert(name.to_string(), texture.clone());

        texture
    }

    pub fn svg(&mut self, ctx: &Context, name: &str, size: f32) -> Option<TextureHandle> {
        let px = (size * ctx.pixels_per_point()).round().max(1.0) as u32;
        let key = (name.to_string(), px);
        if let Some(cached) = self.svgs.get(&key) {
            return cached.clone();
        }

        let texture = svg_source(name).and_then(|src| rasterize(src, px)).map(|img| ctx.load_texture(format!("icon-{name}-{px}"), img, TextureOptions::LINEAR));
        self.svgs.insert(key, texture.clone());

        texture
    }
}
