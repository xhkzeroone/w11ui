//! Trình tải ảnh `file://` cho egui, tự thu nhỏ ảnh.
//!
//! Trình tải mặc định của egui_extras nạp ảnh nguyên cỡ: ảnh panorama 19000 px vượt giới hạn
//! texture của GPU (thường 8192) và làm app crash; trăm thumbnail ảnh 24 MP cũng ngốn hàng GB.
//! Trình này giải mã ở luồng nền và thu nhỏ theo cỡ cần vẽ (bậc 256…4096 px).
//! GIF và WebP động chỉ lấy khung hình đầu. SVG `file://` (icon theme…) cũng được dựng ở luồng nền,
//! đúng cỡ cần vẽ: trình tải SVG của egui_extras dựng ngay trên luồng giao diện, cả trăm icon
//! trong một khung hình làm app khựng. SVG nhúng (`bytes://`) và URI khác vẫn để egui_extras lo.
//! SVG dựng với font hệ thống (chữ `<text>`; nạp một lần, chỉ khi có file cần) và thư mục của nó
//! (ảnh nhúng theo đường dẫn tương đối); màu CSS `light-dark(…)` resvg chưa hiểu: xem [`svg_fix`].

use egui::load::{ImageLoadResult, ImageLoader, ImagePoll, LoadError, SizeHint, SizedTexture, TextureLoadResult, TextureLoader, TexturePoll};
use egui::{ColorImage, Context, TextureHandle, TextureOptions, Vec2};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const RASTER: &[&str] = &["png", "jpg", "jpeg", "jfif", "webp", "gif", "bmp", "ico", "tif", "tiff", "avif"];
/// Video: thumbnail là một khung hình (ffmpegthumbnailer, không có thì ffmpeg), tối đa 512 px.
const VIDEO: &[&str] = &["mp4", "mkv", "webm", "avi", "mov", "wmv", "flv", "m4v", "mpg", "mpeg", "ts", "3gp", "ogv"];
const VIDEO_MAX: u32 = 512;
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
    // egui gắn số khung hình vào URI của GIF/WebP ("…/a.gif#0"): thumbnail lấy khung đầu
    let path = match path.rsplit_once('#') {
        Some((p, n)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => p,
        _ => path,
    };
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    (RASTER.contains(&ext.as_str()) || VIDEO.contains(&ext.as_str()) || ext == "svg").then_some(path)
}

fn is_svg(path: &str) -> bool {
    path.rsplit('.').next().is_some_and(|e| e.eq_ignore_ascii_case("svg"))
}

fn is_video(path: &str) -> bool {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    VIDEO.contains(&ext.as_str())
}

fn side_for(ctx: &Context, hint: SizeHint, path: &str) -> u32 {
    let max = ctx.input(|i| i.max_texture_side) as u32;
    if is_svg(path) {
        // vector: dựng đúng cỡ vẽ (điểm ảnh thật), không làm tròn lên bậc 256
        let want = match hint {
            SizeHint::Width(w) => w,
            SizeHint::Height(h) => h,
            SizeHint::Size { width, height, .. } => width.max(height),
            SizeHint::Scale(_) => 256,
        };
        return want.clamp(1, max.min(MAX_SIDE));
    }
    let s = bucket(hint, 1.0).min(max);
    if is_video(path) { s.min(VIDEO_MAX) } else { s }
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

/// Font hệ thống cho chữ trong SVG: nạp lần đầu có SVG chứa `<text` (icon theme thì không).
/// Họ chung (`sans-serif`, `serif`, `monospace`…) lấy từ fontconfig như mọi app: fontdb mặc định
/// gọi chúng là Arial, Times New Roman…, máy không có thì chữ biến mất.
pub fn svg_fonts() -> Arc<resvg::usvg::fontdb::Database> {
    static DB: std::sync::OnceLock<Arc<resvg::usvg::fontdb::Database>> = std::sync::OnceLock::new();
    DB.get_or_init(|| {
        let mut db = resvg::usvg::fontdb::Database::new();
        db.load_system_fonts();
        let has = |db: &resvg::usvg::fontdb::Database, name: &str| db.faces().any(|f| f.families.iter().any(|(n, _)| n == name));
        for generic in ["sans-serif", "serif", "monospace", "cursive", "fantasy"] {
            let Some(name) = fc_family(generic).filter(|n| has(&db, n)) else { continue };
            match generic {
                "sans-serif" => db.set_sans_serif_family(name),
                "serif" => db.set_serif_family(name),
                "monospace" => db.set_monospace_family(name),
                "cursive" => db.set_cursive_family(name),
                _ => db.set_fantasy_family(name),
            }
        }
        Arc::new(db)
    })
    .clone()
}

/// Họ font fontconfig chọn cho `pattern` (`fc-match`).
fn fc_family(pattern: &str) -> Option<String> {
    let out = std::process::Command::new("fc-match").args(["-f", "%{family[0]}", pattern]).stderr(std::process::Stdio::null()).output().ok()?;
    let s = String::from_utf8(out.stdout).ok()?.trim().to_string();
    (out.status.success() && !s.is_empty()).then_some(s)
}

/// Tuỳ chọn dựng SVG `data` đọc từ `path`: thư mục của file cho ảnh nhúng tương đối, font hệ
/// thống khi file có chữ (chữ không ghi font: họ `serif`, như trình duyệt).
pub fn svg_options(path: &std::path::Path, data: &[u8]) -> resvg::usvg::Options<'static> {
    let mut opt = resvg::usvg::Options { resources_dir: path.parent().map(|p| p.to_path_buf()), ..Default::default() };
    if data.windows(5).any(|w| w == b"<text") {
        opt.fontdb = svg_fonts();
        opt.font_family = "serif".into();
    }
    opt
}

