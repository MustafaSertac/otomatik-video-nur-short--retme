//! İş akışını anlatan 14 bölümlük animasyon: assets/akis.mp4, akis.gif ve akis.html.
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::LazyLock;

use ab_glyph::{Font, FontRef, ScaleFont, point};
use tiny_skia::{Color, FillRule, LineJoin, Paint, PathBuilder, Pixmap, Rect, Stroke, Transform};

use crate::Result;

const W: u32 = 1000;
const H: u32 = 790;
const FPS: usize = 12;
const SECS: usize = 6;
const BG: &str = "#0a1321";
const PANEL: &str = "#142439";
const EDGE: &str = "#334c62";
const INK: &str = "#f1f7ff";
const MUTED: &str = "#adc2d8";
const MINT: &str = "#6ceac6";
const GOLD: &str = "#ffcd81";
const BLUE: &str = "#94baff";

/// Ajan, bölüm, dosya veya iş, açıklama, uyarı
pub const CHAPTERS: [[&str; 5]; 14] = [
    ["Video", "Yapım kaydı", "project.json", "Hedef süre, ses tercihi ve kaynak aynı kayda bağlanır.", "Devam ederken son onaylı sürümü aç."],
    ["Video", "Kaynak hangi yoldan gelir?", "Kaynak seçimi", "Kayıt, kitap ve özgün metin farklı adımlardan geçer.", "Özgün metni kitaptan alıntı gibi sunma."],
    ["Kesit", "Dersin içinden tek bölüm", "SECIM.json  +  kesit.mp3", "Başlangıç ve bitişi dinle. Dökümü aynı aralığa bağla.", "Hece kesildiyse sınırı düzelt ve tekrar dinle."],
    ["Risale Doğrulama", "Duyulan söz ve basılı metin", "tags.json  +  sources.md", "Satırı baskıyla karşılaştır. Açıklamayı alıntıdan ayır.", "Belirsiz sözü çıkar veya Kesit’e geri gönder."],
    ["Senaryo", "İlk üç saniyenin sınanması", "openings.json", "Üç açılışı anlam, merak ve süre açısından karşılaştır.", "Doğrulanmış alıntının sözcüklerini değiştirme."],
    ["Senaryo", "Sözden sahneye", "shotlist.json  +  sound_plan.md", "Her repliği kaynak satırına ve film zamanına bağla.", "Anlatım uzarsa sahne sürelerini yeniden ölç."],
    ["Video", "Her sahneye uygun görüntü", "Görüntü seçimi", "Her sahne için bir yol seç. Hepsi aynı kurguya gider.", "Ücretli işlem ve dışa yükleme için izin al."],
    ["Video", "İlk ve son kare", "visual.json  ·  9:16", "Codex kareleri hazırlar. Hydrogen sürekliliği inceler.", "Mekân veya karakter değişirse o kareyi düzelt."],
    ["Video", "Flow ile hareketli çekim", "Klip kaydı", "İki onaylı kareyi yükle. Çekimi tek kez başlat.", "Bağlantı koparsa yeniden göndermeden işi kontrol et."],
    ["Stok Video Üretme", "Stok görüntü denetimi", "HANDOFF.json", "Kimlik ve dosya özetini arşivle karşılaştır. Lisansı oku.", "Tekrar eden veya izni belirsiz klibi ele."],
    ["Dikey Kurgu", "Dikey film ve altyazı", "Claude Code  +  HyperFrames", "Klibi 9:16 kadraja al. Altyazıyı konuşmayla eşleştir.", "Yazı taşıyorsa satırı böl ve yeniden izle."],
    ["Dikey Kurgu", "Üç ayrı ses katmanı", "Konuşma  +  müzik  +  ortam", "Özgün ses veya izinli ElevenLabs anlatımı kullan.", "Konuşma sırasında müziği azalt. Geçişleri dinle."],
    ["Video", "Teslimden önce", "MP4  +  SRT", "Dosyayı aç. Süre, boyut, ses ve görüntüyü denetle.", "Sorun varsa yalnız ilgili aşamayı yeniden aç."],
    ["Video", "Revizyon nereye döner?", "Yeni sürüm", "Değişen bölümü ve komşu geçişleri tekrar kontrol et.", "Teslimi doğrula. Yayın kararını kullanıcı verir."],
];

static FONT: LazyLock<FontRef> = LazyLock::new(|| FontRef::try_from_slice(dejavu::sans::bold()).expect("DejaVu Sans"));

