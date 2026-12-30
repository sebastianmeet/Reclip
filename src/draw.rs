//! A Win32 top-down DIB with antialiased, CPU-rendered shapes. No render loop.
use std::{collections::HashMap, mem, ptr};
use tiny_skia::*;
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*};

pub const ACCENT: u32 = 0xbda5ff;
pub const MINT: u32 = 0x83ecbc;
pub const WHITE: u32 = 0xf5f6f8;
pub const MUTED: u32 = 0xaaa7ba;
pub const PANEL: u32 = 0x19181f;
pub const BG: u32 = 0x101014;
pub const LINE: u32 = 0x302e39;
pub const BTN: u32 = 0x25242d;
pub const BLACK: u32 = 0x171125;
pub const RED: u32 = 0xff988d;
pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}
pub fn art() -> Option<Pixmap> {
    let mut reader = png::Decoder::new(&include_bytes!("../assets/landscape.png")[..])
        .read_info()
        .ok()?;
    let mut raw = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut raw).ok()?;
    let mut pic = Pixmap::new(info.width, info.height)?;
    let n = info.color_type.samples();
    for (d, src) in pic
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(raw.chunks_exact(n))
    {
        d.copy_from_slice(&[src[2], src[1], src[0], 255]);
    }
    Some(pic)
}
fn color(c: u32) -> Color {
    Color::from_rgba8(c as u8, (c >> 8) as u8, (c >> 16) as u8, 255)
}
fn rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Path {
    let r = r.min(w * 0.5).min(h * 0.5);
    let mut p = PathBuilder::new();
    let (a, b, k) = (x + w, y + h, r * 0.552285);
    p.move_to(x + r, y);
    p.line_to(a - r, y);
    p.cubic_to(a - r + k, y, a, y + r - k, a, y + r);
    p.line_to(a, b - r);
    p.cubic_to(a, b - r + k, a - r + k, b, a - r, b);
    p.line_to(x + r, b);
    p.cubic_to(x + r - k, b, x, b - r + k, x, b - r);
    p.line_to(x, y + r);
    p.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    p.close();
    p.finish().unwrap()
}
pub type Area = (i32, i32, i32, i32);
pub fn inside((x, y, w, h): Area, (mx, my): (i32, i32)) -> bool {
    mx >= x && mx < x + w && my >= y && my < y + h
}
pub fn layout(w: i32, h: i32) -> (f32, i32, i32) {
    let k = (w as f32 / 1120.).min(h as f32 / 826.).max(0.1);
    (k, (w - (1120. * k) as i32) / 2, (h - (826. * k) as i32) / 2)
}