/// Đổi `light-dark(A, B)` (CSS Color 5, draw.io xuất cho nền và chữ) thành `A`: resvg chưa hiểu,
/// bỏ cả thuộc tính, nền thành trong suốt và chữ tối nằm trên nền tối của app. SVG vẫn là tài
/// liệu sáng như trình duyệt vẽ khi không có chế độ tối.
pub fn svg_fix(data: &[u8]) -> std::borrow::Cow<'_, [u8]> {
    const KEY: &[u8] = b"light-dark(";
    if !data.windows(KEY.len()).any(|w| w == KEY) {
        return std::borrow::Cow::Borrowed(data);
    }
    let mut out = Vec::with_capacity(data.len());
    let mut i = 0;
    while i < data.len() {
        if data[i..].starts_with(KEY) {
            // đối số đầu: tới dấu phẩy ở mức ngoặc 0; rồi bỏ tới ngoặc đóng khớp
            let mut j = i + KEY.len();
            let (mut depth, mut comma) = (0i32, None);
            while j < data.len() {
                match data[j] {
                    b'(' => depth += 1,
                    b')' if depth == 0 => break,
                    b')' => depth -= 1,
                    b',' if depth == 0 && comma.is_none() => comma = Some(j),
                    _ => {}
                }
                j += 1;
            }
            if let (Some(c), true) = (comma, j < data.len()) {
                out.extend_from_slice(data[i + KEY.len()..c].trim_ascii());
                i = j + 1;
                continue;
            }
        }
        out.push(data[i]);
        i += 1;
    }
    std::borrow::Cow::Owned(out)
}

fn decode(path: &str, side: u32) -> Result<Arc<ColorImage>, String> {
    if is_svg(path) {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        let bytes = svg_fix(&bytes);
        let hint = SizeHint::Size { width: side, height: side, maintain_aspect_ratio: true };
        let opt = svg_options(std::path::Path::new(path), &bytes);
        return egui_extras::image::load_svg_bytes_with_size(&bytes, hint, &opt).map(Arc::new);
    }
    // Thumbnail nhỏ: dùng cache thumbnail chung của freedesktop (Dolphin, Gwenview… cũng dùng)
    let thumb_dir = thumb_dir(side);
    if let Some(dir) = &thumb_dir {
        if let Some(img) = read_thumb(dir, path) {
            return Ok(img);
        }
    }
    let img = if is_video(path) {
        video_frame(path, side)?
    } else {
        image::ImageReader::open(path)
            .map_err(|e| e.to_string())?
            .with_guessed_format()
            .map_err(|e| e.to_string())?
            .decode()
            .map_err(|e| e.to_string())?
    };
    let source = Vec2::new(img.width() as f32, img.height() as f32);
    let img = if img.width() > side || img.height() > side {
        // `thumbnail` (lấy trung bình theo vùng) nhanh hơn nhiều bộ lọc CatmullRom, đủ đẹp khi thu nhỏ
        img.thumbnail(side, side)
    } else {
        img
    };
    let rgba = img.to_rgba8();
    if let Some(dir) = &thumb_dir {
        write_thumb(dir, path, &rgba, source);
    }
    let size = [rgba.width() as usize, rgba.height() as usize];
    // source_size = cỡ gốc, để egui bố trí ảnh theo cỡ thật dù texture đã thu nhỏ
    Ok(Arc::new(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()).with_source_size(source)))
}