fn rgb(hex: &str) -> [u8; 3] { [1, 3, 5].map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("renk")) }

/// Yazının yatay dayanağı; dikeyde hep ortalanır.
#[derive(Clone, Copy)]
enum At { Left, Middle, Right }

struct Canvas(Pixmap);
#[allow(clippy::too_many_arguments)]
impl Canvas {
    fn paint(color: &str) -> Paint<'static> {
        let [r, g, b] = rgb(color);
        let mut paint = Paint::default();
        paint.set_color_rgba8(r, g, b, 255);
        paint
    }
    fn fill(&mut self, path: Option<tiny_skia::Path>, color: &str) {
        if let Some(p) = path { self.0.fill_path(&p, &Self::paint(color), FillRule::Winding, Transform::identity(), None); }
    }
    fn stroke(&mut self, path: Option<tiny_skia::Path>, color: &str, width: f32) {
        let stroke = Stroke { width, line_join: LineJoin::Round, ..Default::default() };
        if let Some(p) = path { self.0.stroke_path(&p, &Self::paint(color), &stroke, Transform::identity(), None); }
    }
    fn shape(points: &[(f32, f32)], close: bool) -> Option<tiny_skia::Path> {
        let mut b = PathBuilder::new();
        for (i, (x, y)) in points.iter().enumerate() { if i == 0 { b.move_to(*x, *y) } else { b.line_to(*x, *y) } }
        if close { b.close(); }
        b.finish()
    }
    fn round(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
        let (mut b, k) = (PathBuilder::new(), r * 0.4477);
        b.move_to(x + r, y);
        b.line_to(x + w - r, y);
        b.cubic_to(x + w - k, y, x + w, y + k, x + w, y + r);
        b.line_to(x + w, y + h - r);
        b.cubic_to(x + w, y + h - k, x + w - k, y + h, x + w - r, y + h);
        b.line_to(x + r, y + h);
        b.cubic_to(x + k, y + h, x, y + h - k, x, y + h - r);
        b.line_to(x, y + r);
        b.cubic_to(x, y + k, x + k, y, x + r, y);
        b.close();
        b.finish()
    }

    fn panel(&mut self, x: f32, y: f32, w: f32, h: f32, fill: &str, edge: Option<&str>, r: f32) {
        self.fill(Self::round(x, y, w, h, r.min(w / 2.0).min(h / 2.0)), fill);
        // Çerçeve kutunun içinde kalır.
        if let Some(e) = edge { self.stroke(Self::round(x + 1.5, y + 1.5, w - 3.0, h - 3.0, r - 1.5), e, 3.0); }
    }
    fn line(&mut self, points: &[(f32, f32)], color: &str, width: f32) { self.stroke(Self::shape(points, false), color, width); }
    fn oval(&mut self, x: f32, y: f32, a: f32, b: f32, color: &str) {
        self.fill(Rect::from_ltrb(x.min(a), y.min(b), x.max(a), y.max(b)).and_then(PathBuilder::from_oval), color);
    }
    fn dot(&mut self, x: f32, y: f32, r: f32, color: &str) { self.oval(x - r, y - r, x + r, y + r, color); }

    /// Sığmayan yazı küçülür.
    fn text(&mut self, x: f32, y: f32, text: &str, size: u32, color: &str, at: At, width: f32) {
        let font = |n: u32| FONT.as_scaled(n as f32 * FONT.height_unscaled() / FONT.units_per_em().unwrap_or(2048.0));
        let length = |n: u32| {
            let (f, mut last, mut sum) = (font(n), None, 0.0);
            for id in text.chars().map(|c| FONT.glyph_id(c)) { sum += last.map_or(0.0, |l| f.kern(l, id)) + f.h_advance(id); last = Some(id); }
            sum
        };
        let n = (1..=size).rev().find(|n| length(*n) <= width).unwrap_or(1);
        let (f, ink) = (font(n), rgb(color));
        let mut pen = match at { At::Left => x, At::Middle => x - length(n) / 2.0, At::Right => x - length(n) };
        let base = y + (f.ascent() + f.descent()) / 2.0;
        let mut last = None;
        for id in text.chars().map(|c| FONT.glyph_id(c)) {
            pen += last.map_or(0.0, |l| f.kern(l, id));
            if let Some(shape) = FONT.outline_glyph(id.with_scale_and_position(f.scale(), point(pen, base))) {
                let area = shape.px_bounds();
                let data = self.0.data_mut();
                shape.draw(|gx, gy, cover| {
                    let (px, py) = (area.min.x as i32 + gx as i32, area.min.y as i32 + gy as i32);
                    if !(0..W as i32).contains(&px) || !(0..H as i32).contains(&py) { return; }
                    let i = (py as usize * W as usize + px as usize) * 4;
                    for k in 0..3 { data[i + k] = (data[i + k] as f32 + (ink[k] as f32 - data[i + k] as f32) * cover.min(1.0)).round() as u8; }
                });
            }
            pen += f.h_advance(id);
            last = Some(id);
        }
    }
    fn center(&mut self, x: f32, y: f32, text: &str, size: u32, color: &str) { self.text(x, y, text, size, color, At::Middle, 940.0); }

    fn arrow(&mut self, x: f32, y: f32, z: f32, color: &str, t: f32) {
        self.line(&[(x, y), (z, y)], color, 4.0);
        self.line(&[(z - 10.0, y - 10.0), (z, y), (z - 10.0, y + 10.0)], color, 4.0);
        self.dot(x + (z - x) * (t * 1.15).min(1.0), y, 7.0, GOLD);
    }
    fn node(&mut self, x: f32, y: f32, w: f32, h: f32, text: &str, color: &str, size: u32) {
        self.panel(x, y, w, h, if color == MINT { "#193644" } else { PANEL }, Some(color), 18.0);
        self.text(x + w / 2.0, y + h / 2.0, text, size, INK, At::Middle, w - 20.0);
    }
    fn rows(&mut self, table: [(&str, &str); 3], phase: usize, t: f32) {
        for (j, (a, b)) in table.into_iter().enumerate() {
            let y = 214.0 + j as f32 * 113.0;
            let c = if phase == j { GOLD } else if phase > j { MINT } else { EDGE };
            self.node(45.0, y, 335.0, 90.0, a, c, 32);
            self.arrow(388.0, y + 45.0, 478.0, c, t);
            self.node(490.0, y, 465.0, 90.0, b, c, 32);
        }
    }
    fn wave(&mut self, x: f32, y: f32, w: usize, h: f32, color: &str) {
        for k in (0..w).step_by(7).map(|k| k as f32) {
            let a = h * (0.1 + 0.85 * ((k * 0.091).sin() * (k * 0.024).cos() * (k * 0.49).sin()).abs());
            self.line(&[(x + k, y - a), (x + k, y + a)], color, 4.0);
        }
    }
    /// examples/shotlist.json içindeki tohum örneğinin çizimi; `u` büyüme oranıdır.
    fn plant(&mut self, x: f32, y: f32, w: f32, h: f32, u: f32) {
        self.panel(x, y, w, h, "#23455a", None, 16.0);
        self.dot(x + w * 0.73, y + h * 0.20, w * 0.095, GOLD);
        let hills = [(0.0, 0.63), (0.25, 0.42), (0.67, 0.64), (1.0, 0.45), (1.0, 0.87), (0.0, 0.87)].map(|(a, b)| (x + w * a, y + h * b));
        self.fill(Self::shape(&hills, true), "#336474");
        self.panel(x, y + h * 0.73, w, h * 0.27, "#82624a", None, 14.0);
        let (cx, cy) = (x + w * 0.5, y + h * 0.78);
        self.dot(cx, cy, w * 0.045, GOLD);
        let v = cy - h * 0.43 * u;
        self.line(&[(cx, cy), (cx, v)], MINT, 5.0);
        for side in [-1.0, 1.0] { self.oval(cx, v, cx + side * w * 0.24 * u, v - h * 0.11 * u, MINT); }
    }
}

