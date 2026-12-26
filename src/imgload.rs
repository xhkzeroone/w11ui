//! Trình tải ảnh `file://` cho egui, tự thu nhỏ ảnh.
//!
//! Trình tải mặc định của egui_extras nạp ảnh nguyên cỡ: ảnh panorama 19000 px vượt giới hạn
//! texture của GPU (thường 8192) và làm app crash; trăm thumbnail ảnh 24 MP cũng ngốn hàng GB.
//! Trình này giải mã ở luồng nền và thu nhỏ theo cỡ cần vẽ (bậc 256…4096 px).
//! SVG, GIF động và mọi URI khác vẫn để trình tải của egui_extras lo.

use egui::load::{ImageLoadResult, ImageLoader, ImagePoll, LoadError, SizeHint};
use egui::{ColorImage, Context};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const RASTER: &[&str] = &["png", "jpg", "jpeg", "jfif", "webp", "bmp", "ico", "tif", "tiff"];
const MAX_SIDE: u32 = 4096;

type Slot = Option<Result<Arc<ColorImage>, String>>;

#[derive(Default)]
pub struct ScaledImageLoader {
    cache: Mutex<HashMap<(String, u32), Arc<Mutex<Slot>>>>,
}

/// Cài trình tải; gọi SAU `egui_extras::install_image_loaders` để được ưu tiên.
pub fn install(ctx: &Context) {
    ctx.add_image_loader(Arc::new(ScaledImageLoader::default()));
}

fn bucket(hint: SizeHint, ppp: f32) -> u32 {
    let want = match hint {
        SizeHint::Width(w) => w,
        SizeHint::Height(h) => h,
        SizeHint::Size { width, height, .. } => width.max(height),
        SizeHint::Scale(_) => MAX_SIDE,
    } as f32
        * ppp;
    let mut b = 256;
    while (b as f32) < want && b < MAX_SIDE {
        b *= 2;
    }
    b
}

fn decode(path: &str, side: u32) -> Result<Arc<ColorImage>, String> {
    let img = image::ImageReader::open(path)
        .map_err(|e| e.to_string())?
        .with_guessed_format()
        .map_err(|e| e.to_string())?
        .decode()
        .map_err(|e| e.to_string())?;
    let img = if img.width() > side || img.height() > side { img.thumbnail(side, side) } else { img };
    let rgba = img.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Ok(Arc::new(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw())))
}

impl ImageLoader for ScaledImageLoader {
    fn id(&self) -> &str {
        concat!(module_path!(), "::ScaledImageLoader")
    }

    fn load(&self, ctx: &Context, uri: &str, hint: SizeHint) -> ImageLoadResult {
        let Some(path) = uri.strip_prefix("file://") else { return Err(LoadError::NotSupported) };
        let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
        if !RASTER.contains(&ext.as_str()) {
            return Err(LoadError::NotSupported);
        }
        let side = bucket(hint, ctx.pixels_per_point()).min(ctx.input(|i| i.max_texture_side) as u32);
        let slot = {
            let mut cache = self.cache.lock().unwrap();
            let key = (uri.to_string(), side);
            if let Some(s) = cache.get(&key) {
                s.clone()
            } else {
                let s: Arc<Mutex<Slot>> = Arc::new(Mutex::new(None));
                cache.insert(key, s.clone());
                let (s2, ctx2, p) = (s.clone(), ctx.clone(), path.to_string());
                std::thread::Builder::new()
                    .name("w11ui-img".into())
                    .spawn(move || {
                        *s2.lock().unwrap() = Some(decode(&p, side));
                        ctx2.request_repaint();
                    })
                    .ok();
                s
            }
        };
        let r = slot.lock().unwrap().clone();
        match r {
            None => Ok(ImagePoll::Pending { size: None }),
            Some(Ok(image)) => Ok(ImagePoll::Ready { image }),
            Some(Err(e)) => Err(LoadError::Loading(e)),
        }
    }

    fn forget(&self, uri: &str) {
        self.cache.lock().unwrap().retain(|(u, _), _| u != uri);
    }

    fn forget_all(&self) {
        self.cache.lock().unwrap().clear();
    }

    fn byte_size(&self) -> usize {
        self.cache
            .lock()
            .unwrap()
            .values()
            .map(|s| match &*s.lock().unwrap() {
                Some(Ok(i)) => i.pixels().len() * 4,
                _ => 0,
            })
            .sum()
    }

    fn has_pending(&self) -> bool {
        self.cache.lock().unwrap().values().any(|s| s.lock().unwrap().is_none())
    }
}
