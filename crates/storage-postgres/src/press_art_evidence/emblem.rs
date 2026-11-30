use orbit_application::{
    InsigniaCatalog, InsigniaGroup, InsigniaRecipe, InsigniaShape, InsigniaSymbol, StoreError,
    literal_cosmetic_color, named_dye,
};
use resvg::{tiny_skia, usvg};

#[derive(Clone)]
pub(super) struct Emblem {
    background: String,
    shape: Option<InsigniaShape>,
    pub layers: Vec<(InsigniaSymbol, [u8; 3])>,
}

impl Emblem {
    pub(super) fn resolve(catalog: &InsigniaCatalog, recipe: &InsigniaRecipe) -> Option<Self> {
        let color = |s: &str| {
            let value = named_dye(s)
                .and_then(|id| catalog.dye(id))
                .map(|d| d.color.as_str())
                .unwrap_or(s);
            literal_cosmetic_color(value).then(|| value.to_string())
        };
        let collect = |symbol: &str, paint: &str| {
            let symbol = catalog.get(symbol)?.clone();
            let hex = color(paint)?;
            let rgb = hex::decode(&hex[1..]).ok()?.try_into().ok()?;
            Some((symbol, rgb))
        };
        let mut layers = if let Some(layers) = &recipe.layers {
            layers
                .iter()
                .map(|l| collect(&l.symbol, &l.color))
                .collect::<Option<Vec<_>>>()?
        } else {
            vec![collect(&recipe.symbol, &recipe.foreground)?]
        };
        layers.sort_by_key(|(s, _)| match s.group {
            InsigniaGroup::Stripes => 0,
            InsigniaGroup::Center => 1,
            _ => 2,
        });
        Some(Self {
            shape: recipe.shape,
            background: color(&recipe.background)?,
            layers,
        })
    }

    pub(super) fn render(self, glyphs: Vec<Vec<u8>>) -> Result<Vec<u8>, StoreError> {
        let options = usvg::Options {
            image_href_resolver: usvg::ImageHrefResolver {
                resolve_data: Box::new(|_, _, _| None),
                resolve_string: Box::new(|_, _| None),
            },
            ..Default::default()
        };
        let (outline, h) = orbit_application::crest_outline(self.shape);
        let background = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="{h}"><g fill="{}">{outline}</g></svg>"#,
            self.background
        );
        let bg =
            usvg::Tree::from_str(&background, &options).map_err(|_| StoreError::CorruptData)?;
        let mut out = tiny_skia::Pixmap::new(300, h * 3).ok_or(StoreError::Unavailable)?;
        resvg::render(
            &bg,
            tiny_skia::Transform::from_scale(3., 3.),
            &mut out.as_mut(),
        );
        for ((_, color), bytes) in self.layers.iter().zip(glyphs) {
            let tree =
                usvg::Tree::from_data(&bytes, &options).map_err(|_| StoreError::CorruptData)?;
            let size = tree.size();
            let scale = 234. / size.width().max(size.height());
            let dx = (300. - size.width() * scale) / 2.;
            let dy = (h as f32 * 3. - size.height() * scale) / 2.;
            let mut mask = tiny_skia::Pixmap::new(300, h * 3).ok_or(StoreError::Unavailable)?;
            resvg::render(
                &tree,
                tiny_skia::Transform::from_row(scale, 0., 0., scale, dx, dy),
                &mut mask.as_mut(),
            );
            for (pixel, ink) in out
                .data_mut()
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(mask.pixels())
            {
                let opacity = u32::from(ink.alpha());
                let edge = u32::from(pixel[3]);
                for channel in 0..3 {
                    let filled = u32::from(color[channel]) * edge / 255;
                    pixel[channel] = ((filled * opacity
                        + u32::from(pixel[channel]) * (255 - opacity))
                        / 255) as u8;
                }
            }
        }
        out.encode_png().map_err(|_| StoreError::Unavailable)
    }
}