struct Text {
    r: RECT,
    s: Vec<u16>,
    c: u32,
    sz: i32,
    style: i32,
    align: u32,
}
pub struct Canvas {
    pub dc: HDC,
    old: HGDIOBJ,
    bmp: HBITMAP,
    ptr: *mut u8,
    pub w: i32,
    pub h: i32,
    scale: f32,
    ox: i32,
    oy: i32,
    fonts: HashMap<(i32, i32), HFONT>,
    text: Vec<Text>,
}
impl Canvas {
    pub fn new(w: i32, h: i32) -> Option<Self> {
        unsafe {
            if w <= 0 || h <= 0 || w > 16384 || h > 16384 {
                return None;
            }
            let dc = CreateCompatibleDC(ptr::null_mut());
            if dc.is_null() {
                return None;
            }
            let mut info: BITMAPINFO = mem::zeroed();
            info.bmiHeader.biSize = mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = w;
            info.bmiHeader.biHeight = -h;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut bits = ptr::null_mut();
            let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
            if bmp.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bmp);
            SetBkMode(dc, TRANSPARENT as i32);
            let (scale, ox, oy) = layout(w, h);
            Some(Self {
                dc,
                old,
                bmp,
                ptr: bits.cast(),
                w,
                h,
                scale,
                ox,
                oy,
                fonts: HashMap::new(),
                text: vec![],
            })
        }
    }
    fn pixels(&mut self) -> PixmapMut<'_> {
        let data =
            unsafe { std::slice::from_raw_parts_mut(self.ptr, (self.w * self.h * 4) as usize) };
        PixmapMut::from_bytes(data, self.w as u32, self.h as u32).unwrap()
    }
    fn tf(&self) -> Transform {
        Transform::from_row(
            self.scale,
            0.,
            0.,
            self.scale,
            self.ox as f32,
            self.oy as f32,
        )
    }
    pub fn clear(&mut self) {
        unsafe {
            GdiFlush();
        }
        self.pixels().fill(color(BG));
        self.text.clear();
    }
    pub fn box_(&mut self, (x, y, w, h): Area, r: i32, c: u32) {
        if w < 1 || h < 1 {
            return;
        }
        let mut paint = Paint::default();
        paint.set_color(color(c));
        paint.anti_alias = r > 0;
        let tf = self.tf();
        let path = rect(x as f32, y as f32, w as f32, h as f32, r as f32);
        self.pixels()
            .fill_path(&path, &paint, FillRule::Winding, tf, None);
    }
    pub fn outline(&mut self, (x, y, w, h): Area, r: i32, c: u32) {
        let mut paint = Paint::default();
        paint.set_color(color(c));
        let tf = self.tf();
        let path = rect(
            x as f32 + 0.5,
            y as f32 + 0.5,
            w as f32 - 1.,
            h as f32 - 1.,
            r as f32,
        );
        self.pixels()
            .stroke_path(&path, &paint, &Stroke::default(), tf, None);
    }
    pub fn logo(&mut self) {
        let mut p = PathBuilder::new();
        p.move_to(49., 21.);
        p.line_to(34., 34.);
        p.line_to(49., 47.);
        p.line_to(49., 38.);
        p.line_to(44., 34.);
        p.line_to(49., 30.);
        p.close();
        p.move_to(65., 21.);
        p.line_to(50., 34.);
        p.line_to(65., 47.);
        p.close();
        let mut paint = Paint::default();
        paint.set_color(color(ACCENT));
        let tf = self.tf();
        self.pixels()
            .fill_path(&p.finish().unwrap(), &paint, FillRule::Winding, tf, None);
    }
    pub fn image(&mut self, pic: &Pixmap, (x, y, w, h): Area, r: i32) {
        let mut paint = Paint::default();
        let k = (w as f32 / pic.width() as f32).max(h as f32 / pic.height() as f32);
        let t = Transform::from_row(
            k,
            0.,
            0.,
            k,
            x as f32 + (w as f32 - k * pic.width() as f32) * 0.5,
            y as f32 + (h as f32 - k * pic.height() as f32) * 0.5,
        );
        paint.shader = Pattern::new(
            pic.as_ref(),
            SpreadMode::Pad,
            FilterQuality::Bilinear,
            1.,
            t,
        );
        let path = rect(x as f32, y as f32, w as f32, h as f32, r as f32);
        let tf = self.tf();
        self.pixels()
            .fill_path(&path, &paint, FillRule::Winding, tf, None);
    }
    pub fn text(&mut self, area: Area, s: &str, size: i32, style: i32, c: u32, align: u32) {
        let (x, y, w, h) = area;
        let pos = |n: i32| (n as f32 * self.scale).round() as i32;
        let r = RECT {
            left: self.ox + pos(x),
            top: self.oy + pos(y),
            right: self.ox + pos(x + w),
            bottom: self.oy + pos(y + h),
        };
        self.text.push(Text {
            r,
            s: wide(crate::lang::tr(s)),
            c,
            sz: pos(size),
            style,
            align,
        });
    }
    pub fn label(&mut self, a: Area, s: &str, sz: i32, c: u32) {
        self.text(a, s, sz, 0, c, DT_LEFT);
    }
    pub fn bold(&mut self, a: Area, s: &str, sz: i32, c: u32) {
        self.text(a, s, sz, 1, c, DT_LEFT);
    }
    pub fn center(&mut self, a: Area, s: &str, sz: i32, c: u32) {
        self.text(a, s, sz, 1, c, DT_CENTER);
    }
    pub fn icon(&mut self, x: i32, y: i32, s: &str, sz: i32, c: u32) {
        if s == "\u{e8b7}" {
            let mut folder = PathBuilder::new();
            folder.move_to(-8., -5.);
            folder.quad_to(-8., -7., -6., -7.);
            folder.line_to(-2., -7.);
            folder.line_to(0., -5.);
            folder.line_to(6., -5.);
            folder.quad_to(8., -5., 8., -3.);
            folder.line_to(8., 5.);
            folder.quad_to(8., 7., 6., 7.);
            folder.line_to(-6., 7.);
            folder.quad_to(-8., 7., -8., 5.);
            folder.close();
            folder.move_to(-8., -2.);
            folder.line_to(8., -2.);
            let mut paint = Paint::default();
            paint.set_color(color(c));
            let tf = self.tf().pre_translate(x as f32, y as f32);
            let pen = Stroke {
                width: 1.4,
                ..Default::default()
            };
            self.pixels()
                .stroke_path(&folder.finish().unwrap(), &paint, &pen, tf, None);
            return;
        }
        self.text((x - 17, y - 18, 34, 36), s, sz, 3, c, DT_CENTER);
    }
    pub fn finish(&mut self) {
        unsafe {
            for mut t in self.text.drain(..) {
                let font = self.fonts.entry((t.sz, t.style)).or_insert_with(|| {
                    let face = match t.style {
                        1 => "Segoe UI Semibold",
                        2 => "Segoe UI Bold",
                        3 => "Segoe MDL2 Assets",
                        _ => "Segoe UI",
                    };
                    CreateFontW(
                        -t.sz,
                        0,
                        0,
                        0,
                        match t.style {
                            1 => 600,
                            2 => 700,
                            _ => 400,
                        },
                        0,
                        0,
                        0,
                        DEFAULT_CHARSET as u32,
                        0,
                        0,
                        if t.style == 3 {
                            ANTIALIASED_QUALITY
                        } else {
                            CLEARTYPE_QUALITY
                        } as u32,
                        0,
                        wide(face).as_ptr(),
                    )
                });
                let old = SelectObject(self.dc, *font);
                SetTextColor(self.dc, t.c.swap_bytes() >> 8);
                DrawTextW(
                    self.dc,
                    t.s.as_ptr(),
                    -1,
                    &mut t.r,
                    DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS | t.align,
                );
                SelectObject(self.dc, old);
            }
            GdiFlush();
        }
    }
    pub fn paint(&self, target: HDC) {
        unsafe {
            BitBlt(target, 0, 0, self.w, self.h, self.dc, 0, 0, SRCCOPY);
        }
    }
    #[cfg(test)]
    pub fn write(&mut self, name: &str) {
        let mut data = self.pixels().data_mut().to_vec();
        for p in data.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
            p[3] = 255;
        }
        let dest = std::env::temp_dir().join("opencode").join(name);
        std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
        let mut enc = png::Encoder::new(
            std::fs::File::create(dest).unwrap(),
            self.w as u32,
            self.h as u32,
        );
        enc.set_color(png::ColorType::Rgba);
        enc.write_header().unwrap().write_image_data(&data).unwrap();
    }
}
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            for font in self.fonts.values() {
                DeleteObject(*font);
            }
            DeleteDC(self.dc);
        }
    }
}
