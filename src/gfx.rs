//! Drawing. One Direct3D 11 device, with Direct2D on top of it for shapes and words and plain pixel shaders for the backgrounds.
//! Words are turned into outlines once and kept, so drawing one again at any size, angle or squash costs next to nothing.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::Fxc::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows_numerics::{Matrix3x2, Vector2};

// ------------------------------------------------------------------ small types

/// True when this isn't a real Windows; a few things are drawn another way there.
pub fn wine() -> bool {
    static WINE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *WINE.get_or_init(|| unsafe {
        use windows::Win32::System::LibraryLoader::*;
        GetModuleHandleW(w!("ntdll.dll")).is_ok_and(|m| GetProcAddress(m, windows::core::s!("wine_get_version")).is_some())
    })
}
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Col {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}
impl Col {
    pub const WHITE: Col = Col { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };
    pub const BLACK: Col = Col { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };
    pub const fn hex(v: u32) -> Col {
        Col { r: ((v >> 16) & 255) as f32 / 255.0, g: ((v >> 8) & 255) as f32 / 255.0, b: (v & 255) as f32 / 255.0, a: 1.0 }
    }
    pub fn a(self, a: f64) -> Col {
        Col { a: self.a * a.clamp(0.0, 1.0) as f32, ..self }
    }
    pub fn mix(self, o: Col, k: f64) -> Col {
        let k = k.clamp(0.0, 1.0) as f32;
        Col { r: self.r + (o.r - self.r) * k, g: self.g + (o.g - self.g) * k, b: self.b + (o.b - self.b) * k, a: self.a + (o.a - self.a) * k }
    }
    pub fn lum(self) -> f64 {
        0.2126 * self.r as f64 + 0.7152 * self.g as f64 + 0.0722 * self.b as f64
    }
    /// Lifted towards white until it can be read over a dark picture.
    pub fn readable(self) -> Col {
        let l = self.lum();
        if l >= 0.66 {
            self
        } else {
            self.mix(Col::WHITE, (0.66 - l) / (1.0 - l))
        }
    }
    /// A colour in a gradient. (Wine blends these as if they were already multiplied by their alpha.)
    fn stop(self) -> D2D1_COLOR_F {
        let k = if wine() { self.a } else { 1.0 };
        Col { r: self.r * k, g: self.g * k, b: self.b * k, a: self.a }.d()
    }
    fn d(self) -> D2D1_COLOR_F {
        D2D1_COLOR_F { r: self.r, g: self.g, b: self.b, a: self.a }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Mat {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub e: f64,
    pub f: f64,
}
impl Mat {
    pub const ID: Mat = Mat { a: 1.0, b: 0.0, c: 0.0, d: 1.0, e: 0.0, f: 0.0 };
    pub const fn new(a: f64, b: f64, c: f64, d: f64, e: f64, f: f64) -> Mat {
        Mat { a, b, c, d, e, f }
    }
    pub fn mv(x: f64, y: f64) -> Mat {
        Mat { e: x, f: y, ..Mat::ID }
    }
    pub fn sc(x: f64, y: f64) -> Mat {
        Mat { a: x, d: y, ..Mat::ID }
    }
    pub fn rot(deg: f64) -> Mat {
        let (s, c) = deg.to_radians().sin_cos();
        Mat::new(c, s, -s, c, 0.0, 0.0)
    }
    pub fn skew_x(deg: f64) -> Mat {
        Mat { c: deg.to_radians().tan(), ..Mat::ID }
    }
    pub fn inv(self) -> Mat {
        let d = self.a * self.d - self.b * self.c;
        let k = if d.abs() < 1e-12 { 0.0 } else { 1.0 / d };
        let (a, b, c, e) = (self.d * k, -self.b * k, -self.c * k, self.a * k);
        Mat::new(a, b, c, e, -(self.e * a + self.f * c), -(self.e * b + self.f * e))
    }
    /// This one first, then `n`.
    pub fn then(self, n: Mat) -> Mat {
        Mat {
            a: self.a * n.a + self.b * n.c,
            b: self.a * n.b + self.b * n.d,
            c: self.c * n.a + self.d * n.c,
            d: self.c * n.b + self.d * n.d,
            e: self.e * n.a + self.f * n.c + n.e,
            f: self.e * n.b + self.f * n.d + n.f,
        }
    }
    pub fn scale(self) -> f64 {
        (self.a * self.d - self.b * self.c).abs().sqrt()
    }
    fn n(self) -> Matrix3x2 {
        Matrix3x2 { M11: self.a as f32, M12: self.b as f32, M21: self.c as f32, M22: self.d as f32, M31: self.e as f32, M32: self.f as f32 }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Font {
    Pop,
    Light,
    Ui,
    Semi,
    Serif,
    SerifI,
    Hero,
    NewsWide,
    Cond,
    Black,
    Impact,
    Mono,
    Script,
    Pen,
    Code,
    Fine,
    Bold,
    Flow,
    Calli,
    NewsText,
}

/// A word (or a line) as an outline at 100 units, its baseline at y = 0 and its left edge at x = 0.
pub struct Shape {
    pub geo: ID2D1Geometry,
    pub w: f64,
    /// the line box: its height, and from its top down to the baseline
    pub h: f64,
    pub base: f64,
    /// from the middle of the line box down to the baseline
    pub drop: f64,
    pub top: f64,
    pub bottom: f64,
    pub left: f64,
    pub right: f64, // of the ink
    ready: RefCell<Option<(f64, ID2D1GeometryRealization)>>,
    edge: RefCell<Vec<(f64, f64, ID2D1GeometryRealization)>>,
    /// for words: the font, and whether they are in capitals
    font: Option<(Font, bool)>,
}

/// A picture in memory, 32 bits a pixel (blue, green, red, alpha).
#[derive(Clone)]
pub struct Pic {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

pub struct Tex {
    pub tex: ID3D11Texture2D,
    pub srv: ID3D11ShaderResourceView,
    pub rtv: ID3D11RenderTargetView,
    pub bmp: ID2D1Bitmap1,
    pub w: u32,
    pub h: u32,
}

struct Back {
    rtv: ID3D11RenderTargetView,
    bmp: ID2D1Bitmap1,
}

/// The picture of a window that isn't the one being drawn.
#[derive(Default)]
pub struct Surface {
    swap: Option<IDXGISwapChain1>,
    back: Option<Back>,
    size: (u32, u32),
}

/// Text laid out by Windows, for the settings: crisp at small sizes, and it wraps.
pub struct Label {
    l: IDWriteTextLayout,
    pub w: f64,
    pub h: f64,
}

/// A picture of plain numbers.
pub struct Plane {
    pub srv: ID3D11ShaderResourceView,
    rtv: ID3D11RenderTargetView,
    pub w: u32,
    pub h: u32,
}
struct Spots {
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    b: ID3D11Texture2D,
    v: ID3D11ShaderResourceView,
    add: ID3D11BlendState,
    n: usize,
}

pub struct Gfx {
    spot: RefCell<Option<Spots>>,
    labels: RefCell<HashMap<(String, u32, u32, i32), Rc<Label>>>,
    pub dev: ID3D11Device,
    pub ctx: ID3D11DeviceContext,
    f2: ID2D1Factory1,
    pub dc: ID2D1DeviceContext,
    dc1: Option<ID2D1DeviceContext1>,
    dw: IDWriteFactory5,
    fonts: Option<IDWriteFontCollection1>,
    named: Vec<(String, DWRITE_FONT_WEIGHT, DWRITE_FONT_STRETCH)>,
    swap: RefCell<Option<IDXGISwapChain1>>,
    back: RefCell<Option<Back>>,
    pub size: Cell<(u32, u32)>,
    brush: ID2D1SolidColorBrush,
    shapes: RefCell<HashMap<(Font, String), Rc<Shape>>>,
    /// the fonts in use lately: how big, and in which frame
    used: RefCell<HashMap<(Font, bool), (f64, u64)>>,
    frame: Cell<u64>,
    formats: RefCell<HashMap<(Font, u32), IDWriteTextFormat>>,
    vs: ID3D11VertexShader,
    cb: ID3D11Buffer,
    smp: ID3D11SamplerState,
    smp_mirror: ID3D11SamplerState,
    lights: RefCell<HashMap<[u8; 3], ID2D1Bitmap1>>,
    glow: RefCell<Option<(ID2D1Bitmap1, ID2D1Bitmap1)>>,
    emoji: RefCell<HashMap<String, Option<ID2D1Bitmap1>>>,
}

static POPPINS: &[u8] = include_bytes!("../assets/Poppins-ExtraBold.ttf");
static NEWS_WIDE: &[u8] = include_bytes!("../assets/LyriqNewsWide.ttf");
static NEWS_TEXT: &[u8] = include_bytes!("../assets/LyriqNewsText.ttf");

const VS: &str = "struct O { float4 p : SV_Position; float2 uv : TEXCOORD0; }; O main(uint i : SV_VertexID) { O o; o.uv = float2((i << 1) & 2, i & 2); o.p = float4(o.uv * float2(2, -2) + float2(-1, 1), 0, 1); return o; }";

pub fn compile(src: &str, entry: &str, target: &str) -> std::result::Result<Vec<u8>, String> {
    unsafe {
        let (mut code, mut err) = (None, None);
        let e = std::ffi::CString::new(entry).unwrap();
        let t = std::ffi::CString::new(target).unwrap();
        let r = D3DCompile(
            src.as_ptr() as _,
            src.len(),
            None,
            None,
            None,
            PCSTR(e.as_ptr() as _),
            PCSTR(t.as_ptr() as _),
            D3DCOMPILE_OPTIMIZATION_LEVEL3,
            0,
            &mut code,
            Some(&mut err),
        );
        let text = |b: &ID3DBlob| std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize()).to_vec();
        match (r, code) {
            (Ok(()), Some(c)) => Ok(text(&c)),
            (r, _) => Err(format!("{r:?} {}", err.map(|e: ID3DBlob| String::from_utf8_lossy(&text(&e)).to_string()).unwrap_or_default())),
        }
    }
}

/// Collects the outline of every run of letters in a line of text into one path, whichever fonts Windows chose for them.
#[implement(IDWriteTextRenderer)]
struct Outliner {
    out: ID2D1SimplifiedGeometrySink,
}

/// Passes an outline on, moved to where its run starts.
#[implement(ID2D1SimplifiedGeometrySink)]
struct Moved {
    out: ID2D1SimplifiedGeometrySink,
    x: f32,
    y: f32,
}
impl Moved {
    fn at(&self, p: &Vector2) -> Vector2 {
        Vector2 { X: p.X + self.x, Y: p.Y + self.y }
    }
}
impl ID2D1SimplifiedGeometrySink_Impl for Moved_Impl {
    fn SetFillMode(&self, _: D2D1_FILL_MODE) {}
    fn SetSegmentFlags(&self, f: D2D1_PATH_SEGMENT) {
        unsafe { self.out.SetSegmentFlags(f) }
    }
    fn BeginFigure(&self, p: &Vector2, b: D2D1_FIGURE_BEGIN) {
        unsafe { self.out.BeginFigure(self.at(p), b) }
    }
    fn AddLines(&self, p: *const Vector2, n: u32) {
        unsafe {
            let v: Vec<Vector2> = std::slice::from_raw_parts(p, n as usize).iter().map(|q| self.at(q)).collect();
            self.out.AddLines(&v)
        }
    }
    fn AddBeziers(&self, p: *const D2D1_BEZIER_SEGMENT, n: u32) {
        unsafe {
            let v: Vec<D2D1_BEZIER_SEGMENT> = std::slice::from_raw_parts(p, n as usize)
                .iter()
                .map(|q| D2D1_BEZIER_SEGMENT { point1: self.at(&q.point1), point2: self.at(&q.point2), point3: self.at(&q.point3) })
                .collect();
            self.out.AddBeziers(&v)
        }
    }
    fn EndFigure(&self, e: D2D1_FIGURE_END) {
        unsafe { self.out.EndFigure(e) }
    }
    fn Close(&self) -> Result<()> {
        Ok(())
    }
}

/// Passes an outline on, every point of it moved by a rule; long edges are cut into short ones so that they can bend.
#[implement(ID2D1SimplifiedGeometrySink)]
struct Bent {
    out: ID2D1SimplifiedGeometrySink,
    map: Box<dyn Fn(f64, f64) -> (f64, f64)>,
    at: Cell<(f64, f64)>,
}
impl ID2D1SimplifiedGeometrySink_Impl for Bent_Impl {
    fn SetFillMode(&self, _: D2D1_FILL_MODE) {}
    fn SetSegmentFlags(&self, _: D2D1_PATH_SEGMENT) {}
    fn BeginFigure(&self, p: &Vector2, b: D2D1_FIGURE_BEGIN) {
        self.at.set((p.X as f64, p.Y as f64));
        let q = (self.map)(p.X as f64, p.Y as f64);
        unsafe { self.out.BeginFigure(v2(q.0, q.1), b) }
    }
    fn AddLines(&self, p: *const Vector2, n: u32) {
        let mut v = vec![];
        for q in unsafe { std::slice::from_raw_parts(p, n as usize) } {
            let (a, b) = (self.at.get(), (q.X as f64, q.Y as f64));
            let k = ((b.0 - a.0).hypot(b.1 - a.1) / 4.0).ceil().clamp(1.0, 60.0);
            for i in 1..=k as usize {
                let t = i as f64 / k;
                let m = (self.map)(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                v.push(v2(m.0, m.1));
            }
            self.at.set(b);
        }
        unsafe { self.out.AddLines(&v) }
    }
    fn AddBeziers(&self, _: *const D2D1_BEZIER_SEGMENT, _: u32) {}
    fn EndFigure(&self, e: D2D1_FIGURE_END) {
        unsafe { self.out.EndFigure(e) }
    }
    fn Close(&self) -> Result<()> {
        Ok(())
    }
}

impl IDWritePixelSnapping_Impl for Outliner_Impl {
    fn IsPixelSnappingDisabled(&self, _: *const core::ffi::c_void) -> Result<BOOL> {
        Ok(true.into())
    }
    fn GetCurrentTransform(&self, _: *const core::ffi::c_void, t: *mut DWRITE_MATRIX) -> Result<()> {
        unsafe { *t = DWRITE_MATRIX { m11: 1.0, m12: 0.0, m21: 0.0, m22: 1.0, dx: 0.0, dy: 0.0 } };
        Ok(())
    }
    fn GetPixelsPerDip(&self, _: *const core::ffi::c_void) -> Result<f32> {
        Ok(1.0)
    }
}
impl IDWriteTextRenderer_Impl for Outliner_Impl {
    fn DrawGlyphRun(
        &self,
        _: *const core::ffi::c_void,
        x: f32,
        y: f32,
        _: DWRITE_MEASURING_MODE,
        run: *const DWRITE_GLYPH_RUN,
        _: *const DWRITE_GLYPH_RUN_DESCRIPTION,
        _: Ref<IUnknown>,
    ) -> Result<()> {
        unsafe {
            let r = &*run;
            if let Some(face) = r.fontFace.as_ref() {
                let sink: ID2D1SimplifiedGeometrySink = Moved { out: self.out.clone(), x, y }.into();
                let adv = if r.glyphAdvances.is_null() { None } else { Some(r.glyphAdvances) };
                let off = if r.glyphOffsets.is_null() { None } else { Some(r.glyphOffsets) };
                face.GetGlyphRunOutline(r.fontEmSize, r.glyphIndices, adv, off, r.glyphCount, r.isSideways.as_bool(), r.bidiLevel & 1 == 1, &sink)?;
            }
        }
        Ok(())
    }
    fn DrawUnderline(&self, _: *const core::ffi::c_void, _: f32, _: f32, _: *const DWRITE_UNDERLINE, _: Ref<IUnknown>) -> Result<()> {
        Ok(())
    }
    fn DrawStrikethrough(&self, _: *const core::ffi::c_void, _: f32, _: f32, _: *const DWRITE_STRIKETHROUGH, _: Ref<IUnknown>) -> Result<()> {
        Ok(())
    }
    fn DrawInlineObject(
        &self,
        _: *const core::ffi::c_void,
        _: f32,
        _: f32,
        _: Ref<IDWriteInlineObject>,
        _: BOOL,
        _: BOOL,
        _: Ref<IUnknown>,
    ) -> Result<()> {
        Ok(())
    }
}

impl Gfx {
    pub fn new() -> Result<Gfx> {
        unsafe {
            let (mut dev, mut ctx) = (None, None);
            for t in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
                if D3D11CreateDevice(
                    None,
                    t,
                    HMODULE::default(),
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                    None,
                    D3D11_SDK_VERSION,
                    Some(&mut dev),
                    None,
                    Some(&mut ctx),
                )
                .is_ok()
                {
                    break;
                }
            }
            let dev: ID3D11Device = dev.ok_or_else(|| Error::new(E_FAIL, "no Direct3D 11 device"))?;
            let ctx: ID3D11DeviceContext = ctx.unwrap();
            let f2: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dx: IDXGIDevice = dev.cast()?;
            if let Ok(d1) = dev.cast::<IDXGIDevice1>() {
                let _ = d1.SetMaximumFrameLatency(1);
            }
            let dc = f2.CreateDevice(&dx)?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            let brush = dc.CreateSolidColorBrush(&Col::WHITE.d(), None)?;
            let dw: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let (fonts, named) = match Self::bundled(&dw) {
                Ok(x) => (Some(x.0), x.1),
                Err(e) => {
                    crate::log(&format!("bundled fonts: {e}"));
                    (None, vec![])
                }
            };

            let v = compile(VS, "main", "vs_4_0").map_err(|e| Error::new(E_FAIL, e))?;
            let mut vs = None;
            dev.CreateVertexShader(&v, None, Some(&mut vs))?;
            let bd = D3D11_BUFFER_DESC {
                ByteWidth: 16 * 72,
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                ..Default::default()
            };
            let mut cb = None;
            dev.CreateBuffer(&bd, None, Some(&mut cb))?;
            let sampler = |m| -> Result<ID3D11SamplerState> {
                let d = D3D11_SAMPLER_DESC {
                    Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                    AddressU: m,
                    AddressV: m,
                    AddressW: m,
                    MaxLOD: f32::MAX,
                    ComparisonFunc: D3D11_COMPARISON_NEVER,
                    MaxAnisotropy: 1,
                    ..Default::default()
                };
                let mut s = None;
                dev.CreateSamplerState(&d, Some(&mut s))?;
                Ok(s.unwrap())
            };
            let smp = sampler(D3D11_TEXTURE_ADDRESS_CLAMP)?;
            let smp_mirror = sampler(D3D11_TEXTURE_ADDRESS_MIRROR)?;
            let dc1 = dc.cast().ok();
            Ok(Gfx {
                dev,
                ctx,
                f2,
                dc,
                dc1,
                dw,
                fonts,
                named,
                labels: Default::default(),
                swap: None.into(),
                back: None.into(),
                size: (0, 0).into(),
                brush,
                shapes: Default::default(),
                used: Default::default(),
                frame: Cell::new(0),
                formats: Default::default(),
                vs: vs.unwrap(),
                cb: cb.unwrap(),
                smp,
                smp_mirror,
                lights: Default::default(),
                emoji: Default::default(),
                spot: Default::default(),
                glow: None.into(),
            })
        }
    }

    unsafe fn bundled(dw: &IDWriteFactory5) -> Result<(IDWriteFontCollection1, Vec<(String, DWRITE_FONT_WEIGHT, DWRITE_FONT_STRETCH)>)> {
        let loader = dw.CreateInMemoryFontFileLoader()?;
        dw.RegisterFontFileLoader(&loader)?;
        let b = dw.CreateFontSetBuilder()?;
        for data in [POPPINS, NEWS_WIDE, NEWS_TEXT] {
            let file = loader.CreateInMemoryFontFileReference(dw, data.as_ptr() as _, data.len() as u32, None)?;
            b.AddFontFile(&file)?;
        }
        let set = b.CreateFontSet()?;
        let col = dw.CreateFontCollectionFromFontSet(&set)?;
        let mut v = vec![];
        for i in 0..col.GetFontFamilyCount() {
            let fam = IDWriteFontCollection1::cast::<IDWriteFontCollection>(&col)?.GetFontFamily(i)?;
            let n = fam.GetFamilyNames()?;
            let mut buf = vec![0u16; n.GetStringLength(0)? as usize + 1];
            n.GetString(0, &mut buf)?;
            let f = fam.GetFont(0)?;
            v.push((String::from_utf16_lossy(&buf[..buf.len() - 1]), f.GetWeight(), f.GetStretch()));
        }
        Ok((col, v))
    }

    // ---- the window's own picture

    pub fn attach(&self, hwnd: HWND, w: u32, h: u32) -> Result<()> {
        unsafe {
            let dx: IDXGIDevice = self.dev.cast()?;
            let fac: IDXGIFactory2 = dx.GetAdapter()?.GetParent()?;
            let mut d = DXGI_SWAP_CHAIN_DESC1 {
                Width: w.max(1),
                Height: h.max(1),
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                Scaling: DXGI_SCALING_NONE,
                ..Default::default()
            };
            let mut s = fac.CreateSwapChainForHwnd(&self.dev, hwnd, &d, None, None);
            if s.is_err() {
                d.SwapEffect = DXGI_SWAP_EFFECT_DISCARD;
                d.Scaling = DXGI_SCALING_STRETCH;
                d.BufferCount = 1;
                s = fac.CreateSwapChainForHwnd(&self.dev, hwnd, &d, None, None);
            }
            let _ = fac.MakeWindowAssociation(hwnd, DXGI_MWA_NO_ALT_ENTER);
            *self.swap.borrow_mut() = Some(s?);
            self.size.set((w.max(1), h.max(1)));
            self.make_back()
        }
    }
    fn make_back(&self) -> Result<()> {
        unsafe {
            let t: ID3D11Texture2D = self.swap.borrow().as_ref().unwrap().GetBuffer(0)?;
            let mut rtv = None;
            self.dev.CreateRenderTargetView(&t, None, Some(&mut rtv))?;
            *self.back.borrow_mut() = Some(Back { rtv: rtv.unwrap(), bmp: self.target_bitmap(&t.cast()?, D2D1_ALPHA_MODE_IGNORE)? });
            Ok(())
        }
    }
    unsafe fn target_bitmap(&self, s: &IDXGISurface, alpha: D2D1_ALPHA_MODE) -> Result<ID2D1Bitmap1> {
        let p = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: alpha },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            ..Default::default()
        };
        self.dc.CreateBitmapFromDxgiSurface(s, Some(&p))
    }
    pub fn resize(&self, w: u32, h: u32) -> Result<()> {
        if (w, h) == self.size.get() || w == 0 || h == 0 {
            return Ok(());
        }
        unsafe {
            self.dc.SetTarget(None);
            *self.back.borrow_mut() = None;
            self.ctx.ClearState();
            self.ctx.Flush();
            self.swap.borrow().as_ref().unwrap().ResizeBuffers(0, w, h, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))?;
        }
        self.size.set((w, h));
        self.make_back()
    }
    /// Shows the frame, waiting for the screen. False when the window can't be seen (then there is no wait).
    pub fn present(&self) -> Result<bool> {
        unsafe {
            let r = self.swap.borrow().as_ref().unwrap().Present(1, DXGI_PRESENT(0));
            r.ok()?;
            Ok(r != DXGI_STATUS_OCCLUDED)
        }
    }

    /// Trades places with another window: what is drawn next goes there. Call it again to change back.
    pub fn swap_window(&self, s: &mut Surface) {
        std::mem::swap(&mut *self.swap.borrow_mut(), &mut s.swap);
        std::mem::swap(&mut *self.back.borrow_mut(), &mut s.back);
        s.size = self.size.replace(s.size);
    }
    /// Lets go of the window being drawn.
    pub fn detach(&self) {
        unsafe {
            self.dc.SetTarget(None);
            *self.back.borrow_mut() = None;
            *self.swap.borrow_mut() = None;
            self.ctx.ClearState();
            self.ctx.Flush();
        }
    }
    /// Shows a second window's frame, without waiting: the lyrics keep the time.
    pub fn show(&self) {
        unsafe {
            let _ = self.swap.borrow().as_ref().unwrap().Present(0, DXGI_PRESENT(0));
        }
    }

    pub fn texture(&self, w: u32, h: u32) -> Result<Tex> {
        unsafe {
            let d = D3D11_TEXTURE2D_DESC {
                Width: w.max(1),
                Height: h.max(1),
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
                ..Default::default()
            };
            let mut t = None;
            self.dev.CreateTexture2D(&d, None, Some(&mut t))?;
            let tex: ID3D11Texture2D = t.unwrap();
            let mut srv = None;
            self.dev.CreateShaderResourceView(&tex, None, Some(&mut srv))?;
            let mut rtv = None;
            self.dev.CreateRenderTargetView(&tex, None, Some(&mut rtv))?;
            let bmp = {
                let p = D2D1_BITMAP_PROPERTIES1 {
                    pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                    dpiX: 96.0,
                    dpiY: 96.0,
                    bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
                    ..Default::default()
                };
                self.dc.CreateBitmapFromDxgiSurface(&tex.cast::<IDXGISurface>()?, Some(&p))?
            };
            Ok(Tex { srv: srv.unwrap(), rtv: rtv.unwrap(), bmp, tex, w: w.max(1), h: h.max(1) })
        }
    }

    /// Starts Direct2D drawing onto a texture, or onto the window.
    pub fn begin(&self, t: Option<&Tex>, clear: Option<Col>) {
        unsafe {
            match t {
                Some(t) => self.dc.SetTarget(&t.bmp),
                None => self.dc.SetTarget(&self.back.borrow().as_ref().unwrap().bmp),
            }
            self.dc.BeginDraw();
            self.dc.SetTransform(&Mat::ID.n());
            self.dc.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            self.dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            if let Some(c) = clear {
                self.dc.Clear(Some(&Col { r: c.r * c.a, g: c.g * c.a, b: c.b * c.a, a: c.a }.d()));
            }
        }
    }
    pub fn end(&self) -> Result<()> {
        unsafe {
            let r = self.dc.EndDraw(None, None);
            self.dc.SetTarget(None);
            r
        }
    }

    // ---- shaders

    pub fn pixel_shader(&self, src: &str, entry: &str) -> std::result::Result<ID3D11PixelShader, String> {
        self.pixel_code(&compile(src, entry, "ps_4_0")?)
    }
    pub fn pixel_code(&self, c: &[u8]) -> std::result::Result<ID3D11PixelShader, String> {
        let mut p = None;
        unsafe { self.dev.CreatePixelShader(c, None, Some(&mut p)).map_err(|e| e.to_string())? };
        Ok(p.unwrap())
    }
    /// Fills a texture (or the window) with a pixel shader. `regs` are its constants, four numbers each.
    pub fn shade(&self, t: Option<&Tex>, ps: &ID3D11PixelShader, regs: &[[f32; 4]], pics: &[Option<&ID3D11ShaderResourceView>], mirror: bool) {
        let back = self.back.borrow();
        let (rtv, w, h) = match t {
            Some(t) => (&t.rtv, t.w, t.h),
            None => (&back.as_ref().unwrap().rtv, self.size.get().0, self.size.get().1),
        };
        self.pass(rtv, w, h, ps, regs, pics, mirror);
    }
    fn pass(
        &self,
        rtv: &ID3D11RenderTargetView,
        w: u32,
        h: u32,
        ps: &ID3D11PixelShader,
        regs: &[[f32; 4]],
        pics: &[Option<&ID3D11ShaderResourceView>],
        mirror: bool,
    ) {
        unsafe {
            let mut r = [[0f32; 4]; 72];
            for (i, v) in regs.iter().enumerate().take(72) {
                r[i] = *v;
            }
            let c = &self.ctx;
            c.UpdateSubresource(&self.cb, 0, None, r.as_ptr() as _, 0, 0);
            c.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
            c.OMSetBlendState(None, None, u32::MAX);
            c.RSSetState(None);
            c.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: w as f32, Height: h as f32, MaxDepth: 1.0, ..Default::default() }]));
            c.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            c.IASetInputLayout(None);
            c.VSSetShader(&self.vs, None);
            c.PSSetShader(ps, None);
            c.PSSetConstantBuffers(0, Some(&[Some(self.cb.clone())]));
            let s = if mirror { &self.smp_mirror } else { &self.smp };
            c.PSSetSamplers(0, Some(&std::array::from_fn::<_, 6, _>(|_| Some(s.clone()))));
            let v: Vec<Option<ID3D11ShaderResourceView>> = pics.iter().map(|p| p.cloned()).collect();
            c.PSSetShaderResources(0, Some(&v));
            c.Draw(3, 0);
            c.PSSetShaderResources(0, Some(&[const { None }; 6]));
            c.OMSetRenderTargets(None, None);
        }
    }
    /// Puts new pixels into a part of a texture; `px` is the whole picture.
    pub fn renew(&self, t: &Tex, px: &[u8], x0: usize, y0: usize, x1: usize, y1: usize) {
        let row = t.w as usize * 4;
        if x1 <= x0 || y1 <= y0 || px.len() < row * y1 {
            return;
        }
        let b = D3D11_BOX { left: x0 as u32, top: y0 as u32, front: 0, right: x1 as u32, bottom: y1 as u32, back: 1 };
        unsafe { self.ctx.UpdateSubresource(&t.tex, 0, Some(&b), px[y0 * row + x0 * 4..].as_ptr() as _, row as u32, 0) };
    }
    /// A texture's pixels (for tests).
    pub fn read(&self, t: &Tex) -> Result<Pic> {
        unsafe {
            let mut d = D3D11_TEXTURE2D_DESC::default();
            t.tex.GetDesc(&mut d);
            d.Usage = D3D11_USAGE_STAGING;
            d.BindFlags = 0;
            d.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            let mut s = None;
            self.dev.CreateTexture2D(&d, None, Some(&mut s))?;
            let s: ID3D11Texture2D = s.unwrap();
            self.ctx.CopyResource(&s, &t.tex);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            self.ctx.Map(&s, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
            let (w, h) = (t.w as usize, t.h as usize);
            let mut px = Vec::with_capacity(w * h * 4);
            for y in 0..h {
                px.extend_from_slice(std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize), w * 4));
            }
            self.ctx.Unmap(&s, 0);
            Ok(Pic { w, h, px })
        }
    }

    // ---- pictures

    pub fn bitmap(&self, p: &Pic) -> Result<ID2D1Bitmap1> {
        unsafe {
            let pr = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };
            self.dc.CreateBitmap(D2D_SIZE_U { width: p.w as u32, height: p.h as u32 }, Some(p.px.as_ptr() as _), p.w as u32 * 4, &pr)
        }
    }
    /// An emoji's picture.
    pub fn emoji(&self, e: &str) -> Option<ID2D1Bitmap1> {
        if let Some(b) = self.emoji.borrow().get(e) {
            return b.clone();
        }
        let found = self.emoji_pic(e).and_then(|p| self.bitmap(&p).ok());
        self.emoji.borrow_mut().insert(e.into(), found.clone());
        found
    }
    pub fn emoji_pic(&self, e: &str) -> Option<Pic> {
        static ALL: &[u8] = include_bytes!("../assets/emoji.bin");
        let (k, mut i, mut found) = (e.replace('\u{FE0F}', ""), 0, None);
        while i + 6 <= ALL.len() {
            let n = u16::from_le_bytes([ALL[i], ALL[i + 1]]) as usize;
            let m = u32::from_le_bytes(ALL[i + 2..i + 6].try_into().unwrap()) as usize;
            if &ALL[i + 6..i + 6 + n] == k.as_bytes() {
                found = decode(&ALL[i + 6 + n..i + 6 + n + m]).ok();
                break;
            }
            i += 6 + n + m;
        }
        found
    }
    pub fn picture(&self, p: &Pic) -> Result<ID3D11ShaderResourceView> {
        unsafe {
            let d = D3D11_TEXTURE2D_DESC {
                Width: p.w as u32,
                Height: p.h as u32,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_IMMUTABLE,
                BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                ..Default::default()
            };
            let i = D3D11_SUBRESOURCE_DATA { pSysMem: p.px.as_ptr() as _, SysMemPitch: p.w as u32 * 4, SysMemSlicePitch: 0 };
            let mut t = None;
            self.dev.CreateTexture2D(&d, Some(&i), Some(&mut t))?;
            let mut s = None;
            self.dev.CreateShaderResourceView(t.as_ref().unwrap(), None, Some(&mut s))?;
            Ok(s.unwrap())
        }
    }

    // ---- words

    fn face(&self, f: Font) -> (Option<IDWriteFontCollection>, String, DWRITE_FONT_WEIGHT, DWRITE_FONT_STYLE, DWRITE_FONT_STRETCH) {
        let own = |n: &str| {
            self.named
                .iter()
                .find(|x| if n == "Lyriq News" { x.0.starts_with(n) && !x.0.contains("Text") } else { x.0.starts_with(n) })
                .map(|x| (self.fonts.as_ref().and_then(|c| c.cast().ok()), x.0.clone(), x.1, DWRITE_FONT_STYLE_NORMAL, x.2))
        };
        // (DirectWrite takes "Wide" out of a family's name and calls it "Lyriq News")
        let sys = |n: &str, w| (None, n.to_string(), w, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL);
        let first = |l: &[&'static str]| l.iter().copied().find(|n| self.installed(n)).unwrap_or("Arial");
        match f {
            Font::Pop => own("Poppins").unwrap_or(sys("Segoe UI", DWRITE_FONT_WEIGHT_BLACK)),
            Font::NewsWide => own("Lyriq News").unwrap_or(sys("Arial", DWRITE_FONT_WEIGHT_BOLD)),
            Font::NewsText => own("Lyriq News Text").unwrap_or(sys("Arial", DWRITE_FONT_WEIGHT_BOLD)),
            Font::Black => sys("Segoe UI Black", DWRITE_FONT_WEIGHT_BLACK),
            Font::Bold => sys("Segoe UI", DWRITE_FONT_WEIGHT_BOLD),
            Font::Mono => sys(first(&["Consolas", "Cascadia Mono", "Courier New"]), DWRITE_FONT_WEIGHT_NORMAL),
            Font::Code => sys(first(&["Cascadia Code", "Cascadia Mono", "JetBrains Mono", "Consolas", "Courier New"]), DWRITE_FONT_WEIGHT_SEMI_BOLD),
            Font::Fine => sys(first(&["Didot", "Bodoni MT", "Bodoni 72", "Constantia", "Georgia", "Cambria"]), DWRITE_FONT_WEIGHT_LIGHT),
            Font::Flow => sys(first(&["Gabriola", "Edwardian Script ITC", "Palace Script MT", "Segoe Script", "Georgia"]), DWRITE_FONT_WEIGHT_NORMAL),
            Font::Calli => sys(first(&["Palace Script MT", "Lucida Calligraphy", "Segoe Script", "Segoe UI"]), DWRITE_FONT_WEIGHT_NORMAL),
            Font::Script => sys(first(&["Segoe Script", "Segoe Print", "Segoe UI"]), DWRITE_FONT_WEIGHT_BOLD),
            Font::Pen => sys(first(&["Ink Free", "Segoe Print", "Segoe Script", "Segoe UI"]), DWRITE_FONT_WEIGHT_NORMAL),
            Font::Impact => sys(
                if self.installed("Impact") { "Impact" } else { "Arial" },
                if self.installed("Impact") { DWRITE_FONT_WEIGHT_NORMAL } else { DWRITE_FONT_WEIGHT_BLACK },
            ),
            Font::Cond => {
                let mut x = sys(if self.installed("Bahnschrift") { "Bahnschrift" } else { "Arial" }, DWRITE_FONT_WEIGHT_BOLD);
                x.4 = DWRITE_FONT_STRETCH_CONDENSED;
                x
            }
            Font::Light => sys("Segoe UI", DWRITE_FONT_WEIGHT_LIGHT),
            Font::Ui => sys("Segoe UI", DWRITE_FONT_WEIGHT_NORMAL),
            Font::Semi => sys("Segoe UI", DWRITE_FONT_WEIGHT_SEMI_BOLD),
            Font::Serif => sys("Georgia", DWRITE_FONT_WEIGHT_NORMAL),
            Font::SerifI => {
                let mut x = sys("Georgia", DWRITE_FONT_WEIGHT_NORMAL);
                x.3 = DWRITE_FONT_STYLE_ITALIC;
                x
            }
            Font::Hero => {
                if self.installed("Impact") {
                    sys("Impact", DWRITE_FONT_WEIGHT_BOLD)
                } else {
                    sys("Arial", DWRITE_FONT_WEIGHT_BOLD)
                }
            }
        }
    }
    fn installed(&self, name: &str) -> bool {
        unsafe {
            let mut c = None;
            let _ = IDWriteFactory::GetSystemFontCollection(&self.dw, &mut c, false);
            let (mut i, mut there) = (0, BOOL(0));
            c.is_some_and(|c| c.FindFamilyName(&HSTRING::from(name), &mut i, &mut there).is_ok() && there.as_bool())
        }
    }
    fn format(&self, f: Font, size: f32) -> Result<IDWriteTextFormat> {
        let key = (f, (size * 4.0) as u32);
        if let Some(x) = self.formats.borrow().get(&key) {
            return Ok(x.clone());
        }
        let (c, name, w, s, st) = self.face(f);
        let fmt = unsafe {
            let t = self.dw.CreateTextFormat(&HSTRING::from(name), c.as_ref(), w, s, st, size, w!("en-us"))?;
            t.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            t
        };
        self.formats.borrow_mut().insert(key, fmt.clone());
        Ok(fmt)
    }
    pub fn shape(&self, f: Font, s: &str) -> Rc<Shape> {
        // (the key is borrowed as a whole, so a String is made only when the word is new; words are short)
        let key = (f, s.to_string());
        if let Some(x) = self.shapes.borrow().get(&key) {
            return x.clone();
        }
        let made = Rc::new(self.outline(f, s).or_else(|_| self.outline(Font::Pop, s)).unwrap_or_else(|e| {
            crate::log(&format!("shape '{s}': {e}"));
            self.empty()
        }));
        let mut m = self.shapes.borrow_mut();
        if m.len() > 2500 {
            // every other one that nobody holds goes, not all of them at once
            let mut n = 0;
            m.retain(|_, s| {
                n += 1;
                n % 2 == 0 || Rc::strong_count(s) > 1
            });
        }
        m.insert(key, made.clone());
        made
    }
    /// Makes one of the coming words ready in the fonts now in use, so that nothing has to be made at the moment it appears.
    pub fn warm<'a>(&self, words: impl Iterator<Item = &'a str>) {
        let now = self.frame.get() + 1;
        self.frame.set(now);
        let fonts: Vec<_> = self.used.borrow().iter().filter(|u| now - u.1 .1 < 240).map(|u| (*u.0, u.1 .0)).collect();
        for w in words {
            for ((f, caps), k) in &fonts {
                let t = if *caps { w.to_uppercase() } else { w.to_string() };
                let key = (*f, t);
                if !self.shapes.borrow().contains_key(&key) {
                    let s = self.shape(*f, &key.1);
                    self.realize(&s, *k);
                    return;
                }
            }
        }
    }
    fn realize(&self, s: &Shape, k: f64) {
        if let Some(d1) = &self.dc1 {
            let q = k * 1.4;
            *s.ready.borrow_mut() = unsafe { d1.CreateFilledGeometryRealization(&s.geo, (0.2 / q) as f32) }.ok().map(|x| (q, x));
        }
    }
    fn empty(&self) -> Shape {
        let g: ID2D1Geometry = unsafe { self.f2.CreateRectangleGeometry(&D2D_RECT_F::default()).unwrap().cast().unwrap() };
        Shape {
            geo: g,
            w: 1.0,
            h: 120.0,
            base: 95.0,
            drop: 35.0,
            top: -70.0,
            bottom: 0.0,
            left: 0.0,
            right: 1.0,
            ready: None.into(),
            edge: Default::default(),
            font: None,
        }
    }
    fn outline(&self, f: Font, s: &str) -> Result<Shape> {
        unsafe {
            let u: Vec<u16> = s.encode_utf16().collect();
            let l = self.dw.CreateTextLayout(&u, &self.format(f, 100.0)?, 1e6, 1e4)?;
            let mut m = DWRITE_TEXT_METRICS::default();
            l.GetMetrics(&mut m)?;
            let mut lm = [DWRITE_LINE_METRICS::default(); 1];
            let mut n = 0;
            let _ = l.GetLineMetrics(Some(&mut lm), &mut n);
            let path = self.f2.CreatePathGeometry()?;
            let sink = path.Open()?;
            sink.SetFillMode(D2D1_FILL_MODE_WINDING);
            let r: IDWriteTextRenderer = Outliner { out: sink.cast()? }.into();
            let drawn = l.Draw(None, &r, 0.0, -lm[0].baseline);
            sink.Close().inspect_err(|e| crate::log(&format!("close {f:?} {e}")))?;
            drawn.inspect_err(|e| crate::log(&format!("draw {f:?} {e}")))?;
            let geo: ID2D1Geometry = path.cast()?;
            let b = geo.GetBounds(None).unwrap_or_default();
            Ok(Shape {
                geo,
                w: m.widthIncludingTrailingWhitespace as f64,
                h: lm[0].height as f64,
                base: lm[0].baseline as f64,
                drop: (lm[0].baseline - lm[0].height / 2.0) as f64,
                top: b.top as f64,
                bottom: b.bottom as f64,
                left: b.left as f64,
                right: b.right as f64,
                ready: None.into(),
                edge: Default::default(),
                font: Some((f, s.chars().nth(1).is_some() && s.chars().any(|c| c.is_uppercase()) && !s.chars().any(|c| c.is_lowercase()))),
            })
        }
    }
    /// An outline with every point moved by a rule.
    pub fn bend(&self, s: &Shape, map: impl Fn(f64, f64) -> (f64, f64) + 'static) -> Shape {
        let made = unsafe {
            (|| -> Result<Shape> {
                let path = self.f2.CreatePathGeometry()?;
                let sink = path.Open()?;
                sink.SetFillMode(D2D1_FILL_MODE_WINDING);
                let b: ID2D1SimplifiedGeometrySink = Bent { out: sink.cast()?, map: Box::new(map), at: Cell::new((0.0, 0.0)) }.into();
                let ok = s.geo.Simplify(D2D1_GEOMETRY_SIMPLIFICATION_OPTION_LINES, None, 0.15, &b);
                sink.Close()?;
                ok?;
                self.solid(path.cast()?)
            })()
        };
        made.unwrap_or_else(|_| self.empty())
    }
    fn solid(&self, geo: ID2D1Geometry) -> Result<Shape> {
        let b = unsafe { geo.GetBounds(None)? };
        let (top, bottom, left, right) = (b.top as f64, b.bottom as f64, b.left as f64, b.right as f64);
        Ok(Shape {
            geo,
            w: right - left,
            h: bottom - top,
            base: 0.0,
            drop: 0.0,
            top,
            bottom,
            left,
            right,
            ready: None.into(),
            edge: Default::default(),
            font: None,
        })
    }
    /// Parts that overlap become one shape, with one edge around it.
    pub fn joined(&self, s: Shape) -> Shape {
        let made = unsafe {
            (|| -> Result<Shape> {
                let path = self.f2.CreatePathGeometry()?;
                let sink = path.Open()?;
                let ok = s.geo.Outline(None, 0.05, &sink);
                sink.Close()?;
                ok?;
                self.solid(path.cast()?)
            })()
        };
        made.unwrap_or(s)
    }
    /// A drawn shape: points joined by straight lines; each part closed or not.
    pub fn outline_of(&self, parts: &[Vec<(f64, f64)>], closed: bool) -> Option<Shape> {
        unsafe {
            let path = self.f2.CreatePathGeometry().ok()?;
            let sink = path.Open().ok()?;
            sink.SetFillMode(D2D1_FILL_MODE_WINDING);
            for p in parts.iter().filter(|p| p.len() > 1) {
                sink.BeginFigure(v2(p[0].0, p[0].1), if closed { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW });
                let v: Vec<Vector2> = p[1..].iter().map(|q| v2(q.0, q.1)).collect();
                sink.AddLines(&v);
                sink.EndFigure(if closed { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
            }
            sink.Close().ok()?;
            self.solid(path.cast().ok()?).ok()
        }
    }

    // ---- planes: pictures of plain numbers, for work done on the graphics card

    pub fn plane(&self, w: u32, h: u32, four: bool) -> Result<Plane> {
        unsafe {
            let d = D3D11_TEXTURE2D_DESC {
                Width: w.max(1),
                Height: h.max(1),
                MipLevels: 1,
                ArraySize: 1,
                Format: if four { DXGI_FORMAT_R16G16B16A16_FLOAT } else { DXGI_FORMAT_R16_FLOAT },
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
                ..Default::default()
            };
            let (mut t, mut srv, mut rtv) = (None, None, None);
            self.dev.CreateTexture2D(&d, None, Some(&mut t))?;
            let t: ID3D11Texture2D = t.unwrap();
            self.dev.CreateShaderResourceView(&t, None, Some(&mut srv))?;
            self.dev.CreateRenderTargetView(&t, None, Some(&mut rtv))?;
            Ok(Plane { srv: srv.unwrap(), rtv: rtv.unwrap(), w: w.max(1), h: h.max(1) })
        }
    }
    /// Fills a plane with a pixel shader.
    pub fn work(&self, t: &Plane, ps: &ID3D11PixelShader, regs: &[[f32; 4]], pics: &[Option<&ID3D11ShaderResourceView>]) {
        self.pass(&t.rtv, t.w, t.h, ps, regs, pics, false);
    }
    /// Adds up soft round spots (x, y, radius, all in the plane's pixels) into an emptied plane.
    pub fn spots(&self, t: &Plane, at: &[[f32; 4]]) -> std::result::Result<(), String> {
        const SRC: &str = "Texture2D<float4> P : register(t0); cbuffer C : register(b0) { float4 S; }; struct O { float4 p : SV_Position; float2 q : TEXCOORD0; };
O vs(uint n : SV_VertexID) { uint i = n / 6, m = n % 6, v = m < 3 ? m : m < 4 ? 2 : m < 5 ? 1 : 3; float4 a = P.Load(int3(i % 256, i / 256, 0)); O o; o.q = float2(v & 1, v >> 1) * 2 - 1; float2 c = a.xy + o.q * a.z; o.p = a.z < 0.2 ? float4(9, 9, 9, 1) : float4(c / S.xy * float2(2, -2) + float2(-1, 1), 0, 1); return o; }
float4 ps(O o) : SV_Target { float q = saturate(1 - dot(o.q, o.q)); return q * q * q; }";
        unsafe {
            let e = |e: Error| e.to_string();
            let mut s = self.spot.borrow_mut();
            if s.as_ref().is_none_or(|s| s.n < at.len()) {
                let c = compile(SRC, "vs", "vs_4_0")?;
                let (mut vs, mut b, mut v, mut bl) = (None, None, None, None);
                self.dev.CreateVertexShader(&c, None, Some(&mut vs)).map_err(e)?;
                let d = D3D11_TEXTURE2D_DESC {
                    Width: 256,
                    Height: at.len().div_ceil(256) as u32,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                    ..Default::default()
                };
                self.dev.CreateTexture2D(&d, None, Some(&mut b)).map_err(e)?;
                let b: ID3D11Texture2D = b.unwrap();
                self.dev.CreateShaderResourceView(&b, None, Some(&mut v)).map_err(e)?;
                let mut r = D3D11_BLEND_DESC::default();
                r.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                    BlendEnable: true.into(),
                    SrcBlend: D3D11_BLEND_ONE,
                    DestBlend: D3D11_BLEND_ONE,
                    BlendOp: D3D11_BLEND_OP_ADD,
                    SrcBlendAlpha: D3D11_BLEND_ONE,
                    DestBlendAlpha: D3D11_BLEND_ONE,
                    BlendOpAlpha: D3D11_BLEND_OP_ADD,
                    RenderTargetWriteMask: 15,
                };
                self.dev.CreateBlendState(&r, Some(&mut bl)).map_err(e)?;
                *s = Some(Spots { vs: vs.unwrap(), ps: self.pixel_shader(SRC, "ps")?, b, v: v.unwrap(), add: bl.unwrap(), n: at.len() });
            }
            let s = s.as_ref().unwrap();
            let c = &self.ctx;
            let mut rows = at.to_vec();
            rows.resize(at.len().next_multiple_of(256), [0.0; 4]);
            let part = D3D11_BOX { left: 0, top: 0, front: 0, right: 256, bottom: rows.len() as u32 / 256, back: 1 };
            c.UpdateSubresource(&s.b, 0, Some(&part), rows.as_ptr() as _, 4096, 0);
            let mut r = [[0f32; 4]; 72];
            r[0] = [t.w as f32, t.h as f32, 0.0, 0.0];
            c.UpdateSubresource(&self.cb, 0, None, r.as_ptr() as _, 0, 0);
            c.ClearRenderTargetView(&t.rtv, &[0.0; 4]);
            c.OMSetRenderTargets(Some(&[Some(t.rtv.clone())]), None);
            c.OMSetBlendState(&s.add, None, u32::MAX);
            c.RSSetState(None);
            c.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: t.w as f32, Height: t.h as f32, MaxDepth: 1.0, ..Default::default() }]));
            c.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            c.IASetInputLayout(None);
            c.VSSetShader(&s.vs, None);
            c.PSSetShader(&s.ps, None);
            c.VSSetConstantBuffers(0, Some(&[Some(self.cb.clone())]));
            c.VSSetShaderResources(0, Some(&[Some(s.v.clone())]));
            c.Draw(at.len() as u32 * 6, 0);
            c.VSSetShaderResources(0, Some(&[None]));
            c.OMSetBlendState(None, None, u32::MAX);
            c.OMSetRenderTargets(None, None);
        }
        Ok(())
    }
    /// Asks for a texture's pixels; `fetched` hands them over once they have come, without anyone waiting.
    pub fn fetch(&self, t: &Tex) -> Option<ID3D11Texture2D> {
        unsafe {
            let mut d = D3D11_TEXTURE2D_DESC::default();
            t.tex.GetDesc(&mut d);
            d.Usage = D3D11_USAGE_STAGING;
            d.BindFlags = 0;
            d.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            let mut s = None;
            self.dev.CreateTexture2D(&d, None, Some(&mut s)).ok()?;
            self.ctx.CopyResource(s.as_ref()?, &t.tex);
            s
        }
    }
    pub fn fetched(&self, s: &ID3D11Texture2D) -> Option<Pic> {
        unsafe {
            let mut d = D3D11_TEXTURE2D_DESC::default();
            s.GetDesc(&mut d);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            self.ctx.Map(s, 0, D3D11_MAP_READ, D3D11_MAP_FLAG_DO_NOT_WAIT.0 as u32, Some(&mut m)).ok()?;
            let (w, h) = (d.Width as usize, d.Height as usize);
            let mut px = Vec::with_capacity(w * h * 4);
            for y in 0..h {
                px.extend_from_slice(std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize), w * 4));
            }
            self.ctx.Unmap(s, 0);
            Some(Pic { w, h, px })
        }
    }
    /// `face`: the weight, or 1 for the icon font. `max`: where lines break; none when it is 0.
    pub fn label(&self, text: &str, size: f64, face: u32, max: f64) -> Rc<Label> {
        let key = (text.to_string(), (size * 100.0) as u32, face, max.round() as i32);
        if let Some(l) = self.labels.borrow().get(&key) {
            return l.clone();
        }
        let make = |text: &str, other: Option<&str>| unsafe {
            (|| -> Result<Label> {
                let icons = if self.installed("Segoe MDL2 Assets") { "Segoe MDL2 Assets" } else { "Segoe Fluent Icons" };
                let (name, weight) = if face == 1 { (icons, 400) } else { ("Segoe UI", face) };
                let (name, weight) = other.map_or((name, weight), |o| (o, 400));
                let (st, sh) = (DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL);
                let f = self.dw.CreateTextFormat(&HSTRING::from(name), None, DWRITE_FONT_WEIGHT(weight as i32), st, sh, size as f32, w!("en-us"))?;
                if max <= 0.0 {
                    f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                }
                let u: Vec<u16> = text.encode_utf16().collect();
                let l = self.dw.CreateTextLayout(&u, &f, if max > 0.0 { max as f32 } else { 1e5 }, 1e5)?;
                let mut m = DWRITE_TEXT_METRICS::default();
                l.GetMetrics(&mut m)?;
                Ok(Label { l, w: (m.widthIncludingTrailingWhitespace as f64).ceil(), h: m.height as f64 })
            })()
        };
        // (a PC without these fonts still gets words)
        let made = make(text, None).or_else(|_| make(text, Some("Arial"))).or_else(|_| make(" ", Some("Arial")));
        let made = Rc::new(made.expect("text layout"));
        let mut m = self.labels.borrow_mut();
        if m.len() > 3000 {
            m.clear();
        }
        m.insert(key, made.clone());
        made
    }
    /// An outline that isn't kept here: for long rows of text that are used once.
    pub fn fresh(&self, f: Font, s: &str) -> Shape {
        self.outline(f, s).unwrap_or_else(|_| self.empty())
    }
    /// Width at 100 units, with the bit of air either side that the lyric styles reckon with.
    pub fn wide(&self, f: Font, s: &str) -> f64 {
        self.shape(f, s).w + 28.0
    }
}