/// `i` numaralı bölümün `t` (0–1) anındaki karesi, RGBA.
pub fn frame(i: usize, t: f32) -> Vec<u8> {
    let mut c = Canvas(Pixmap::new(W, H).expect("kare"));
    let [r, g, b] = rgb(BG);
    c.0.fill(Color::from_rgba8(r, g, b, 255));
    let [agent, title, file, summary, rule] = CHAPTERS[i];
    let phase = ((t * 3.35) as usize).min(2);
    let step = |j: usize| if j <= phase { MINT } else { EDGE };

    for j in 0..CHAPTERS.len() { c.panel(40.0 + j as f32 * 66.0, 28.0, 59.0, 7.0, if j < i { MINT } else if j == i { GOLD } else { EDGE }, None, 3.0); }
    c.text(40.0, 86.0, agent, 36, MINT, At::Left, 940.0);
    c.text(957.0, 86.0, &format!("{:02} / {}", i + 1, CHAPTERS.len()), 30, MUTED, At::Right, 940.0);
    c.text(40.0, 150.0, title, 47, INK, At::Left, 920.0);
    for x in (40..970).step_by(24) { for y in (208..545).step_by(24) { c.dot(x as f32 + 0.5, y as f32 + 0.5, 1.3, "#223850"); } }
    match i {
        0 => {
            c.center(500.0, 237.0, "ÖRNEK YAPIM   /   DERS 01", 28, MUTED);
            for (j, (a, b)) in [("Süre", "30–40 sn"), ("Kadraj", "9:16"), ("Ses", "Özgün")].into_iter().enumerate() {
                let x = 45.0 + j as f32 * 310.0;
                c.panel(x, 288.0, 290.0, 151.0, PANEL, Some(step(j)), 18.0);
                c.center(x + 145.0, 330.0, a, 29, MUTED);
                c.center(x + 145.0, 391.0, b, 42, GOLD);
            }
            c.center(500.0, 502.0, "Kaynak  →  sürüm  →  görev dağılımı", 34, INK);
        }
        1 => c.rows([("Ders kaydı", "Kesit ve doğrulama"), ("Kitaptan okuma", "Baskıyla karşılaştır"), ("Özgün metin", "Doğrudan Senaryo")], phase, t),
        2 => {
            c.text(45.0, 243.0, "Ders zamanı", 32, MUTED, At::Left, 940.0);
            c.text(950.0, 243.0, "01:12 – 01:48", 34, GOLD, At::Right, 940.0);
            c.wave(54.0, 357.0, 890, 90.0, EDGE);
            c.panel(230.0, 278.0, 540.0, 158.0, "#133c43", Some(MINT), 12.0);
            c.wave(245.0, 357.0, 510, 74.0, MINT);
            let x = 235.0 + 530.0 * (t * 1.23).min(1.0);
            c.line(&[(x, 271.0), (x, 445.0)], GOLD, 5.0);
            c.center(230.0, 476.0, "00:00", 30, INK);
            c.center(770.0, 476.0, "00:36", 30, INK);
            c.center(500.0, 516.0, "Kesit zamanı", 29, MUTED);
        }
        3 => c.rows([("Duyulan söz", "Ses ve zaman kodu"), ("Matbu alıntı", "Eser, baskı, sayfa"), ("Kararsız duyum", "Senaryoya alma")], phase, t),
        4 => {
            for (j, (a, b)) in [("A", "Soru"), ("B", "Sahne"), ("C", "Merak")].into_iter().enumerate() {
                let x = 45.0 + j as f32 * 310.0;
                c.panel(x, 223.0, 289.0, 165.0, PANEL, Some(if j == phase && t < 0.8 { GOLD } else if t >= 0.8 && j == 1 { MINT } else { EDGE }), 18.0);
                c.center(x + 145.0, 272.0, a, 42, GOLD);
                c.center(x + 145.0, 341.0, b, 37, INK);
            }
            c.center(500.0, 442.0, "0–3 sn   ·   Bağımsız inceleme", 33, MUTED);
            c.center(500.0, 507.0, "Örnek seçim   →   B", 37, if t > 0.7 { MINT } else { MUTED });
        }
        5 => {
            c.text(45.0, 239.0, "Örnek film  /  36 saniye", 33, MUTED, At::Left, 940.0);
            for (x, w, a, b, color) in [(50.0, 196.0, "Giriş", "0–8 sn", BLUE), (250.0, 420.0, "Anlatım", "8–25 sn", MINT), (674.0, 276.0, "Kapanış", "25–36 sn", GOLD)] {
                c.panel(x, 296.0, w, 95.0, color, None, 18.0);
                c.center(x + w / 2.0, 343.0, a, 33, BG);
                c.center(x + w / 2.0, 433.0, b, 28, INK);
            }
            c.wave(55.0, 497.0, 887, 37.0, MUTED);
            let x = 50.0 + 900.0 * t;
            c.line(&[(x, 275.0), (x, 533.0)], INK, 4.0);
        }
        6 => c.rows([("Yeni çekim", "Kareler → Flow"), ("Stok video", "Arşiv ve lisans"), ("Kendi klibin", "Doğrudan kurgu")], phase, t),
        7 => {
            c.plant(76.0, 208.0, 153.0, 272.0, 0.12);
            c.plant(775.0, 208.0, 153.0, 272.0, 1.0);
            c.arrow(250.0, 336.0, 347.0, MINT, t);
            c.arrow(653.0, 336.0, 748.0, MINT, t);
            c.center(500.0, 296.0, "Aynı mekân", 34, INK);
            c.center(500.0, 349.0, "Aynı karakter", 34, INK);
            c.center(500.0, 408.0, "Süreklilik", 34, MINT);
            c.center(151.0, 519.0, "İlk kare", 30, INK);
            c.center(851.0, 519.0, "Son kare", 30, INK);
        }
        8 => {
            c.plant(66.0, 210.0, 180.0, 320.0, (t * 1.3).min(1.0));
            for (j, s) in ["Çekimi kaydet", "Klip kimliğini eşleştir", "Baş, orta ve sonu izle"].into_iter().enumerate() { c.node(310.0, 215.0 + 111.0 * j as f32, 635.0, 88.0, s, step(j), 35); }
        }
        9 => c.rows([("Arşiv taraması", "Kaynak ve klip kimliği"), ("Lisans kontrolü", "İzin ve kullanım koşulu"), ("Kadraj kontrolü", "9:16 kırpma ve filigran")], phase, t),
        10 => {
            c.plant(66.0, 210.0, 180.0, 320.0, 0.8);
            c.panel(78.0, 391.0, 156.0, 74.0, BG, None, 8.0);
            c.center(156.0, 412.0, "İki küçük", 23, INK);
            c.center(156.0, 443.0, "yaprak", 25, if t > 0.36 { GOLD } else { INK });
            let tracks: [(&str, &[f32], &str); 3] = [("Klip", &[0.32, 0.23, 0.45], BLUE), ("Yazı", &[0.19, 0.37, 0.44], GOLD), ("Ses", &[0.65, 0.35], MINT)];
            for (j, (name, blocks, color)) in tracks.into_iter().enumerate() {
                let (y, mut x) = (242.0 + 103.0 * j as f32, 404.0);
                c.text(300.0, y + 25.0, name, 31, MUTED, At::Left, 940.0);
                for size in blocks { c.panel(x, y, 535.0 * size - 6.0, 53.0, color, None, 8.0); x += 535.0 * size; }
            }
            let x = 404.0 + 528.0 * t;
            c.line(&[(x, 217.0), (x, 527.0)], INK, 4.0);
            c.dot(x, 217.0, 8.0, INK);
        }
        11 => {
            for (j, (name, color)) in [("Konuşma", MINT), ("Müzik", GOLD), ("Ortam", BLUE)].into_iter().enumerate() {
                let y = 264.0 + 110.0 * j as f32;
                c.text(48.0, y, name, 32, INK, At::Left, 940.0);
                for k in (0..668).step_by(7) {
                    let speaking = (81..315).contains(&k) || (419..622).contains(&k);
                    let k = k as f32;
                    let h = [if speaking { 43.0 } else { 3.0 }, if speaking { 14.0 } else { 37.0 }, 12.0][j];
                    let v = h * (0.17 + 0.8 * ((k * 0.069 + j as f32).sin() * (k * 0.65).cos()).abs());
                    c.line(&[(280.0 + k, y - v), (280.0 + k, y + v)], color, 4.0);
                }
            }
            let x = 280.0 + t * 667.0;
            c.line(&[(x, 211.0), (x, 530.0)], INK, 4.0);
        }
        12 => for (j, s) in ["MP4 açılıyor mu?", "Ses ve yazı eşleşiyor mu?", "Boyut sınıra uyuyor mu?"].into_iter().enumerate() {
            let y = 218.0 + 110.0 * j as f32;
            c.node(45.0, y, 650.0, 85.0, s, step(j), 33);
            if j <= phase { c.center(833.0, y + 42.0, "✓", 52, MINT) } else { c.center(833.0, y + 42.0, "···", 52, MUTED) }
        },
        _ => c.rows([("Sadece müzik", "Görüntüyü koru"), ("Yeni çekim", "Komşu planları izle"), ("Kaynak değişti", "Tekrar doğrula")], phase, t),
    }
    c.panel(28.0, 567.0, 944.0, 200.0, PANEL, None, 18.0);
    c.text(54.0, 608.0, file, 30, MINT, At::Left, 892.0);
    c.text(54.0, 666.0, summary, 35, INK, At::Left, 890.0);
    c.text(54.0, 724.0, rule, 33, GOLD, At::Left, 890.0);
    c.0.take()
}

