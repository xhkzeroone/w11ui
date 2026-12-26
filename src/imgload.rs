//! Trình tải ảnh `file://` cho egui, tự thu nhỏ ảnh.
//!
//! Trình tải mặc định của egui_extras nạp ảnh nguyên cỡ: ảnh panorama 19000 px vượt giới hạn
//! texture của GPU (thường 8192) và làm app crash; trăm thumbnail ảnh 24 MP cũng ngốn hàng GB.
//! Trình này giải mã ở luồng nền và thu nhỏ theo cỡ cần vẽ (bậc 256…4096 px).
//! SVG, GIF động và mọi URI khác vẫn để trình tải của egui_extras lo.

use egui::load::{ImageLoadResult, ImageLoader, ImagePoll, LoadError, SizeHint, SizedTexture, TextureLoadResult, TextureLoader, TexturePoll};
use egui::{ColorImage, Context, TextureHandle, TextureOptions, Vec2};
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
    let images = Arc::new(ScaledImageLoader::default());
    ctx.add_image_loader(images.clone());
    // Tầng texture mặc định của egui chỉ giữ MỘT texture cho mỗi URI ảnh (bất kể cỡ):
    // thumbnail 256 px nạp trước sẽ bị phóng to cho Quick Look -> vỡ hình.
    // Tầng này giữ texture theo (URI, bậc cỡ).
    ctx.add_texture_loader(Arc::new(ScaledTextureLoader { images, cache: Mutex::default() }));
}

fn raster_path(uri: &str) -> Option<&str> {
    let path = uri.strip_prefix("file://")?;
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    RASTER.contains(&ext.as_str()).then_some(path)
}

fn side_for(ctx: &Context, hint: SizeHint) -> u32 {
    bucket(hint, 1.0).min(ctx.input(|i| i.max_texture_side) as u32)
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
    let source = Vec2::new(img.width() as f32, img.height() as f32);
    let img = if img.width() > side || img.height() > side {
        img.resize(side, side, image::imageops::FilterType::CatmullRom)
    } else {
        img
    };
    let rgba = img.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    // source_size = cỡ gốc, để egui bố trí ảnh theo cỡ thật dù texture đã thu nhỏ
    Ok(Arc::new(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()).with_source_size(source)))
}

impl ImageLoader for ScaledImageLoader {
    fn id(&self) -> &str {
        concat!(module_path!(), "::ScaledImageLoader")
    }

    fn load(&self, ctx: &Context, uri: &str, hint: SizeHint) -> ImageLoadResult {
        let Some(path) = raster_path(uri) else { return Err(LoadError::NotSupported) };
        let side = side_for(ctx, hint);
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

impl ScaledImageLoader {
    fn forget_one(&self, uri: &str, side: u32) {
        self.cache.lock().unwrap().remove(&(uri.to_string(), side));
    }
}

struct TexEntry {
    handle: TextureHandle,
    source: Vec2,
    last_used: u64,
}

/// Texture cache theo (URI, tuỳ chọn texture, bậc cỡ) cho ảnh raster `file://`.
pub struct ScaledTextureLoader {
    images: Arc<ScaledImageLoader>,
    cache: Mutex<(u64, HashMap<(String, TextureOptions, u32), TexEntry>)>,
}

impl TextureLoader for ScaledTextureLoader {
    fn id(&self) -> &str {
        concat!(module_path!(), "::ScaledTextureLoader")
    }

    fn load(&self, ctx: &Context, uri: &str, options: TextureOptions, hint: SizeHint) -> TextureLoadResult {
        if raster_path(uri).is_none() {
            return Err(LoadError::NotSupported);
        }
        let side = side_for(ctx, hint);
        let key = (uri.to_string(), options, side);
        {
            let mut c = self.cache.lock().unwrap();
            let pass = c.0;
            if let Some(e) = c.1.get_mut(&key) {
                e.last_used = pass;
                return Ok(TexturePoll::Ready { texture: SizedTexture::new(e.handle.id(), e.source) });
            }
            // Bậc cần chưa có: tạm dùng bậc gần nhất đã có (đỡ nháy vòng xoay khi đổi cỡ)
            let near = c.1.iter().filter(|((u, o, _), _)| u == uri && *o == options).max_by_key(|((_, _, s), _)| *s).map(|(_, e)| SizedTexture::new(e.handle.id(), e.source));
            drop(c);
            match ctx.try_load_image(uri, hint)? {
                ImagePoll::Pending { size } => {
                    return Ok(match near {
                        Some(texture) => TexturePoll::Ready { texture },
                        None => TexturePoll::Pending { size },
                    })
                }
                ImagePoll::Ready { image } => {
                    let source = image.source_size();
                    let handle = ctx.load_texture(uri, image, options);
                    let texture = SizedTexture::new(handle.id(), source);
                    self.images.forget_one(uri, side);
                    let mut c = self.cache.lock().unwrap();
                    let pass = c.0;
                    c.1.insert(key, TexEntry { handle, source, last_used: pass });
                    Ok(TexturePoll::Ready { texture })
                }
            }
        }
    }

    fn forget(&self, uri: &str) {
        self.cache.lock().unwrap().1.retain(|(u, _, _), _| u != uri);
    }

    fn forget_all(&self) {
        self.cache.lock().unwrap().1.clear();
    }

    fn end_pass(&self, pass_index: u64) {
        let mut c = self.cache.lock().unwrap();
        c.0 = pass_index;
        // Bỏ texture không vẽ trong ~10 giây (giải phóng VRAM)
        c.1.retain(|_, e| pass_index.saturating_sub(e.last_used) < 600);
    }

    fn byte_size(&self) -> usize {
        self.cache.lock().unwrap().1.values().map(|e| e.handle.byte_size()).sum()
    }
}
