//! Generated wallpapers. `assets/wall.hlsl` draws them on the graphics card, still or moving. Same seed, same picture.
use crate::sys::media::Pixels;
use std::{collections::HashMap, sync::Mutex};
use windows::Win32::{Foundation::*, Graphics::{Direct3D::*, Direct3D11::*, Dxgi::Common::*}};

/// Colour of the light, and whether the ground is white instead of black
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Inks { pub light: u32, pub white: bool }
/// Without any colour, whatever the theme
pub fn inks(dark: bool) -> Inks { Inks { light: 0xFFFFFF, white: !dark } }

/// Id, name, compiled shader, and for the animation: part of the screen's pixels, frames per second
pub struct Kind { pub id: &'static str, pub name: &'static str, code: &'static [u8], /** Landscapes: draws the part that stays, and the part that moves */ baked: Option<[&'static [u8]; 2]>, pub part: f32, pub fps: u32 }
macro_rules! code { ($a:literal $id:literal) => { include_bytes!(concat!(env!("OUT_DIR"), "/ps_", $a, $id, ".cso")) } }
macro_rules! kinds {
    (@ $id:literal baked) => { Some([code!("bake_" $id), code!("mix_" $id)]) };
    (@ $id:literal live) => { None };
    ($($id:literal $name:literal $how:ident $part:literal $fps:literal),* $(,)?) => { pub const KINDS: &[Kind] = &[$(Kind { id: $id, name: $name, code: code!("" $id), baked: kinds!(@ $id $how), part: $part, fps: $fps }),*]; }
}
kinds! {
    "hole" "Black hole" live 0.5 24, "planet" "Planet" live 0.5 15, "saturn" "Rings" live 1.0 15, "moon" "Moon" live 0.5 6, "chrome" "Liquid metal" live 0.5 30, "silk" "Silk" live 0.75 24,
    "peaks" "Mountains" baked 1.0 20, "dunes" "Dunes" baked 1.0 20, "smoke" "Smoke" live 0.5 24, "waves" "Particles" live 0.6 20, "lines" "Ridges" live 0.66 12,
}
const VERTEX: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/vs.cso"));
const STILL: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/ps_still.cso"));

/// Layout of the constant buffer in the shader
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Say { pub size: [f32; 2], pub at: [f32; 2], pub time: f32, pub seed: f32, pub white: f32, pub aa: f32, pub ink: [f32; 3], pub fine: f32 }
impl Say {
    pub fn new(w: u32, h: u32, seed: u32, i: Inks) -> Say { let c = |n: u32| ((i.light >> n & 255) as f32 / 255.0).max(0.02); Say { size: [w as f32, h as f32], seed: (seed % 997) as f32 + 0.37, white: i.white as u32 as f32, aa: 1.0, ink: [c(16), c(8), c(0)], ..Default::default() } }
}