/// Sıra: VIDEO_FFMPEG, stüdyonun indirdiği kopya, sistemdeki FFmpeg.
fn ffmpeg(root: &Path) -> PathBuf {
    let own = root.join("work/studio/araclar").join(if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" });
    std::env::var_os("VIDEO_FFMPEG").map(PathBuf::from).unwrap_or(if own.is_file() { own } else { "ffmpeg".into() })
}

/// Kareleri sırayla FFmpeg'e verir. Bölümler ayrı iş parçacıklarında çizilir.
fn encode(root: &Path, times: &[f32], rate: usize, args: &[&str], out: &Path) -> Result<()> {
    let mut child = Command::new(ffmpeg(root)).args(["-loglevel", "error", "-y", "-f", "rawvideo", "-pixel_format", "rgba", "-video_size", &format!("{W}x{H}"), "-framerate", &rate.to_string(), "-i", "-"])
        .args(args).arg(out).stdin(Stdio::piped()).spawn().map_err(|e| format!("FFmpeg çalışmadı: {e}. Yolunu VIDEO_FFMPEG ile verin."))?;
    let mut pipe = child.stdin.take().expect("stdin");
    let workers = std::thread::available_parallelism().map_or(2, |n| n.get().div_ceil(2)).min(8);
    let jobs: Vec<(usize, f32)> = (0..CHAPTERS.len()).flat_map(|i| times.iter().map(move |t| (i, *t))).collect();
    let mut sent = Ok(());
    for part in jobs.chunks(workers * 4) {
        let frames: Vec<Vec<u8>> = std::thread::scope(|s| {
            let threads: Vec<_> = part.chunks(4).map(|p| s.spawn(move || p.iter().map(|(i, t)| frame(*i, *t)).collect::<Vec<_>>())).collect();
            threads.into_iter().flat_map(|t| t.join().expect("çizim")).collect()
        });
        sent = frames.iter().try_for_each(|f| pipe.write_all(f));
        if sent.is_err() { break; }
    }
    drop(pipe);
    if !child.wait()?.success() { return Err("FFmpeg hata verdi.".into()); }
    Ok(sent?)
}

/// Oynatıcı sayfası; bölüm listesi şablona yazılır.
pub fn page(root: &Path) -> Result<String> {
    let rows: Vec<String> = CHAPTERS.iter().map(|c| format!("[{}]", c.map(|s| serde_json::Value::from(s).to_string()).join(", "))).collect();
    Ok(std::fs::read_to_string(root.join("tools/player.html"))?.replace("/*CHAPTERS*/", &format!("[{}]", rows.join(", "))).replace("/*SECONDS*/", &SECS.to_string()))
}

pub fn render(root: &Path, out: &Path) -> Result<()> {
    std::fs::create_dir_all(out)?;
    let times: Vec<f32> = (0..FPS * SECS).map(|j| (j as f32 / (FPS * 5) as f32).min(1.0)).collect();
    encode(root, &times, FPS, &["-c:v", "libx264", "-threads", "2", "-crf", "17", "-preset", "veryfast", "-pix_fmt", "yuv420p", "-movflags", "+faststart"], &out.join("akis.mp4"))?;
    // GIF: saniyede 4 kare, bütün bölümler için tek renk paleti.
    let palette = out.join("palet.png");
    encode(root, &[0.88], 1, &["-vf", "palettegen=max_colors=128:reserve_transparent=0", "-update", "1"], &palette)?;
    let few: Vec<f32> = times.iter().step_by(3).copied().collect();
    let made = encode(root, &few, FPS / 3, &["-i", &palette.to_string_lossy(), "-lavfi", "[0]scale=800:632:flags=lanczos[k];[k][1]paletteuse=dither=none:diff_mode=rectangle", "-loop", "0"], &out.join("akis.gif"));
    std::fs::remove_file(&palette)?;
    made?;
    Ok(std::fs::write(out.join("akis.html"), page(root)?)?)
}

/// Bütün bölümlerin tek resimde küçük hâli.
pub fn preview(root: &Path, out: &Path) -> Result<()> {
    if let Some(dir) = out.parent() { std::fs::create_dir_all(dir)?; }
    encode(root, &[0.61], 1, &["-vf", "scale=400:316,tile=3x5", "-frames:v", "1", "-update", "1"], out)
}
