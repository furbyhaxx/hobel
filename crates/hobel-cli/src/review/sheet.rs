use std::path::{Path, PathBuf};

use image::{GenericImage, Rgba, RgbaImage, imageops};

use super::{View, io_error, parallel};
use crate::CliError;

const WIDTH: u32 = 1800;
const GAP: u32 = 8;

pub(super) fn compose(dir: &Path, views: &[View<'_>], columns: usize) -> Result<PathBuf, CliError> {
    let mut ratios = Vec::with_capacity(columns);
    let mut max_height = 1000;
    for view in &views[..columns] {
        let path = view.path(dir, "png");
        let (w, h) = image::image_dimensions(&path).map_err(|e| io_error(&path, e))?;
        ratios.push(w as f32 / h as f32);
        max_height = max_height.min(h);
    }
    let height =
        ((WIDTH - GAP * (columns as u32 - 1)) as f32 / ratios.iter().sum::<f32>()).round() as u32;
    let height = height.clamp(1, max_height);
    let widths: Vec<_> = ratios
        .iter()
        .map(|r| (r * height as f32).round() as u32)
        .collect();
    let width = widths.iter().sum::<u32>() + GAP * (columns as u32 - 1);
    let rows = (views.len() / columns) as u32;
    let mut sheet = RgbaImage::from_pixel(
        width,
        rows * height + GAP * (rows - 1),
        Rgba([108, 112, 120, 255]),
    );
    for (row, cells) in views.chunks(columns).enumerate() {
        let tiles = parallel(cells, |view| {
            let path = view.path(dir, "png");
            let src = image::open(&path)
                .map_err(|e| io_error(&path, e))?
                .into_rgba8();
            let w = (src.width() as f32 / src.height() as f32 * height as f32).round() as u32;
            if src.height() == height {
                return Ok(src);
            }
            Ok(imageops::resize(
                &src,
                w,
                height,
                imageops::FilterType::Triangle,
            ))
        })?;
        let mut x = 0;
        for tile in tiles {
            sheet
                .copy_from(&tile, x, row as u32 * (height + GAP))
                .map_err(|e| io_error(dir, e))?;
            x += tile.width() + GAP;
        }
    }
    let path = dir.join(format!("sheet-{}.png", views[0].scene));
    sheet.save(&path).map_err(|e| io_error(&path, e))?;
    Ok(path)
}