/// Một khung hình của video (ở ~10% thời lượng, bỏ qua màn đen đầu), cạnh dài `side` px.
fn video_frame(path: &str, side: u32) -> Result<image::DynamicImage, String> {
    use std::process::{Command, Stdio};
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let tmp = std::env::temp_dir().join(format!("w11ui-vthumb-{}-{}.png", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let run = |c: &mut Command| c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
    let ok = run(Command::new("ffmpegthumbnailer").arg("-i").arg(path).arg("-o").arg(&tmp).args(["-s", &side.to_string(), "-t", "10%", "-c", "png"]))
        || run(Command::new("ffmpeg").args(["-nostdin", "-loglevel", "error", "-y", "-ss", "3", "-i"]).arg(path).args([
            "-frames:v",
            "1",
            "-vf",
            &format!("scale='min({side},iw)':-2"),
        ]).arg(&tmp))
        || run(Command::new("ffmpeg").args(["-nostdin", "-loglevel", "error", "-y", "-i"]).arg(path).args(["-frames:v", "1", "-vf", &format!("scale='min({side},iw)':-2")]).arg(&tmp));
    let r = if ok { image::open(&tmp).map_err(|e| e.to_string()) } else { Err("no video thumbnailer (ffmpegthumbnailer / ffmpeg)".into()) };
    let _ = std::fs::remove_file(&tmp);
    r
}

// ---------------------------------------------------------------------------------------------
// Cache thumbnail freedesktop: ~/.cache/thumbnails/{large,x-large}/<md5(uri)>.png

/// Thư mục cache cho bậc cỡ này (chỉ bậc 256 = large, 512 = x-large).
fn thumb_dir(side: u32) -> Option<std::path::PathBuf> {
    let sub = match side {
        256 => "large",
        512 => "x-large",
        _ => return None,
    };
    let base = match std::env::var_os("XDG_CACHE_HOME") {
        Some(d) if !d.is_empty() => std::path::PathBuf::from(d),
        _ => crate::xdg::home().join(".cache"),
    };
    Some(base.join("thumbnails").join(sub))
}

fn file_uri(path: &str) -> String {
    let mut s = String::from("file://");
    for b in path.bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~!$&'()*+,;=:@".contains(&b) {
            s.push(b as char);
        } else {
            s.push_str(&format!("%{b:02X}"));
        }
    }
    s
}

fn mtime_secs(path: &str) -> Option<u64> {
    std::fs::metadata(path).ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs())
}

fn read_thumb(dir: &std::path::Path, path: &str) -> Option<Arc<ColorImage>> {
    let uri = file_uri(path);
    let f = std::fs::File::open(dir.join(format!("{:x}.png", md5::compute(uri.as_bytes())))).ok()?;
    let mut dec = png::Decoder::new(std::io::BufReader::new(f));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
    let mut reader = dec.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut buf).ok()?;
    let info = reader.info();
    let text = |k: &str| info.uncompressed_latin1_text.iter().find(|t| t.keyword == k).map(|t| t.text.clone());
    // thumbnail cũ (file đã sửa) hoặc của file khác: bỏ qua
    if text("Thumb::URI").as_deref() != Some(uri.as_str()) || text("Thumb::MTime").and_then(|m| m.parse().ok()) != mtime_secs(path) {
        return None;
    }
    let (w, h) = (frame.width as usize, frame.height as usize);
    let rgba: Vec<u8> = match frame.color_type {
        png::ColorType::Rgba => buf[..w * h * 4].to_vec(),
        png::ColorType::GrayscaleAlpha => buf[..w * h * 2].chunks(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        _ => return None,
    };
    let num = |k: &str| text(k).and_then(|v| v.parse::<f32>().ok());
    let source = match (num("Thumb::Image::Width"), num("Thumb::Image::Height")) {
        (Some(sw), Some(sh)) => Vec2::new(sw, sh),
        _ => Vec2::new(w as f32, h as f32),
    };
    Some(Arc::new(ColorImage::from_rgba_unmultiplied([w, h], &rgba).with_source_size(source)))
}