pub fn decode(bytes: &[u8]) -> Result<Pic> {
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let s = f.CreateStream()?;
        s.InitializeFromMemory(bytes)?;
        let d = f.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
        let c = f.CreateFormatConverter()?;
        c.Initialize(&d.GetFrame(0)?, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let (mut w, mut h) = (0, 0);
        c.GetSize(&mut w, &mut h)?;
        let mut px = vec![0u8; (w * h * 4) as usize];
        c.CopyPixels(std::ptr::null(), w * 4, &mut px)?;
        Ok(Pic { w: w as usize, h: h as usize, px })
    }
}

// ------------------------------------------------------------------ the canvas the styles draw on

/// Draws in its own coordinates: (0, 0) to (w, h), whatever part of the window that is.
pub struct Cv<'a> {
    pub g: &'a Gfx,
    m: Vec<Mat>,
    op: Vec<f64>,
    /// when asked for: where each word was put (the word, its transform from the canvas, its width, how solid it is)
    pub marks: Option<Vec<(String, Mat, f64, f64)>>,
}

impl<'a> Cv<'a> {
    pub fn new(g: &'a Gfx, base: Mat) -> Cv<'a> {
        Cv { g, m: vec![base], op: vec![1.0], marks: None }
    }
    fn top(&self) -> Mat {
        *self.m.last().unwrap()
    }
    pub fn push(&mut self, t: Mat) {
        let m = t.then(self.top());
        self.m.push(m);
    }
    pub fn pop(&mut self) {
        self.m.pop();
    }
    pub fn fade(&mut self, a: f64) {
        let o = self.op.last().unwrap() * a.clamp(0.0, 1.0);
        self.op.push(o);
    }
    pub fn unfade(&mut self) {
        self.op.pop();
    }
    pub fn clip(&self, x: f64, y: f64, w: f64, h: f64) {
        unsafe {
            self.g.dc.SetTransform(&self.top().n());
            self.g.dc.PushAxisAlignedClip(&rf(x, y, w, h), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }
    }
    pub fn unclip(&self) {
        unsafe {
            self.g.dc.PopAxisAlignedClip();
        }
    }
    fn ink(&self, c: Col) -> bool {
        let a = c.a as f64 * self.op.last().unwrap();
        if a < 0.003 {
            return false;
        }
        unsafe {
            self.g.dc.SetTransform(&self.top().n());
            self.g.brush.SetColor(&Col { a: a as f32, ..c }.d());
        }
        true
    }
    pub fn rect(&self, x: f64, y: f64, w: f64, h: f64, c: Col) {
        if self.ink(c) {
            unsafe {
                self.g.dc.FillRectangle(&rf(x, y, w, h), &self.g.brush);
            }
        }
    }
    pub fn rrect(&self, x: f64, y: f64, w: f64, h: f64, r: f64, c: Col) {
        if self.ink(c) {
            unsafe {
                self.g.dc.FillRoundedRectangle(&rr(x, y, w, h, r), &self.g.brush);
            }
        }
    }
    pub fn rring(&self, x: f64, y: f64, w: f64, h: f64, r: f64, t: f64, c: Col) {
        if self.ink(c) {
            unsafe {
                self.g.dc.DrawRoundedRectangle(&rr(x, y, w, h, r), &self.g.brush, t as f32, None);
            }
        }
    }
    pub fn dot(&self, x: f64, y: f64, rx: f64, ry: f64, c: Col) {
        if self.ink(c) {
            unsafe {
                self.g.dc.FillEllipse(&el(x, y, rx, ry), &self.g.brush);
            }
        }
    }
    pub fn ring(&self, x: f64, y: f64, rx: f64, ry: f64, t: f64, c: Col) {
        if self.ink(c) {
            unsafe {
                self.g.dc.DrawEllipse(&el(x, y, rx, ry), &self.g.brush, t as f32, None);
            }
        }
    }
    pub fn line(&self, a: (f64, f64), b: (f64, f64), t: f64, c: Col) {
        if self.ink(c) {
            unsafe {
                self.g.dc.DrawLine(v2(a.0, a.1), v2(b.0, b.1), &self.g.brush, t as f32, None);
            }
        }
    }

    /// A radial wash inside a rectangle; stops are (place 0..1, colour).
    pub fn wash(&self, r: (f64, f64, f64, f64), centre: (f64, f64), radius: (f64, f64), stops: &[(f64, Col)]) {
        let o = *self.op.last().unwrap();
        unsafe {
            self.g.dc.SetTransform(&self.top().n());
            let s: Vec<D2D1_GRADIENT_STOP> = stops.iter().map(|(p, c)| D2D1_GRADIENT_STOP { position: *p as f32, color: c.a(o).stop() }).collect();
            let Ok(col) = ID2D1RenderTarget::CreateGradientStopCollection(&self.g.dc, &s, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return };
            let p = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                center: v2(centre.0, centre.1),
                gradientOriginOffset: v2(0.0, 0.0),
                radiusX: radius.0 as f32,
                radiusY: radius.1 as f32,
            };
            if let Ok(b) = self.g.dc.CreateRadialGradientBrush(&p, None, &col) {
                self.g.dc.FillRectangle(&rf(r.0, r.1, r.2, r.3), &b);
            }
        }
    }
    fn light(&self, glass: bool) -> Option<ID2D1Bitmap1> {
        let mut l = self.g.glow.borrow_mut();
        if l.is_none() {
            let make = |f: &dyn Fn(f64, f64) -> f64, n: usize| {
                let mut px = vec![0u8; n * n * 4];
                for y in 0..n {
                    for x in 0..n {
                        let u = |q: usize| (q as f64 + 0.5) / n as f64 * 2.0 - 1.0;
                        let v = (f(u(x), u(y)).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                        px[(y * n + x) * 4..][..4].fill(v);
                    }
                }
                self.g.bitmap(&Pic { w: n, h: n, px }).ok()
            };
            let soft = make(&|x, y| 1.0 - x.hypot(y), 256)?;
            // where a point lies between the highlight (up and to the left) and the outer edge, 1.24 out from the middle
            let ball = make(
                &|x, y| {
                    let d = x.hypot(y);
                    let (fx, fy) = (-0.40, -0.56);
                    let (dx, dy) = (x - fx, y - fy);
                    let (a, b, c) = (dx * dx + dy * dy, fx * dx + fy * dy, fx * fx + fy * fy - 1.24 * 1.24);
                    let t = if a < 1e-9 { 0.0 } else { a / (-b + (b * b - a * c).max(0.0).sqrt()) };
                    let s = [(0.0, 0.20), (0.35, 0.063), (0.72, 0.024), (0.94, 0.17), (1.0, 0.29)];
                    let mut v = 0.29;
                    for w in s.windows(2) {
                        if t <= w[1].0 {
                            v = w[0].1 + (w[1].1 - w[0].1) * ((t - w[0].0) / (w[1].0 - w[0].0)).clamp(0.0, 1.0);
                            break;
                        }
                    }
                    v * ((1.0 - d) * 256.0).clamp(0.0, 1.0)
                },
                512,
            )?;
            *l = Some((soft, ball));
        }
        l.as_ref().map(|l| if glass { l.1.clone() } else { l.0.clone() })
    }
    /// Liquid glass: clear in the middle, a bright rim, a soft highlight at the top left.
    pub fn glass(&self, x: f64, y: f64, r: f64) {
        if let Some(b) = self.light(true) {
            self.image(&b, x - r, y - r, r * 2.0, r * 2.0, 1.0);
        }
    }
    /// A soft light of any colour; its picture is made once.
    pub fn tinted(&self, x: f64, y: f64, r: f64, c: Col, a: f64) {
        let b = |v: f32| (v * 255.0 + 0.5) as u8;
        let key = [b(c.b), b(c.g), b(c.r)];
        let mut m = self.g.lights.borrow_mut();
        if m.len() > 12 {
            m.clear();
        }
        if !m.contains_key(&key) {
            let n = 128;
            let mut px = vec![0u8; n * n * 4];
            let u = |q: usize| (q as f64 + 0.5) / n as f64 * 2.0 - 1.0;
            for i in 0..n * n {
                let v = (1.0 - u(i % n).hypot(u(i / n))).max(0.0);
                for (d, s) in px[i * 4..].iter_mut().zip([key[0], key[1], key[2], 255]) {
                    *d = (s as f64 * v + 0.5) as u8;
                }
            }
            let Ok(p) = self.g.bitmap(&Pic { w: n, h: n, px }) else { return };
            m.insert(key, p);
        }
        self.image(&m[&key], x - r, y - r, r * 2.0, r * 2.0, a);
    }
    /// The same, wider than tall or the other way round. Colours are rounded a little, so that slowly changing ones share their pictures.
    pub fn pool(&mut self, x: f64, y: f64, rx: f64, ry: f64, c: Col, a: f64) {
        let q = |v: f32| (v * 24.0).round() / 24.0;
        self.push(Mat::new(rx, 0.0, 0.0, ry, x, y));
        self.tinted(0.0, 0.0, 1.0, Col { r: q(c.r), g: q(c.g), b: q(c.b), a: 1.0 }, a);
        self.pop();
    }
    /// A soft white light.
    pub fn glow(&self, x: f64, y: f64, rx: f64, ry: f64, a: f64) {
        if let Some(b) = self.light(false) {
            self.image(&b, x - rx, y - ry, rx * 2.0, ry * 2.0, a);
        }
    }
    /// A clip that may be slanted or turned with the drawing (an axis-aligned one can't be).
    pub fn layer_clip(&self, x: f64, y: f64, w: f64, h: f64) {
        self.layer_round(x, y, w, h, 0.0)
    }
    pub fn layer_round(&self, x: f64, y: f64, w: f64, h: f64, rad: f64) {
        unsafe {
            self.g.dc.SetTransform(&self.top().n());
            let r = self.g.f2.CreateRoundedRectangleGeometry(&rr(x, y, w, h, rad)).ok().and_then(|r| r.cast::<ID2D1Geometry>().ok());
            let p = D2D1_LAYER_PARAMETERS1 {
                contentBounds: D2D_RECT_F { left: -1e9, top: -1e9, right: 1e9, bottom: 1e9 },
                geometricMask: std::mem::ManuallyDrop::new(r),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Mat::ID.n(),
                opacity: 1.0,
                opacityBrush: std::mem::ManuallyDrop::new(None),
                layerOptions: D2D1_LAYER_OPTIONS1_NONE,
            };
            self.g.dc.PushLayer(&p, None);
            let _ = std::mem::ManuallyDrop::into_inner(p.geometricMask);
        }
    }
    pub fn layer_end(&self) {
        unsafe {
            self.g.dc.PopLayer();
        }
    }
    fn down(&self, y0: f64, y1: f64, a: Col, b: Col) -> Option<ID2D1LinearGradientBrush> {
        self.across((0.0, y0), (0.0, y1), &[(0.0, a), (1.0, b)])
    }
    fn across(&self, from: (f64, f64), to: (f64, f64), stops: &[(f64, Col)]) -> Option<ID2D1LinearGradientBrush> {
        let o = *self.op.last().unwrap();
        unsafe {
            let s: Vec<_> = stops.iter().map(|s| D2D1_GRADIENT_STOP { position: s.0 as f32, color: s.1.a(o).stop() }).collect();
            let col = ID2D1RenderTarget::CreateGradientStopCollection(&self.g.dc, &s, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP).ok()?;
            let p = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: v2(from.0, from.1), endPoint: v2(to.0, to.1) };
            self.g.dc.CreateLinearGradientBrush(&p, None, &col).ok()
        }
    }
    /// A rounded box whose colour changes from its top to its bottom; `t` above 0 draws just its edge.
    pub fn rrect_grad(&self, x: f64, y: f64, w: f64, h: f64, r: f64, t: f64, stops: &[(f64, Col)]) {
        if let Some(br) = self.across((x, y), (x, y + h), stops) {
            unsafe {
                self.g.dc.SetTransform(&self.top().n());
                if t > 0.0 {
                    self.g.dc.DrawRoundedRectangle(&rr(x, y, w, h, r), &br, t as f32, None);
                } else {
                    self.g.dc.FillRoundedRectangle(&rr(x, y, w, h, r), &br);
                }
            }
        }
    }
    /// A box whose colour changes from one side to the other.
    pub fn sweep(&self, x: f64, y: f64, w: f64, h: f64, stops: &[(f64, Col)]) {
        if let Some(br) = self.across((x, 0.0), (x + w, 0.0), stops) {
            unsafe {
                self.g.dc.SetTransform(&self.top().n());
                self.g.dc.FillRectangle(&rf(x, y, w, h), &br);
            }
        }
    }
    /// A shape lit from a point: the colours change with the distance from it.
    pub fn shape_lit(&self, s: &Shape, centre: (f64, f64), radius: (f64, f64), stops: &[(f64, Col)]) {
        let o = *self.op.last().unwrap();
        unsafe {
            let st: Vec<_> = stops.iter().map(|s| D2D1_GRADIENT_STOP { position: s.0 as f32, color: s.1.a(o).stop() }).collect();
            let Ok(col) = ID2D1RenderTarget::CreateGradientStopCollection(&self.g.dc, &st, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return };
            let p = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                center: v2(centre.0, centre.1),
                gradientOriginOffset: v2(0.0, 0.0),
                radiusX: radius.0 as f32,
                radiusY: radius.1 as f32,
            };
            if let Ok(b) = self.g.dc.CreateRadialGradientBrush(&p, None, &col) {
                self.g.dc.SetTransform(&self.top().n());
                self.g.dc.FillGeometry(&s.geo, &b, None);
            }
        }
    }
    /// A shape, or its edge, whose colour changes from one height to another.
    pub fn shape_grad(&self, s: &Shape, y0: f64, y1: f64, t: f64, stops: &[(f64, Col)]) {
        if let Some(br) = self.across((0.0, y0), (0.0, y1), stops) {
            unsafe {
                self.g.dc.SetTransform(&self.top().n());
                if t > 0.0 {
                    self.g.dc.DrawGeometry(&s.geo, &br, t as f32, None);
                } else {
                    self.g.dc.FillGeometry(&s.geo, &br, None);
                }
            }
        }
    }
    pub fn slope(&self, x: f64, y: f64, w: f64, h: f64, a: Col, b: Col) {
        if let Some(br) = self.down(y, y + h, a, b) {
            unsafe {
                self.g.dc.SetTransform(&self.top().n());
                self.g.dc.FillRectangle(&rf(x, y, w, h), &br);
            }
        }
    }
    pub fn image(&self, b: &ID2D1Bitmap1, x: f64, y: f64, w: f64, h: f64, a: f64) {
        let o = (a * self.op.last().unwrap()) as f32;
        if o < 0.004 {
            return;
        }
        unsafe {
            self.g.dc.SetTransform(&self.top().n());
            let bm: &ID2D1Bitmap = b;
            ID2D1RenderTarget::DrawBitmap(&self.g.dc, bm, Some(&rf(x, y, w, h)), o, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
        }
    }
    /// A part of a picture (in its own pixels), put somewhere else.
    pub fn image_part(&self, b: &ID2D1Bitmap1, from: (f64, f64, f64, f64), to: (f64, f64, f64, f64), a: f64) {
        unsafe {
            self.g.dc.SetTransform(&self.top().n());
            let bm: &ID2D1Bitmap = b;
            let (f, t, o) = (rf(from.0, from.1, from.2, from.3), rf(to.0, to.1, to.2, to.3), (a * self.op.last().unwrap()) as f32);
            ID2D1RenderTarget::DrawBitmap(&self.g.dc, bm, Some(&t), o, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, Some(&f));
        }
    }
    /// A picture with rounded corners.
    pub fn image_round(&self, b: &ID2D1Bitmap1, x: f64, y: f64, w: f64, h: f64, r: f64, a: f64) {
        unsafe {
            let s = b.GetSize();
            let k = (w / s.width as f64).max(h / s.height as f64);
            let m = Mat::sc(k, k).then(Mat::mv(x + (w - s.width as f64 * k) / 2.0, y + (h - s.height as f64 * k) / 2.0));
            let p = D2D1_BRUSH_PROPERTIES { opacity: (a * self.op.last().unwrap()) as f32, transform: m.n() };
            let bm: &ID2D1Bitmap = b;
            if let Ok(br) = ID2D1RenderTarget::CreateBitmapBrush(&self.g.dc, bm, None, Some(&p)) {
                self.g.dc.SetTransform(&self.top().n());
                self.g.dc.FillRoundedRectangle(&rr(x, y, w, h, r), &br);
            }
        }
    }

    /// A word's outline, its left end on the baseline at the origin, 100 units big (push a transform first).
    pub fn shape(&self, s: &Shape, c: Col) {
        if !self.ink(c) {
            return;
        }
        unsafe {
            if let Some(d1) = &self.g.dc1 {
                // prepared for about this size: kept until the word grows or shrinks a good deal
                let k = self.top().scale().max(0.01);
                if let Some(f) = s.font {
                    self.g.used.borrow_mut().insert(f, (k, self.g.frame.get()));
                }
                let mut r = s.ready.borrow_mut();
                let fits = matches!(&*r, Some((q, _)) if k <= *q && k > *q * 0.22);
                if !fits {
                    let q = k * 1.4;
                    *r = d1.CreateFilledGeometryRealization(&s.geo, (0.2 / q) as f32).ok().map(|x| (q, x));
                }
                if let Some((_, x)) = &*r {
                    d1.DrawGeometryRealization(x, &self.g.brush);
                    return;
                }
            }
            self.g.dc.FillGeometry(&s.geo, &self.g.brush, None);
        }
    }
    pub fn shape_slope(&self, s: &Shape, a: Col, b: Col) {
        if let Some(br) = self.down(s.top, s.bottom, a, b) {
            unsafe {
                self.g.dc.SetTransform(&self.top().n());
                self.g.dc.FillGeometry(&s.geo, &br, None);
            }
        }
    }
    /// Filled with colour `a`, and a band of `b` across the middle of the way from one point to the other.
    pub fn shape_sheen(&self, s: &Shape, from: (f64, f64), to: (f64, f64), a: Col, b: Col) {
        let o = *self.op.last().unwrap();
        unsafe {
            let st = [
                D2D1_GRADIENT_STOP { position: 0.0, color: a.a(o).stop() },
                D2D1_GRADIENT_STOP { position: 0.5, color: b.a(o).stop() },
                D2D1_GRADIENT_STOP { position: 1.0, color: a.a(o).stop() },
            ];
            let Ok(col) = ID2D1RenderTarget::CreateGradientStopCollection(&self.g.dc, &st, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return };
            let p = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: v2(from.0, from.1), endPoint: v2(to.0, to.1) };
            if let Ok(br) = self.g.dc.CreateLinearGradientBrush(&p, None, &col) {
                self.g.dc.SetTransform(&self.top().n());
                self.g.dc.FillGeometry(&s.geo, &br, None);
            }
        }
    }
    /// Lines through points, with round joints.
    pub fn trail(&self, p: &[(f64, f64)], t: f64, c: Col) {
        if p.len() > 1 && c.a > 0.004 {
            if let Some(s) = self.g.outline_of(&[p.to_vec()], false) {
                self.stroke(&s, t, c);
            }
        }
    }
    /// A shape's outline drawn once, without keeping anything for the next time.
    pub fn stroke(&self, s: &Shape, t: f64, c: Col) {
        if self.ink(c) {
            unsafe {
                let p = D2D1_STROKE_STYLE_PROPERTIES {
                    lineJoin: D2D1_LINE_JOIN_ROUND,
                    startCap: D2D1_CAP_STYLE_ROUND,
                    endCap: D2D1_CAP_STYLE_ROUND,
                    ..Default::default()
                };
                let st = ID2D1Factory::CreateStrokeStyle(&self.g.f2, &p, None).ok();
                self.g.dc.DrawGeometry(&s.geo, &self.g.brush, t as f32, st.as_ref());
            }
        }
    }
    pub fn halo(&self, s: &Shape, t: f64, c: Col) {
        if !self.ink(c) {
            return;
        }
        unsafe {
            let p = D2D1_STROKE_STYLE_PROPERTIES {
                lineJoin: D2D1_LINE_JOIN_ROUND,
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                ..Default::default()
            };
            let st = ID2D1Factory::CreateStrokeStyle(&self.g.f2, &p, None).ok();
            if let Some(d1) = &self.g.dc1 {
                let k = self.top().scale().max(0.01);
                let mut r = s.edge.borrow_mut();
                r.retain(|(q, w, _)| (w - t).abs() >= 0.02 * t || (k <= *q && k > *q * 0.22));
                if !r.iter().any(|e| (e.1 - t).abs() < 0.02 * t) {
                    let q = k * 1.4;
                    if r.len() > 7 {
                        r.remove(0);
                    }
                    if let Ok(x) = d1.CreateStrokedGeometryRealization(&s.geo, (0.2 / q) as f32, t as f32, st.as_ref()) {
                        r.push((q, t, x));
                    }
                }
                if let Some((_, _, x)) = r.iter().find(|e| (e.1 - t).abs() < 0.02 * t) {
                    d1.DrawGeometryRealization(x, &self.g.brush);
                    return;
                }
            }
            self.g.dc.DrawGeometry(&s.geo, &self.g.brush, t as f32, st.as_ref());
        }
    }
    /// Squares of one size and colour, many at once.
    pub fn specks(&self, at: &[(f32, f32, f32)], c: Col) {
        if at.is_empty() || !self.ink(c) {
            return;
        }
        unsafe {
            self.g.dc.SetAntialiasMode(D2D1_ANTIALIAS_MODE_ALIASED);
            for (x, y, s) in at {
                self.g.dc.FillRectangle(&D2D_RECT_F { left: *x, top: *y, right: x + s, bottom: y + s }, &self.g.brush);
            }
            self.g.dc.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }
    }
    pub fn inside(&self, s: &Shape, x: f64, y: f64) -> bool {
        unsafe { s.geo.FillContainsPoint(v2(x, y), None, 1.0).map(|b| b.as_bool()).unwrap_or(false) }
    }