pub struct Gpu { pub device: ID3D11Device, pub on: ID3D11DeviceContext, vertex: ID3D11VertexShader, say: ID3D11Buffer, sampler: ID3D11SamplerState, motifs: HashMap<(usize, Stage), ID3D11PixelShader> }
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Stage { Whole, Stays, Moves }
/// Costly pictures are drawn in tiles, because Windows resets a graphics card that is busy for two seconds
const TILE: u32 = 256;
/// The picture that moves, instead of one of `KINDS`
pub const PHOTO: usize = usize::MAX;
impl Gpu {
    /// Falls back to the software renderer of Windows
    pub fn new() -> windows::core::Result<Gpu> {
        let mut last = Err(E_FAIL.into());
        for kind in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] { last = Self::with(kind); if last.is_ok() { break; } }
        last
    }
    fn with(kind: D3D_DRIVER_TYPE) -> windows::core::Result<Gpu> {
        unsafe {
            let (mut d, mut c) = (None, None);
            D3D11CreateDevice(None, kind, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, Some(&[D3D_FEATURE_LEVEL_11_0]), D3D11_SDK_VERSION, Some(&mut d), None, Some(&mut c))?;
            let (device, on) = (d.ok_or(E_FAIL)?, c.ok_or(E_FAIL)?);
            let (mut vertex, mut say, mut sampler) = (None, None, None);
            device.CreateVertexShader(VERTEX, None, Some(&mut vertex))?;
            device.CreateBuffer(&D3D11_BUFFER_DESC { ByteWidth: size_of::<Say>() as u32, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() }, None, Some(&mut say))?;
            device.CreateSamplerState(&D3D11_SAMPLER_DESC { Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR, AddressU: D3D11_TEXTURE_ADDRESS_CLAMP, AddressV: D3D11_TEXTURE_ADDRESS_CLAMP, AddressW: D3D11_TEXTURE_ADDRESS_CLAMP, ComparisonFunc: D3D11_COMPARISON_NEVER, MaxLOD: f32::MAX, ..Default::default() }, Some(&mut sampler))?;
            Ok(Gpu { device, on, vertex: vertex.ok_or(E_FAIL)?, say: say.ok_or(E_FAIL)?, sampler: sampler.ok_or(E_FAIL)?, motifs: HashMap::new() })
        }
    }
    /// Draws into a target of `w` x `h` pixels
    pub fn draw(&mut self, kind: usize, target: &ID3D11RenderTargetView, (w, h): (u32, u32), say: &Say, photo: Option<&ID3D11ShaderResourceView>) -> windows::core::Result<()> {
        self.pass((kind, if photo.is_some() && kind != PHOTO { Stage::Moves } else { Stage::Whole }), target, (0, 0, w, h), say, photo)
    }
    fn pass(&mut self, what: (usize, Stage), target: &ID3D11RenderTargetView, (x, y, w, h): (u32, u32, u32, u32), say: &Say, photo: Option<&ID3D11ShaderResourceView>) -> windows::core::Result<()> {
        unsafe {
            if !self.motifs.contains_key(&what) { let mut p = None; self.device.CreatePixelShader(&code(what), None, Some(&mut p))?; self.motifs.insert(what, p.ok_or(E_FAIL)?); }
            let c = &self.on;
            c.UpdateSubresource(&self.say, 0, None, say as *const Say as _, 0, 0);
            c.OMSetRenderTargets(Some(&[Some(target.clone())]), None);
            c.RSSetViewports(Some(&[D3D11_VIEWPORT { TopLeftX: x as f32, TopLeftY: y as f32, Width: w as f32, Height: h as f32, MaxDepth: 1.0, ..Default::default() }]));
            c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            c.VSSetShader(&self.vertex, None);
            c.PSSetShader(&self.motifs[&what], None);
            c.PSSetConstantBuffers(0, Some(&[Some(self.say.clone())]));
            c.PSSetShaderResources(0, Some(&[photo.cloned()]));
            c.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            c.Draw(3, 0);
            Ok(())
        }
    }
    /// The part of a landscape that stays the same in every frame. `None`: this kind has none.
    pub fn bake(&mut self, kind: usize, (w, h): (u32, u32), say: &Say) -> windows::core::Result<Option<ID3D11ShaderResourceView>> {
        if KINDS.get(kind).is_none_or(|k| k.baked.is_none()) { return Ok(None); }
        unsafe {
            let (mut t, mut r, mut v) = (None, None, None);
            self.device.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Format: DXGI_FORMAT_R16G16B16A16_FLOAT, ..texture(w, h, D3D11_USAGE_DEFAULT, (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32, 0) }, None, Some(&mut t))?;
            let t = t.ok_or(E_FAIL)?;
            self.device.CreateRenderTargetView(&t, None, Some(&mut r))?;
            self.device.CreateShaderResourceView(&t, None, Some(&mut v))?;
            let r = r.ok_or(E_FAIL)?;
            let say = Say { fine: 1.0, aa: 2.0, ..*say };
            for y in (0..h).step_by(TILE as usize) { for x in (0..w).step_by(TILE as usize) { self.pass((kind, Stage::Stays), &r, (x, y, TILE.min(w - x), TILE.min(h - y)), &say, None)?; self.on.Flush(); } }
            self.on.OMSetRenderTargets(None, None);
            Ok(v)
        }
    }
    pub fn picture(&self, p: &Pixels) -> windows::core::Result<ID3D11ShaderResourceView> {
        unsafe {
            let (mut t, mut v) = (None, None);
            let data = D3D11_SUBRESOURCE_DATA { pSysMem: p.data.as_ptr() as _, SysMemPitch: p.w * 4, SysMemSlicePitch: 0 };
            self.device.CreateTexture2D(&texture(p.w, p.h, D3D11_USAGE_IMMUTABLE, D3D11_BIND_SHADER_RESOURCE.0 as u32, 0), Some(&data), Some(&mut t))?;
            self.device.CreateShaderResourceView(&t.ok_or(E_FAIL)?, None, Some(&mut v))?;
            v.ok_or(E_FAIL.into())
        }
    }
    fn still(&mut self, kind: usize, w: u32, h: u32, mut say: Say) -> windows::core::Result<Pixels> {
        let mut data = vec![0u8; w as usize * h as usize * 4];
        unsafe {
            let (mut t, mut r, mut v) = (None, None, None);
            self.device.CreateTexture2D(&texture(TILE, TILE, D3D11_USAGE_DEFAULT, D3D11_BIND_RENDER_TARGET.0 as u32, 0), None, Some(&mut t))?;
            self.device.CreateTexture2D(&texture(TILE, TILE, D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0 as u32), None, Some(&mut r))?;
            let (t, r) = (t.ok_or(E_FAIL)?, r.ok_or(E_FAIL)?);
            self.device.CreateRenderTargetView(&t, None, Some(&mut v))?;
            let v = v.ok_or(E_FAIL)?;
            for y in (0..h).step_by(TILE as usize) { for x in (0..w).step_by(TILE as usize) {
                say.at = [x as f32, y as f32];
                self.draw(kind, &v, (TILE, TILE), &say, None)?;
                self.on.CopyResource(&r, &t);
                let mut m = D3D11_MAPPED_SUBRESOURCE::default();
                self.on.Map(&r, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
                let wide = TILE.min(w - x) as usize * 4;
                for row in 0..TILE.min(h - y) { let from = std::slice::from_raw_parts((m.pData as *const u8).add((row * m.RowPitch) as usize), wide); let at = ((y + row) as usize * w as usize + x as usize) * 4; data[at..at + wide].copy_from_slice(from); }
                self.on.Unmap(&r, 0);
            } }
        }
        Ok(Pixels { w, h, data })
    }
}
/// Milliseconds per frame, measured by the graphics card itself
#[cfg(test)]
pub fn cost(g: &mut Gpu, kind: usize, (w, h): (u32, u32), say: &Say) -> f32 {
    unsafe {
        let (mut t, mut v) = (None, None);
        g.device.CreateTexture2D(&texture(w, h, D3D11_USAGE_DEFAULT, D3D11_BIND_RENDER_TARGET.0 as u32, 0), None, Some(&mut t)).unwrap();
        g.device.CreateRenderTargetView(&t.unwrap(), None, Some(&mut v)).unwrap();
        let v = v.unwrap();
        let photo = g.bake(kind, (w, h), say).unwrap();
        let ask = |q| { let mut x = None; g.device.CreateQuery(&D3D11_QUERY_DESC { Query: q, MiscFlags: 0 }, Some(&mut x)).unwrap(); x.unwrap() };
        let (all, a, b) = (ask(D3D11_QUERY_TIMESTAMP_DISJOINT), ask(D3D11_QUERY_TIMESTAMP), ask(D3D11_QUERY_TIMESTAMP));
        g.draw(kind, &v, (w, h), say, photo.as_ref()).unwrap();
        g.on.Begin(&all); g.on.End(&a);
        for n in 0..8 { g.draw(kind, &v, (w, h), &Say { time: n as f32, ..*say }, photo.as_ref()).unwrap(); }
        g.on.End(&b); g.on.End(&all); g.on.Flush();
        let (mut d, mut x, mut y) = (D3D11_QUERY_DATA_TIMESTAMP_DISJOINT::default(), 0u64, 0u64);
        while g.on.GetData(&all, Some(&mut d as *mut _ as _), size_of_val(&d) as u32, 0).is_err() || d.Frequency == 0 { std::thread::yield_now(); }
        while y == 0 { let _ = g.on.GetData(&a, Some(&mut x as *mut _ as _), 8, 0); let _ = g.on.GetData(&b, Some(&mut y as *mut _ as _), 8, 0); }
        (y - x) as f32 / d.Frequency as f32 * 1000.0 / 8.0
    }
}
fn code((kind, stage): (usize, Stage)) -> std::borrow::Cow<'static, [u8]> {
    let (id, code) = match KINDS.get(kind) { None => ("still", STILL), Some(k) => (k.id, match (stage, k.baked) { (Stage::Stays, Some(b)) => b[0], (Stage::Moves, Some(b)) => b[1], _ => k.code }) };
    // For trying out changes without a build
    #[cfg(test)]
    if let Some(b) = std::env::var_os("AB_SHADERS").and_then(|d| std::fs::read(std::path::Path::new(&d).join(format!("ps_{}{id}.cso", match stage { Stage::Whole => "", Stage::Stays => "bake_", Stage::Moves => "mix_" }))).ok()) { return b.into(); }
    let _ = id;
    code.into()
}
fn texture(w: u32, h: u32, usage: D3D11_USAGE, bind: u32, cpu: u32) -> D3D11_TEXTURE2D_DESC { D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: usage, BindFlags: bind, CPUAccessFlags: cpu, MiscFlags: 0 } }