fn write_thumb(dir: &std::path::Path, path: &str, img: &image::RgbaImage, source: Vec2) {
    if std::path::Path::new(path).starts_with(dir.parent().unwrap_or(dir)) {
        return;
    }
    let Some(mtime) = mtime_secs(path) else { return };
    let uri = file_uri(path);
    let name = format!("{:x}.png", md5::compute(uri.as_bytes()));
    let _ = std::fs::create_dir_all(dir);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
    }
    let tmp = dir.join(format!(".{name}.{}", std::process::id()));
    let ok = (|| -> Option<()> {
        let f = std::fs::File::create(&tmp).ok()?;
        let mut enc = png::Encoder::new(std::io::BufWriter::new(f), img.width(), img.height());
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.add_text_chunk("Thumb::URI".into(), uri.clone()).ok()?;
        enc.add_text_chunk("Thumb::MTime".into(), mtime.to_string()).ok()?;
        enc.add_text_chunk("Thumb::Image::Width".into(), (source.x as u32).to_string()).ok()?;
        enc.add_text_chunk("Thumb::Image::Height".into(), (source.y as u32).to_string()).ok()?;
        enc.add_text_chunk("Software".into(), "w11ui".into()).ok()?;
        let mut w = enc.write_header().ok()?;
        w.write_image_data(img.as_raw()).ok()?;
        w.finish().ok()
    })();
    if ok.is_some() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
        }
        let _ = std::fs::rename(&tmp, dir.join(name));
    } else {
        let _ = std::fs::remove_file(&tmp);
    }
}

// ---------------------------------------------------------------------------------------------
// Nhóm luồng giải mã: số luồng có hạn; ảnh yêu cầu sau cùng (đang hiện trên màn hình) làm trước.

type Job = Box<dyn FnOnce() + Send>;

struct Pool {
    jobs: Mutex<Vec<Job>>,
    cv: std::sync::Condvar,
}

fn pool() -> &'static Pool {
    static POOL: std::sync::OnceLock<&'static Pool> = std::sync::OnceLock::new();
    POOL.get_or_init(|| {
        let p: &'static Pool = Box::leak(Box::new(Pool { jobs: Mutex::new(vec![]), cv: std::sync::Condvar::new() }));
        let n = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 8);
        for i in 0..n {
            let _ = std::thread::Builder::new().name(format!("w11ui-img-{i}")).spawn(move || {
                loop {
                    let job = {
                        let mut q = p.jobs.lock().unwrap();
                        loop {
                            if let Some(j) = q.pop() {
                                break j;
                            }
                            q = p.cv.wait(q).unwrap();
                        }
                    };
                    job();
                }
            });
        }
        p
    })
}

fn spawn_job(job: Job) {
    let p = pool();
    p.jobs.lock().unwrap().push(job);
    p.cv.notify_one();
}

impl ImageLoader for ScaledImageLoader {
    fn id(&self) -> &str {
        concat!(module_path!(), "::ScaledImageLoader")
    }