    /// An emoji by its middle; at size 1 it is 100 units tall.
    pub fn emoji(&mut self, e: &str, x: f64, y: f64, size: f64, op: f64, rot: f64) {
        if op < 0.01 || size < 0.002 {
            return;
        }
        if let Some(b) = self.g.emoji(e) {
            self.push(Mat::rot(rot).then(Mat::mv(x, y)));
            self.image(&b, -50.0 * size, -50.0 * size, 100.0 * size, 100.0 * size, op);
            self.pop();
        }
    }
    /// A label with its top left corner at (x, y).
    pub fn label(&self, l: &Label, x: f64, y: f64, c: Col) {
        if self.ink(c) {
            unsafe { self.g.dc.DrawTextLayout(v2(x, y), &l.l, &self.g.brush, D2D1_DRAW_TEXT_OPTIONS_CLIP) };
        }
    }
    /// Text with its left end on the baseline at (x, y).
    pub fn text(&mut self, f: Font, s: &str, x: f64, y: f64, size: f64, c: Col) -> f64 {
        let sh = self.g.shape(f, s);
        self.push(Mat::new(size / 100.0, 0.0, 0.0, size / 100.0, x, y));
        self.shape(&sh, c);
        self.pop();
        sh.w * size / 100.0
    }
    /// The same, centred on x.
    pub fn text_mid(&mut self, f: Font, s: &str, x: f64, y: f64, size: f64, c: Col) {
        let w = self.g.shape(f, s).w * size / 100.0;
        self.text(f, s, x - w / 2.0, y, size, c);
    }