static GPU: Mutex<Option<Gpu>> = Mutex::new(None);
/// Frees the graphics memory until the next picture
pub fn rest() { if let Ok(mut g) = GPU.lock() { *g = None; } }
/// `kind`: one of `KINDS`, unknown ones become the first
pub fn paint(kind: &str, w: u32, h: u32, seed: u32, i: Inks) -> Pixels {
    let (kind, w, h) = (KINDS.iter().position(|k| k.id == kind).unwrap_or(0), w.max(1), h.max(1));
    let plain = |e: &str| { crate::log(&format!("painting: {e}")); Pixels { w, h, data: [if i.white { 255 } else { 0 }, if i.white { 255 } else { 0 }, if i.white { 255 } else { 0 }, 255].repeat(w as usize * h as usize) } };
    let mut g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    if g.is_none() { *g = Gpu::new().ok(); }
    let Some(gpu) = g.as_mut() else { return plain("no Direct3D") };
    let say = Say { aa: if h < 500 { 3.0 } else { 2.0 }, fine: 1.0, ..Say::new(w, h, seed, i) };
    match gpu.still(kind, w, h, say) { Ok(p) => p, Err(e) => { *g = None; plain(&e.message()) } }
}

/// Sequence of random numbers, -1 to 1
pub struct Dust { n: i32, seed: u32 }
impl Dust {
    pub fn new(seed: u32) -> Dust { Dust { n: 0, seed } }
    pub fn next(&mut self) -> f32 {
        self.n += 1;
        let mut h = (self.n as u32).wrapping_mul(0x9E37_79B1) ^ 0x85EB_CA77 ^ self.seed.wrapping_mul(0xC2B2_AE3D);
        h = (h ^ h >> 15).wrapping_mul(0x2C1B_3C6D);
        h = (h ^ h >> 12).wrapping_mul(0x297A_2D39);
        (h ^ h >> 15) as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

#[cfg(test)]
pub const BLACK: Inks = Inks { light: 0xFFFFFF, white: false };
#[cfg(test)]
pub const WHITE: Inks = Inks { light: 0xFFFFFF, white: true };

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_kind_is_its_own_and_always_the_same() {
        let all: Vec<Vec<u8>> = KINDS.iter().map(|k| paint(k.id, 160, 90, 3, BLACK).data).collect();
        for (n, a) in all.iter().enumerate() {
            assert!(a.chunks_exact(4).all(|p| p[3] == 255));
            assert!(all[..n].iter().all(|b| a != b), "{} looks like another one", KINDS[n].id);
            assert_eq!(*a, paint(KINDS[n].id, 160, 90, 3, BLACK).data);
            assert_ne!(*a, paint(KINDS[n].id, 160, 90, 4, BLACK).data, "{}: another number, another picture", KINDS[n].id);
        }
        for (w, h) in [(1, 1), (3, 700), (700, 3), (257, 255)] { for k in KINDS { assert_eq!(paint(k.id, w, h, 1, WHITE).data.len(), (w * h * 4) as usize); } }
    }
    /// Black is black and white is white, without any tint
    #[test]
    fn grounds_are_pure() {
        for k in KINDS { for seed in 1..5 { for i in [BLACK, WHITE] {
            let p = paint(k.id, 480, 270, seed, i).data;
            assert!(p.chunks_exact(4).all(|c| c[0].abs_diff(c[1]) < 2 && c[1].abs_diff(c[2]) < 2), "{} {seed} has a tint", k.id);
            let want = if i.white { 255u8 } else { 0 };
            let far = p.chunks_exact(4).map(|c| c[1].abs_diff(want) as f32).sum::<f32>() / (480.0 * 270.0);
            let pure = p.chunks_exact(4).filter(|c| c[1].abs_diff(want) < 14).count() as f32 / (480.0 * 270.0);
            assert!((1.0..85.0).contains(&far) && pure > 0.12, "{} {seed} {}: {far:.0} away from the ground, {:.0} % of it pure", k.id, if i.white { "white" } else { "black" }, pure * 100.0);
        } } }
    }
    /// AB_PICTURES: where to. AB_KIND: only one. AB_SEEDS: how many of each.
    #[test]
    #[ignore = "only draws, for a look"]
    fn walls() {
        use crate::ui::draw::*;
        let n: u32 = std::env::var("AB_SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(2);
        let only = std::env::var("AB_KIND").unwrap_or_default();
        let kinds: Vec<&Kind> = KINDS.iter().filter(|k| only.is_empty() || only.split(',').any(|o| o == k.id)).collect();
        let (w, h) = (640u32, 360u32);
        let mut s = Surface::default();
        s.size((w * (n + 1)) as i32, (h * kinds.len() as u32) as i32);
        let l: Vec<Image> = kinds.iter().flat_map(|k| (0..=n).map(|i| { let p = paint(k.id, w, h, i * 7 + 3, if i == n { WHITE } else { BLACK }); Image::new(p.w, p.h, p.data) })).collect();
        s.draw(1.0, |c| for (i, p) in l.iter().enumerate() { c.image(p, rect((i as u32 % (n + 1) * w) as f32, (i as u32 / (n + 1) * h) as f32, w as f32, h as f32), 0.0, 1.0); });
        s.save("walls.bmp");
        for k in kinds { let t = std::time::Instant::now(); paint(k.id, 1920, 1080, 1, BLACK); println!("{}: {:?}", k.id, t.elapsed()); }
    }
}