    fn load(&self, ctx: &Context, uri: &str, hint: SizeHint) -> ImageLoadResult {
        let Some(path) = raster_path(uri) else { return Err(LoadError::NotSupported) };
        let side = side_for(ctx, hint, path);
        let slot = {
            let mut cache = self.cache.lock().unwrap();
            let key = (uri.to_string(), side);
            if let Some(s) = cache.get(&key) {
                s.clone()
            } else {
                let s: Arc<Mutex<Slot>> = Arc::new(Mutex::new(None));
                cache.insert(key, s.clone());
                let (s2, ctx2, p) = (s.clone(), ctx.clone(), path.to_string());
                spawn_job(Box::new(move || {
                    *s2.lock().unwrap() = Some(decode(&p, side));
                    ctx2.request_repaint();
                }));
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
        let Some(path) = raster_path(uri) else { return Err(LoadError::NotSupported) };
        let side = side_for(ctx, hint, path);
        let key = (uri.to_string(), options, side);
        {
            let mut c = self.cache.lock().unwrap();
            let pass = c.0;
            if let Some(e) = c.1.get_mut(&key) {
                e.last_used = pass;
                return Ok(TexturePoll::Ready { texture: SizedTexture::new(e.handle.id(), e.source) });
            }
            // Bậc cần chưa có: tạm dùng bậc gần nhất đã có (đỡ nháy vòng xoay khi đổi cỡ). Trừ SVG:
            // icon phóng to mờ rồi mới nét là đổi hình giữa chừng; để trống rồi hiện dần thì hơn.
            let svg = is_svg(path);
            let near = c.1.iter().filter(|_| !svg).filter(|((u, o, _), _)| u == uri && *o == options).max_by_key(|((_, _, s), _)| *s).map(|(_, e)| SizedTexture::new(e.handle.id(), e.source));
            drop(c);
            match ctx.try_load_image(uri, hint)? {
                ImagePoll::Pending { size } => {
                    if let Some(texture) = near {
                        return Ok(TexturePoll::Ready { texture });
                    }
                    // Cỡ lớn (khung xem trước, Quick Look) chưa có: nạp trước bản 256 px (thường có
                    // sẵn trong cache thumbnail) để hiện ngay, rồi thay bằng bản nét khi xong.
                    if side > 256 && !svg {
                        if let Ok(TexturePoll::Ready { texture }) = self.load(ctx, uri, options, SizeHint::Size { width: 256, height: 256, maintain_aspect_ratio: true }) {
                            return Ok(TexturePoll::Ready { texture });
                        }
                    }
                    return Ok(TexturePoll::Pending { size });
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
        // Giữ texture tới khi quá ngân sách bộ nhớ; khi quá thì bỏ cái lâu không vẽ nhất trước
        // (trước đây bỏ sau ~10 giây không vẽ: cuộn lại là phải nạp lại, hiện vòng xoay).
        const BUDGET: usize = 256 * 1024 * 1024;
        let mut total: usize = c.1.values().map(|e| e.handle.byte_size()).sum();
        if total > BUDGET {
            let mut old: Vec<_> = c.1.iter().filter(|(_, e)| pass_index.saturating_sub(e.last_used) > 2).map(|(k, e)| (e.last_used, k.clone())).collect();
            old.sort_by_key(|(u, _)| *u);
            for (_, k) in old {
                if total <= BUDGET {
                    break;
                }
                if let Some(e) = c.1.remove(&k) {
                    total -= e.handle.byte_size();
                }
            }
        }
    }

    fn byte_size(&self) -> usize {
        self.cache.lock().unwrap().1.values().map(|e| e.handle.byte_size()).sum()
    }
}

#[cfg(test)]
mod svg_tests {
    use super::{decode, svg_fix};

    /// Chữ `<text>` có mặt: đếm điểm ảnh màu chữ (cần font hệ thống, như trên máy người dùng).
    #[test]
    fn text_is_drawn() {
        let dir = std::env::temp_dir().join(format!("w11ui-svg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut n = 0;
        for (name, family) in [("sans.svg", "font-family=\"sans-serif\""), ("none.svg", "")] {
            let p = dir.join(name);
            let svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="100"><rect width="400" height="100" fill="#ffffff"/><text x="10" y="70" {family} font-size="60" fill="#ff0000">Xin chào</text></svg>"##);
            std::fs::write(&p, svg).unwrap();
            let img = decode(p.to_str().unwrap(), 400).unwrap();
            let red = img.pixels().iter().filter(|c| c.r() > 200 && c.g() < 80 && c.b() < 80).count();
            assert!(red > 500, "{name}: {red} red pixels");
            n += 1;
        }
        assert_eq!(n, 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn light_dark_takes_the_light_colour() {
        let s = br##"<rect style="fill: light-dark(rgb(248, 249, 250), rgb(22, 23, 24));" fill="light-dark(#fff, #000)"/>"##;
        assert_eq!(&*svg_fix(s), br##"<rect style="fill: rgb(248, 249, 250);" fill="#fff"/>"##);
        let plain = b"<rect fill=\"red\"/>";
        assert!(matches!(svg_fix(plain), std::borrow::Cow::Borrowed(_)));
    }
}