    /// One word of a lyric: placed by its middle, stretched, slanted and turned about it, on a rounded plate if there is one.
    pub fn word(&mut self, f: Font, s: &str, x: f64, y: f64, sx: f64, sy: f64, rot: f64, skew: f64, op: f64, c: Col, plate: Option<Col>) {
        if op <= 0.004 || sx <= 0.001 || sy <= 0.001 {
            return;
        }
        self.word_m(f, s, Mat::sc(sx, sy).then(Mat::skew_x(skew)).then(Mat::rot(rot)).then(Mat::mv(x, y)), op, c, plate);
    }
    pub fn word_m(&mut self, f: Font, s: &str, m: Mat, op: f64, c: Col, plate: Option<Col>) {
        let sh = self.g.shape(f, s);
        if self.marks.is_some() {
            let q = (s.to_string(), m.then(self.top()).then(self.m[0].inv()), sh.w, op * self.op.last().unwrap());
            self.marks.as_mut().unwrap().push(q);
        }
        self.fade(op);
        self.push(m);
        if let Some(p) = plate {
            self.rrect(-sh.w / 2.0 - 14.0, -50.0, sh.w + 28.0, 100.0, 10.0, p);
        }
        self.push(Mat::mv(-sh.w / 2.0, sh.drop));
        self.shape(&sh, c);
        self.pop();
        self.pop();
        self.unfade();
    }
}

fn v2(x: f64, y: f64) -> Vector2 {
    Vector2 { X: x as f32, Y: y as f32 }
}
fn rf(x: f64, y: f64, w: f64, h: f64) -> D2D_RECT_F {
    D2D_RECT_F { left: x as f32, top: y as f32, right: (x + w) as f32, bottom: (y + h) as f32 }
}
fn rr(x: f64, y: f64, w: f64, h: f64, r: f64) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT { rect: rf(x, y, w, h), radiusX: r as f32, radiusY: r as f32 }
}
fn el(x: f64, y: f64, rx: f64, ry: f64) -> D2D1_ELLIPSE {
    D2D1_ELLIPSE { point: v2(x, y), radiusX: rx as f32, radiusY: ry as f32 }
}
