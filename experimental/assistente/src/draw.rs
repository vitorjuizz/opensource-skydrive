//! Small drawings with soft edges, on windows that let the screen show through.
use std::ffi::c_void;
use windows::Win32::Foundation::{HWND, POINT, SIZE};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, BitBlt, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, HBITMAP, HDC, SRCCOPY,
    SelectObject,
};
use windows::Win32::Graphics::GdiPlus::*;
use windows::Win32::UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow};
use windows::core::{HSTRING, PCWSTR};

const PREMULTIPLIED: i32 = 0x000E_200B;

pub fn start() -> bool {
    let (mut token, mut output) = (0, GdiplusStartupOutput::default());
    let input = GdiplusStartupInput { GdiplusVersion: 1, ..Default::default() };
    // SAFETY: once, before any drawing. It ends with the program.
    unsafe { GdiplusStartup(&raw mut token, &raw const input, &raw mut output) == Status(0) }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
pub const fn area(x: f32, y: f32, w: f32, h: f32) -> Area {
    Area { x, y, w, h }
}
impl Area {
    pub fn has(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
    pub fn grow(&self, by: f32) -> Self {
        area(self.x - by, self.y - by, self.w + 2.0 * by, self.h + 2.0 * by)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
}

#[derive(Debug, Clone, Copy)]
pub struct Type {
    pub size: f32,
    pub bold: bool,
    pub align: Align,
    pub wrap: bool,
}
pub const fn style(size: f32, bold: bool) -> Type {
    Type { size, bold, align: Align::Left, wrap: false }
}
impl Type {
    pub const fn center(mut self) -> Self {
        self.align = Align::Center;
        self
    }
    pub const fn wrap(mut self) -> Self {
        self.wrap = true;
        self
    }
}

enum Surface {
    Own { dc: HDC, bitmap: HBITMAP, image: *mut GpBitmap, bits: *const u8 },
    Given,
}

/// All measures are in units of 96 dpi; `scale` turns them into pixels.
pub struct Canvas {
    graphics: *mut GpGraphics,
    surface: Surface,
    scale: f32,
    size: (i32, i32),
}

impl Canvas {
    pub fn new(width: f32, height: f32, scale: f32) -> Option<Self> {
        let (w, h) = (((width * scale).ceil() as i32).clamp(1, 8_000), ((height * scale).ceil() as i32).clamp(1, 8_000));
        let header = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() };
        let info = BITMAPINFO { bmiHeader: header, ..Default::default() };
        // SAFETY: the bitmap owns its pixels until `drop`, which first frees the
        // drawing objects that use them.
        unsafe {
            let dc = CreateCompatibleDC(None);
            let mut bits: *mut c_void = std::ptr::null_mut();
            let Result::Ok(bitmap) = CreateDIBSection(Some(dc), &raw const info, DIB_RGB_COLORS, &raw mut bits, None, 0) else {
                let _ = DeleteDC(dc);
                return None;
            };
            SelectObject(dc, bitmap.into());
            let mut image = std::ptr::null_mut();
            GdipCreateBitmapFromScan0(w, h, w * 4, PREMULTIPLIED, Some(bits.cast_const().cast()), &raw mut image);
            let mut graphics = std::ptr::null_mut();
            GdipGetImageGraphicsContext(image.cast(), &raw mut graphics);
            let canvas = Self { graphics, surface: Surface::Own { dc, bitmap, image, bits: bits.cast_const().cast() }, scale, size: (w, h) };
            canvas.prepare();
            (!graphics.is_null()).then_some(canvas)
        }
    }

    /// Draws straight on a window that is being painted.
    pub fn on(dc: HDC, scale: f32) -> Option<Self> {
        let mut graphics = std::ptr::null_mut();
        // SAFETY: the context lives longer than this value, inside one message.
        unsafe { GdipCreateFromHDC(dc, &raw mut graphics) };
        let canvas = (!graphics.is_null()).then_some(Self { graphics, surface: Surface::Given, scale, size: (0, 0) })?;
        canvas.prepare();
        Some(canvas)
    }

    fn prepare(&self) {
        // SAFETY: options of our own drawing.
        unsafe {
            GdipSetSmoothingMode(self.graphics, SmoothingModeAntiAlias);
            GdipSetPixelOffsetMode(self.graphics, PixelOffsetModeHalf);
            GdipSetTextRenderingHint(self.graphics, TextRenderingHintAntiAliasGridFit);
        }
    }

    /// Puts the drawing on the screen. `x` and `y` are pixels.
    pub fn present(&self, window: HWND, x: i32, y: i32) {
        let Surface::Own { dc, .. } = self.surface else { return };
        let (at, size, from) = (POINT { x, y }, SIZE { cx: self.size.0, cy: self.size.1 }, POINT::default());
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
        // SAFETY: our own window and our own bitmap.
        let _ = unsafe { UpdateLayeredWindow(window, None, Some(&raw const at), Some(&raw const size), Some(dc), Some(&raw const from), Default::default(), Some(&raw const blend), ULW_ALPHA) };
    }

    /// Width, height and the pixels, with blue first and the color already
    /// multiplied by its strength.
    pub fn pixels(&self) -> (i32, i32, Vec<u8>) {
        let Surface::Own { bits, .. } = self.surface else { return (0, 0, Vec::new()) };
        // SAFETY: the bitmap has exactly this size and is alive with `self`.
        let data = unsafe {
            GdipFlush(self.graphics, FlushIntention(1));
            std::slice::from_raw_parts(bits, (self.size.0 * self.size.1 * 4) as usize)
        };
        (self.size.0, self.size.1, data.to_vec())
    }

    fn fill(&self, color: u32, work: impl FnOnce(*mut GpBrush)) {
        let mut brush = std::ptr::null_mut();
        // SAFETY: the brush is used only inside `work`.
        unsafe {
            GdipCreateSolidFill(color, &raw mut brush);
            work(brush.cast());
            GdipDeleteBrush(brush.cast());
        }
    }

    fn stroke(&self, color: u32, width: f32, work: impl FnOnce(*mut GpPen)) {
        let mut pen = std::ptr::null_mut();
        // SAFETY: as in `fill`.
        unsafe {
            GdipCreatePen1(color, width * self.scale, UnitPixel, &raw mut pen);
            GdipSetPenLineCap197819(pen, LineCapRound, LineCapRound, DashCap(2));
            GdipSetPenLineJoin(pen, LineJoinRound);
            work(pen);
            GdipDeletePen(pen);
        }
    }

    fn path(&self, build: impl FnOnce(*mut GpPath), work: impl FnOnce(*mut GpPath)) {
        let mut path = std::ptr::null_mut();
        // SAFETY: as in `fill`.
        unsafe {
            GdipCreatePath(FillMode(0), &raw mut path);
            build(path);
            work(path);
            GdipDeletePath(path);
        }
    }

    pub fn round(&self, a: Area, radius: f32, color: u32) {
        let k = self.scale;
        let (x, y, w, h) = (a.x * k, a.y * k, a.w * k, a.h * k);
        let d = (radius * 2.0 * k).min(w).min(h).max(0.1);
        // SAFETY: path and brush are alive inside the calls.
        self.path(
            |path| unsafe {
                GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
                GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
                GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
                GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
                GdipClosePathFigure(path);
            },
            |path| {
                self.fill(color, |brush| unsafe {
                    GdipFillPath(self.graphics, brush, path);
                });
            },
        );
    }

    /// The same box, with a color that becomes another from the left to the right.
    pub fn blend(&self, a: Area, radius: f32, from: u32, to: u32) {
        let k = self.scale;
        let (x, y, w, h) = (a.x * k, a.y * k, a.w * k, a.h * k);
        let d = (radius * 2.0 * k).min(w).min(h).max(0.1);
        // SAFETY: as in `round`.
        self.path(
            |path| unsafe {
                GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
                GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
                GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
                GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
                GdipClosePathFigure(path);
            },
            |path| unsafe {
                let (start, end) = (PointF { X: x - 1.0, Y: y }, PointF { X: x + w + 1.0, Y: y + h });
                let mut brush = std::ptr::null_mut();
                if GdipCreateLineBrush(&raw const start, &raw const end, from, to, WrapModeTileFlipXY, &raw mut brush) == Status(0) {
                    GdipFillPath(self.graphics, brush.cast(), path);
                    GdipDeleteBrush(brush.cast());
                }
            },
        );
    }

    /// Copies the whole drawing to a window that is being painted.
    pub fn copy(&self, to: HDC) {
        let Surface::Own { dc, .. } = self.surface else { return };
        // SAFETY: two contexts that are alive in this message.
        unsafe {
            GdipFlush(self.graphics, FlushIntention(1));
            let _ = BitBlt(to, 0, 0, self.size.0, self.size.1, Some(dc), 0, 0, SRCCOPY);
        }
    }

    /// A soft shadow made of layers.
    pub fn shadow(&self, a: Area, radius: f32, reach: f32) {
        let steps = 9;
        for step in 0..steps {
            let grow = reach * (1.0 - step as f32 / steps as f32);
            let mut layer = a.grow(grow);
            layer.y += reach * 0.35;
            self.round(layer, radius + grow, 0x0700_0000);
        }
    }

    pub fn disc(&self, x: f32, y: f32, radius: f32, color: u32) {
        let k = self.scale;
        // SAFETY: as in `round`.
        self.fill(color, |brush| unsafe {
            GdipFillEllipse(self.graphics, brush, (x - radius) * k, (y - radius) * k, radius * 2.0 * k, radius * 2.0 * k);
        });
    }

    pub fn ring(&self, x: f32, y: f32, radius: f32, width: f32, color: u32) {
        let k = self.scale;
        // SAFETY: as in `round`.
        self.stroke(color, width, |pen| unsafe {
            GdipDrawEllipse(self.graphics, pen, (x - radius) * k, (y - radius) * k, radius * 2.0 * k, radius * 2.0 * k);
        });
    }

    /// Curves of four points each, joined in one stroke.
    pub fn curve(&self, pieces: &[[f32; 8]], width: f32, color: u32) {
        // SAFETY: as in `round`.
        self.path(
            |path| {
                for piece in pieces {
                    let [a, b, c, d, e, f, g, h] = piece.map(|value| value * self.scale);
                    unsafe { GdipAddPathBezier(path, a, b, c, d, e, f, g, h) };
                }
            },
            |path| {
                self.stroke(color, width, |pen| unsafe {
                    GdipDrawPath(self.graphics, pen, path);
                });
            },
        );
    }

    /// The border of a box with round corners.
    pub fn frame(&self, a: Area, radius: f32, width: f32, color: u32) {
        let (r, b) = (a.x + a.w, a.y + a.h);
        let q = radius.min(a.w / 2.0).min(a.h / 2.0) * 0.45;
        let o = radius.min(a.w / 2.0).min(a.h / 2.0);
        let line = |x1: f32, y1: f32, x2: f32, y2: f32| [x1, y1, x1, y1, x2, y2, x2, y2];
        self.curve(
            &[
                line(a.x + o, a.y, r - o, a.y),
                [r - o, a.y, r - q, a.y, r, a.y + q, r, a.y + o],
                line(r, a.y + o, r, b - o),
                [r, b - o, r, b - q, r - q, b, r - o, b],
                line(r - o, b, a.x + o, b),
                [a.x + o, b, a.x + q, b, a.x, b - q, a.x, b - o],
                line(a.x, b - o, a.x, a.y + o),
                [a.x, a.y + o, a.x, a.y + q, a.x + q, a.y, a.x + o, a.y],
            ],
            width,
            color,
        );
    }

    /// A closed shape with round corners: filled, with a border of the same color.
    pub fn shape(&self, points: &[(f32, f32)], border: f32, color: u32) {
        let k = self.scale;
        // SAFETY: as in `round`.
        self.path(
            |path| {
                for (index, from) in points.iter().enumerate() {
                    let to = points[(index + 1) % points.len()];
                    unsafe { GdipAddPathLine(path, from.0 * k, from.1 * k, to.0 * k, to.1 * k) };
                }
                unsafe { GdipClosePathFigure(path) };
            },
            |path| {
                self.fill(color, |brush| unsafe {
                    GdipFillPath(self.graphics, brush, path);
                });
                self.stroke(color, border, |pen| unsafe {
                    GdipDrawPath(self.graphics, pen, path);
                });
            },
        );
    }

    pub fn lines(&self, points: &[(f32, f32)], width: f32, color: u32) {
        let k = self.scale;
        // SAFETY: as in `round`.
        self.path(
            |path| {
                for pair in points.windows(2) {
                    unsafe { GdipAddPathLine(path, pair[0].0 * k, pair[0].1 * k, pair[1].0 * k, pair[1].1 * k) };
                }
            },
            |path| {
                self.stroke(color, width, |pen| unsafe {
                    GdipDrawPath(self.graphics, pen, path);
                });
            },
        );
    }

    fn with_font(&self, kind: Type, work: impl FnOnce(*mut GpFont, *mut GpStringFormat)) {
        let name = HSTRING::from(if kind.bold { "Segoe UI Semibold" } else { "Segoe UI" });
        // SAFETY: the objects are used only inside `work`.
        unsafe {
            let (mut family, mut font, mut format) = (std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
            if GdipCreateFontFamilyFromName(&name, std::ptr::null_mut(), &raw mut family) != Status(0) {
                GdipGetGenericFontFamilySansSerif(&raw mut family);
            }
            GdipCreateFont(family, kind.size * self.scale, 0, UnitPixel, &raw mut font);
            GdipCreateStringFormat(if kind.wrap { 0 } else { StringFormatFlagsNoWrap.0 }, 0, &raw mut format);
            GdipSetStringFormatTrimming(format, StringTrimmingEllipsisCharacter);
            if kind.align == Align::Center {
                GdipSetStringFormatAlign(format, StringAlignmentCenter);
            }
            if !kind.wrap {
                GdipSetStringFormatLineAlign(format, StringAlignmentCenter);
            }
            work(font, format);
            GdipDeleteStringFormat(format);
            GdipDeleteFont(font);
            GdipDeleteFontFamily(family);
        }
    }

    pub fn text(&self, text: &str, a: Area, kind: Type, color: u32) {
        let k = self.scale;
        let place = RectF { X: a.x * k, Y: a.y * k, Width: a.w * k, Height: a.h * k };
        let text = HSTRING::from(text);
        self.with_font(kind, |font, format| {
            // SAFETY: as in `round`.
            self.fill(color, |brush| unsafe {
                GdipDrawString(self.graphics, PCWSTR(text.as_ptr()), text.len() as i32, font, &raw const place, format, brush);
            });
        });
    }

    /// Width and height that the text takes inside `width`.
    pub fn measure(&self, text: &str, width: f32, kind: Type) -> (f32, f32) {
        let k = self.scale;
        let place = RectF { X: 0.0, Y: 0.0, Width: width * k, Height: 4_000.0 };
        let mut found = RectF::default();
        let text = HSTRING::from(text);
        self.with_font(kind, |font, format| {
            // SAFETY: writes to a local value.
            unsafe { GdipMeasureString(self.graphics, PCWSTR(text.as_ptr()), text.len() as i32, font, &raw const place, format, &raw mut found, std::ptr::null_mut(), std::ptr::null_mut()) };
        });
        ((found.Width / k).ceil(), (found.Height / k).ceil())
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: each object is ours and is freed once, users before owners.
        unsafe {
            GdipDeleteGraphics(self.graphics);
            if let Surface::Own { dc, bitmap, image, .. } = self.surface {
                GdipDisposeImage(image.cast());
                let _ = DeleteDC(dc);
                let _ = DeleteObject(bitmap.into());
            }
        }
    }
}
