//! Desktop Duplication -> D3D11 video processor -> hardware H.264 MFT.
//! All COM objects are created, used and released on the capture thread.
use crate::config::Settings;
use std::{
    mem::ManuallyDrop,
    ptr, slice, thread,
    time::{Duration, Instant},
};
use windows::{
    core::{Error, Interface, Result, VARIANT},
    Win32::{
        Foundation::{E_ACCESSDENIED, E_FAIL, HMODULE, RECT},
        Graphics::{
            Direct3D::*,
            Direct3D11::*,
            Dxgi::{Common::*, *},
        },
        Media::MediaFoundation::*,
        System::Com::*,
    },
};

fn error(msg: &str) -> Error {
    Error::new(E_FAIL, msg)
}

#[derive(Debug, Clone)]
pub struct Screen {
    pub name: String,
    pub index: u32,
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
    pub vendor: u32,
}
impl Screen {
    pub fn label(&self) -> String {
        format!(
            "{} {} · {} × {}",
            crate::lang::tr("Ecranul"),
            self.name.trim_start_matches(r"\\.\DISPLAY"),
            self.width,
            self.height
        )
    }
    pub fn encoder(&self) -> &'static str {
        match self.vendor {
            0x1002 => "AMD AMF",
            0x10de => "NVIDIA NVENC",
            0x8086 => "Intel Quick Sync",
            _ => "CPU (x264)",
        }
    }
    pub fn size(&self, s: &Settings) -> (u32, u32) {
        let h = if s.height > 0 {
            self.height.min(s.height)
        } else {
            self.height
        } & !1;
        let w = ((self.width * h + self.height) / (2 * self.height)) * 2;
        (w, h)
    }
}
pub fn screens() -> Result<Vec<Screen>> {
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
        let adapter = factory.EnumAdapters1(0)?;
        let vendor = adapter.GetDesc1()?.VendorId;
        let mut list = Vec::new();
        for i in 0..16 {
            let Ok(out) = adapter.EnumOutputs(i) else {
                break;
            };
            let d = out.GetDesc()?;
            if !d.AttachedToDesktop.as_bool() {
                continue;
            }
            let name = String::from_utf16_lossy(&d.DeviceName)
                .trim_end_matches('\0')
                .to_string();
            let r = d.DesktopCoordinates;
            list.push(Screen {
                name,
                index: i,
                x: r.left,
                y: r.top,
                width: (r.right - r.left) as u32,
                height: (r.bottom - r.top) as u32,
                vendor,
            });
        }
        list.sort_by_key(|d| d.x != 0 || d.y != 0);
        Ok(list)
    }
}

pub struct Apartment;
impl Apartment {
    pub fn new() -> Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            if let Err(e) = MFStartup(MF_VERSION, MFSTARTUP_LITE) {
                CoUninitialize();
                return Err(e);
            }
        }
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe {
            let _ = MFShutdown();
            CoUninitialize()
        }
    }
}

struct Activation(IMFActivate);
impl Drop for Activation {
    fn drop(&mut self) {
        unsafe {
            let _ = self.0.ShutdownObject();
        }
    }
}
struct Encoder {
    transform: IMFTransform,
    events: IMFMediaEventGenerator,
    codec: Option<ICodecAPI>,
    _manager: IMFDXGIDeviceManager,
    _activation: Activation,
    request: u32,
    sent: u64,
    received: u64,
    fps: u32,
    output_size: u32,
    origin: i64,
}
fn pair(a: u32, b: u32) -> u64 {
    (a as u64) << 32 | b as u64
}

impl Encoder {
    unsafe fn new(device: &ID3D11Device, w: u32, h: u32, s: &Settings) -> Result<Self> {
        let mut list = ptr::null_mut();
        let mut count = 0;
        let input = MFT_REGISTER_TYPE_INFO {
            guidMajorType: MFMediaType_Video,
            guidSubtype: MFVideoFormat_NV12,
        };
        let output = MFT_REGISTER_TYPE_INFO {
            guidMajorType: MFMediaType_Video,
            guidSubtype: MFVideoFormat_H264,
        };
        MFTEnumEx(
            MFT_CATEGORY_VIDEO_ENCODER,
            MFT_ENUM_FLAG_HARDWARE | MFT_ENUM_FLAG_SORTANDFILTER,
            Some(&input),
            Some(&output),
            &mut list,
            &mut count,
        )?;
        if count == 0 || list.is_null() {
            return Err(error("Nu există un codificator video hardware."));
        }
        let entries = slice::from_raw_parts_mut(list, count as usize);
        let first = entries[0].take();
        for x in entries {
            x.take();
        }
        CoTaskMemFree(Some(list.cast()));
        let activation = Activation(first.ok_or_else(|| error("MFT inactiv"))?);
        let transform: IMFTransform = activation.0.ActivateObject()?;
        let attrs = transform.GetAttributes()?;
        attrs.SetUINT32(&MF_TRANSFORM_ASYNC_UNLOCK, 1)?;
        if attrs.GetUINT32(&MF_SA_D3D11_AWARE).unwrap_or(0) == 0 {
            return Err(error("Codificatorul nu acceptă D3D11."));
        }
        let _ = attrs.SetUINT32(&MF_LOW_LATENCY, 1);
        let mut token = 0;
        let mut manager = None;
        MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
        let manager = manager.unwrap();
        manager.ResetDevice(device, token)?;
        transform.ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, manager.as_raw() as usize)?;
        let codec = transform.cast::<ICodecAPI>().ok();
        if let Some(c) = &codec {
            let _ = c.SetValue(&CODECAPI_AVLowLatencyMode, &VARIANT::from(true));
            let _ = c.SetValue(&CODECAPI_AVEncMPVDefaultBPictureCount, &VARIANT::from(0u32));
            let _ = c.SetValue(&CODECAPI_AVEncMPVGOPSize, &VARIANT::from(s.fps));
            // Avoid paying for a constant stream of filler on menus and static screens.
            let _ = c.SetValue(
                &CODECAPI_AVEncCommonRateControlMode,
                &VARIANT::from(eAVEncCommonRateControlMode_PeakConstrainedVBR.0 as u32),
            );
            let _ = c.SetValue(
                &CODECAPI_AVEncCommonMaxBitRate,
                &VARIANT::from(s.mbps * 1_250_000),
            );
            let _ = c.SetValue(
                &CODECAPI_AVEncCommonMeanBitRate,
                &VARIANT::from(s.mbps * 1_000_000),
            );
            let _ = c.SetValue(&CODECAPI_AVEncCommonQualityVsSpeed, &VARIANT::from(20u32));
        }
        for (out, format) in [(true, MFVideoFormat_H264), (false, MFVideoFormat_NV12)] {
            let ty = MFCreateMediaType()?;
            ty.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            ty.SetGUID(&MF_MT_SUBTYPE, &format)?;
            ty.SetUINT64(&MF_MT_FRAME_SIZE, pair(w, h))?;
            ty.SetUINT64(&MF_MT_FRAME_RATE, pair(s.fps, 1))?;
            ty.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pair(1, 1))?;
            ty.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
            if out {
                ty.SetUINT32(&MF_MT_AVG_BITRATE, s.mbps * 1_000_000)?;
                ty.SetUINT32(&MF_MT_MPEG2_PROFILE, 100)?;
                transform.SetOutputType(0, &ty, 0)?;
            } else {
                transform.SetInputType(0, &ty, 0)?;
            }
        }
        let info = transform.GetOutputStreamInfo(0)?;
        let output_size = if info.dwFlags & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 as u32 == 0 {
            info.cbSize.max(w * h)
        } else {
            0
        };
        let events = transform.cast()?;
        transform.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
        transform.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;
        Ok(Self {
            transform,
            events,
            codec,
            _manager: manager,
            _activation: activation,
            request: 0,
            sent: 0,
            received: 0,
            fps: s.fps,
            output_size,
            origin: 0,
        })
    }
    unsafe fn submit(&mut self, texture: &ID3D11Texture2D) -> Result<()> {
        let buffer = MFCreateDXGISurfaceBuffer(&ID3D11Texture2D::IID, texture, 0, false)?;
        let sample = MFCreateSample()?;
        sample.AddBuffer(&buffer)?;
        let ts = |n: u64| (10_000_000 * n / self.fps as u64) as i64;
        sample.SetSampleTime(ts(self.sent))?;
        sample.SetSampleDuration(ts(self.sent + 1) - ts(self.sent))?;
        if self.sent % self.fps as u64 == 0 {
            if let Some(codec) = &self.codec {
                let _ = codec.SetValue(&CODECAPI_AVEncVideoForceKeyFrame, &VARIANT::from(1u32));
            }
        }
        if self.sent == 0 {
            self.origin = crate::audio::clock();
        }
        self.transform.ProcessInput(0, &sample, 0)?;
        self.request -= 1;
        self.sent += 1;
        Ok(())
    }
    unsafe fn drain(&mut self, output: &mut impl FnMut(&[u8], i64) -> Result<()>) -> Result<()> {
        loop {
            let event = match self.events.GetEvent(MF_EVENT_FLAG_NO_WAIT) {
                Ok(event) => event,
                Err(e) if e.code() == MF_E_NO_EVENTS_AVAILABLE => break,
                Err(e) => return Err(e),
            };
            event.GetStatus()?.ok()?;
            let kind = event.GetType()? as i32;
            if kind == METransformNeedInput.0 {
                self.request += 1;
            }
            if kind != METransformHaveOutput.0 {
                continue;
            }
            let mut result = MFT_OUTPUT_DATA_BUFFER::default();
            if self.output_size > 0 {
                let sample = MFCreateSample()?;
                sample.AddBuffer(&MFCreateMemoryBuffer(self.output_size)?)?;
                result.pSample = ManuallyDrop::new(Some(sample));
            }
            let r = self
                .transform
                .ProcessOutput(0, slice::from_mut(&mut result), &mut 0);
            ManuallyDrop::drop(&mut result.pEvents);
            let sample = ManuallyDrop::take(&mut result.pSample);
            r?;
            let sample = sample.ok_or_else(|| error("MFT nu a returnat un cadru."))?;
            let buffer = sample.ConvertToContiguousBuffer()?;
            let mut addr = ptr::null_mut();
            let mut len = 0;
            buffer.Lock(&mut addr, None, Some(&mut len))?;
            let r = if len > 0 && !addr.is_null() {
                output(slice::from_raw_parts(addr, len as usize), self.origin)
            } else {
                Err(error("Cadru H.264 gol."))
            };
            buffer.Unlock()?;
            r?;
            self.received += 1;
        }
        Ok(())
    }
}
impl Drop for Encoder {
    fn drop(&mut self) {
        unsafe {
            let _ = self.transform.ProcessMessage(MFT_MESSAGE_COMMAND_FLUSH, 0);
            let _ = self
                .transform
                .ProcessMessage(MFT_MESSAGE_NOTIFY_END_STREAMING, 0);
        }
    }
}

struct Slot {
    texture: ID3D11Texture2D,
    view: ID3D11VideoProcessorOutputView,
}
struct Cursor {
    tex: ID3D11Texture2D,
    view: ID3D11VideoProcessorInputView,
    shape: Vec<u8>,
    pos: DXGI_OUTDUPL_POINTER_POSITION,
    w: i32,
    h: i32,
}
impl Cursor {
    const SIZE: u32 = 256;
    unsafe fn new(
        device: &ID3D11Device,
        video: &ID3D11VideoDevice,
        en: &ID3D11VideoProcessorEnumerator,
    ) -> Result<Self> {
        let tex = texture(
            device,
            Self::SIZE,
            Self::SIZE,
            DXGI_FORMAT_B8G8R8A8_UNORM,
            0,
        )?;
        let mut view = None;
        video.CreateVideoProcessorInputView(
            &tex,
            en,
            &D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC {
                ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D,
                ..Default::default()
            },
            Some(&mut view),
        )?;
        Ok(Self {
            tex,
            view: view.unwrap(),
            shape: vec![],
            pos: Default::default(),
            w: 0,
            h: 0,
        })
    }
    unsafe fn update(
        &mut self,
        dup: &IDXGIOutputDuplication,
        ctx: &ID3D11DeviceContext,
        info: &DXGI_OUTDUPL_FRAME_INFO,
    ) -> Result<()> {
        if info.LastMouseUpdateTime != 0 {
            self.pos = info.PointerPosition;
        }
        if info.PointerShapeBufferSize == 0 {
            return Ok(());
        }
        self.shape.resize(info.PointerShapeBufferSize as usize, 0);
        let mut desc = DXGI_OUTDUPL_POINTER_SHAPE_INFO::default();
        dup.GetFramePointerShape(
            info.PointerShapeBufferSize,
            self.shape.as_mut_ptr().cast(),
            &mut 0,
            &mut desc,
        )?;
        let mono = desc.Type == DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MONOCHROME.0 as u32;
        let w = desc.Width.min(Self::SIZE) as usize;
        let h = (if mono { desc.Height / 2 } else { desc.Height }).min(Self::SIZE) as usize;
        let stride = desc.Pitch as usize;
        if w == 0 || h == 0 || desc.Height as usize * stride > self.shape.len() {
            self.w = 0;
            return Ok(());
        }
        let mut pixels = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let to = &mut pixels[4 * (y * w + x)..][..4];
                if mono {
                    let bit = 128 >> (x % 8);
                    let and = self.shape[y * stride + x / 8] & bit != 0;
                    let xor =
                        self.shape[(y + desc.Height as usize / 2) * stride + x / 8] & bit != 0;
                    if !and || xor {
                        to[3] = 255;
                        if xor {
                            to[..3].fill(255);
                        }
                    }
                } else {
                    to.copy_from_slice(&self.shape[y * stride + x * 4..][..4]);
                    if desc.Type == DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MASKED_COLOR.0 as u32 {
                        to[3] = if to[3] == 255 && to[..3] == [0, 0, 0] {
                            0
                        } else {
                            255
                        };
                    }
                }
            }
        }
        self.w = w as i32;
        self.h = h as i32;
        let area = D3D11_BOX {
            left: 0,
            top: 0,
            front: 0,
            right: w as u32,
            bottom: h as u32,
            back: 1,
        };
        ctx.UpdateSubresource(
            &self.tex,
            0,
            Some(&area),
            pixels.as_ptr().cast(),
            w as u32 * 4,
            0,
        );
        Ok(())
    }
    unsafe fn overlay(
        &self,
        screen: &Screen,
        size: (u32, u32),
        ctx: &ID3D11VideoContext,
        p: &ID3D11VideoProcessor,
    ) -> bool {
        if !self.pos.Visible.as_bool() || self.w == 0 {
            return false;
        }
        let (x, y) = (self.pos.Position.x, self.pos.Position.y);
        let (sw, sh) = (screen.width as i32, screen.height as i32);
        let src = RECT {
            left: 0.max(-x),
            top: 0.max(-y),
            right: self.w.min(sw - x),
            bottom: self.h.min(sh - y),
        };
        if src.right <= src.left || src.bottom <= src.top {
            return false;
        }
        let dst = RECT {
            left: (x + src.left) * size.0 as i32 / sw,
            top: (y + src.top) * size.1 as i32 / sh,
            right: (x + src.right) * size.0 as i32 / sw,
            bottom: (y + src.bottom) * size.1 as i32 / sh,
        };
        ctx.VideoProcessorSetStreamSourceRect(p, 1, true, Some(&src));
        ctx.VideoProcessorSetStreamDestRect(p, 1, true, Some(&dst));
        true
    }
}

struct Pace(windows_sys::Win32::Foundation::HANDLE);
impl Pace {
    fn new() -> Self {
        unsafe {
            Self(
                windows_sys::Win32::System::Threading::CreateWaitableTimerExW(
                    ptr::null(),
                    ptr::null(),
                    2,
                    0x1f0003,
                ),
            )
        }
    }
    fn wait(&self, d: Duration) {
        use windows_sys::Win32::System::Threading::*;
        unsafe {
            let ticks = -((d.as_nanos() / 100) as i64).max(1);
            if !self.0.is_null() && SetWaitableTimer(self.0, &ticks, 0, None, ptr::null(), 0) != 0 {
                WaitForSingleObject(self.0, 100);
            } else {
                thread::sleep(d);
            }
        }
    }
}
impl Drop for Pace {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                windows_sys::Win32::Foundation::CloseHandle(self.0);
            }
        }
    }
}
unsafe fn texture(
    device: &ID3D11Device,
    w: u32,
    h: u32,
    format: DXGI_FORMAT,
    flags: u32,
) -> Result<ID3D11Texture2D> {
    let mut tex = None;
    device.CreateTexture2D(
        &D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: 1,
            ArraySize: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
            MiscFlags: flags,
            ..Default::default()
        },
        None,
        Some(&mut tex),
    )?;
    Ok(tex.unwrap())
}

pub fn run(
    s: &Settings,
    screen: &Screen,
    stop: impl Fn() -> bool,
    output: impl FnMut(&[u8], i64) -> Result<()>,
) -> Result<()> {
    let source = Source::Desktop;
    #[cfg(test)]
    let source = if std::env::var_os("RECLIP_TEST_PATTERN").is_some() {
        Source::Bars
    } else {
        source
    };
    run_inner(s, screen, stop, output, source)
}
#[derive(PartialEq)]
pub(crate) enum Source {
    Desktop,
    #[cfg(test)]
    Bars,
    #[cfg(test)]
    Motion,
    #[cfg(test)]
    DesktopSwitch,
}

// A switch to the secure desktop invalidates only the duplication interface.
// Keep the encoder, GPU surfaces and media clock alive during that interval.
struct Desktop {
    dup: Option<IDXGIOutputDuplication>,
    acquired: bool,
    fresh: bool,
    retry: Instant,
    transient_since: Option<Instant>,
    #[cfg(test)]
    simulate: bool,
}

impl Desktop {
    unsafe fn acquire(
        &mut self,
        adapter: &IDXGIAdapter,
        device: &ID3D11Device,
        screen: &Screen,
        ctx: &ID3D11DeviceContext,
        source: &ID3D11Texture2D,
        cursor: &mut Option<Cursor>,
        sent: u64,
    ) -> Result<bool> {
        if self.dup.is_none() {
            if Instant::now() < self.retry {
                return Ok(false);
            }
            #[cfg(test)]
            if self.simulate && (90..330).contains(&sent) {
                return Err(E_ACCESSDENIED.into());
            }
            let target = adapter.EnumOutputs(screen.index)?.cast::<IDXGIOutput1>()?;
            let desc = target.GetDesc()?;
            let bounds = desc.DesktopCoordinates;
            if String::from_utf16_lossy(&desc.DeviceName).trim_end_matches('\0') != screen.name
                || !desc.AttachedToDesktop.as_bool()
                || (bounds.right - bounds.left) as u32 != screen.width
                || (bounds.bottom - bounds.top) as u32 != screen.height
            {
                return Err(error("Ecranul s-a schimbat."));
            }
            self.dup = Some(target.DuplicateOutput(device)?);
            self.fresh = true;
        }
        let dup = self.dup.as_ref().unwrap();
        if self.acquired {
            self.acquired = false;
            dup.ReleaseFrame()?;
        }
        #[cfg(test)]
        if self.simulate && (90..330).contains(&sent) {
            return Err(DXGI_ERROR_ACCESS_LOST.into());
        }
        let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
        let mut frame = None;
        dup.AcquireNextFrame(if sent == 0 { 80 } else { 0 }, &mut info, &mut frame)?;
        self.transient_since = None;
        self.acquired = true;
        if self.fresh || info.LastPresentTime != 0 {
            let src: ID3D11Texture2D = frame.ok_or_else(|| error("Cadru DXGI gol."))?.cast()?;
            ctx.CopyResource(source, &src);
            self.fresh = false;
        } else if cursor.is_none() {
            return Ok(false);
        }
        if let Some(cursor) = cursor {
            cursor.update(dup, ctx, &info)?;
        }
        Ok(true)
    }

    fn recover(&mut self, e: &Error, started: bool) -> bool {
        let code = e.code();
        match code {
            DXGI_ERROR_ACCESS_LOST | E_ACCESSDENIED | DXGI_ERROR_SESSION_DISCONNECTED => {
                self.transient_since = None;
            }
            DXGI_ERROR_NOT_CURRENTLY_AVAILABLE | DXGI_ERROR_UNSUPPORTED | E_FAIL if started => {
                // Other failures may outlive the desktop switch. Don't show
                // a frozen image indefinitely if the output really changed.
                if self
                    .transient_since
                    .get_or_insert_with(Instant::now)
                    .elapsed()
                    > Duration::from_secs(8)
                {
                    return false;
                }
            }
            _ => return false,
        }
        self.dup = None;
        self.acquired = false;
        self.retry = Instant::now() + Duration::from_millis(250);
        true
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        if self.acquired {
            if let Some(d) = &self.dup {
                unsafe {
                    let _ = d.ReleaseFrame();
                }
            }
        }
    }
}
pub(crate) fn run_inner(
    s: &Settings,
    screen: &Screen,
    stop: impl Fn() -> bool,
    mut output: impl FnMut(&[u8], i64) -> Result<()>,
    kind: Source,
) -> Result<()> {
    unsafe {
        let _apartment = Apartment::new()?;
        let (w, h) = screen.size(s);
        let mut dev = None;
        let mut ctx = None;
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut dev),
            None,
            Some(&mut ctx),
        )?;
        let device = dev.unwrap();
        let ctx = ctx.unwrap();
        let _ = ctx
            .cast::<ID3D11Multithread>()?
            .SetMultithreadProtected(true);
        let adapter = device.cast::<IDXGIDevice>()?.GetAdapter()?;
        let use_desktop = kind == Source::Desktop;
        #[cfg(test)]
        let use_desktop = use_desktop || kind == Source::DesktopSwitch;
        let mut desktop = Desktop {
            dup: None,
            acquired: false,
            fresh: true,
            retry: Instant::now(),
            transient_since: None,
            #[cfg(test)]
            simulate: kind == Source::DesktopSwitch,
        };
        let mut encoder = Encoder::new(&device, w, h, s)?;
        let video: ID3D11VideoDevice = device.cast()?;
        let context: ID3D11VideoContext = ctx.cast()?;
        let rate = DXGI_RATIONAL {
            Numerator: s.fps,
            Denominator: 1,
        };
        let en = video.CreateVideoProcessorEnumerator(&D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
            InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
            InputWidth: screen.width,
            InputHeight: screen.height,
            OutputWidth: w,
            OutputHeight: h,
            InputFrameRate: rate,
            OutputFrameRate: rate,
            Usage: D3D11_VIDEO_USAGE_PLAYBACK_NORMAL,
        })?;
        let processor = video.CreateVideoProcessor(&en, 0)?;
        let mut caps = D3D11_VIDEO_PROCESSOR_CAPS::default();
        en.GetVideoProcessorCaps(&mut caps)?;
        let mut cursor = if s.cursor && caps.MaxInputStreams > 1 {
            context.VideoProcessorSetStreamFrameFormat(
                &processor,
                1,
                D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
            );
            context.VideoProcessorSetStreamAutoProcessingMode(&processor, 1, false);
            context.VideoProcessorSetStreamAlpha(&processor, 1, true, 1.);
            Some(Cursor::new(&device, &video, &en)?)
        } else {
            None
        };
        context.VideoProcessorSetStreamFrameFormat(
            &processor,
            0,
            D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
        );
        context.VideoProcessorSetStreamAutoProcessingMode(&processor, 0, false);
        let source = texture(
            &device,
            screen.width,
            screen.height,
            DXGI_FORMAT_B8G8R8A8_UNORM,
            0,
        )?;
        #[cfg(test)]
        if !use_desktop {
            let mut data = vec![0u32; (screen.width * screen.height) as usize];
            if kind == Source::Motion {
                // Upload once. Move a viewport over the textured image on the GPU.
                let art = crate::draw::art().unwrap();
                let mut seed = 457u32;
                for (i, p) in data.iter_mut().enumerate() {
                    let w = screen.width as usize;
                    let x = i % w * art.width() as usize / w;
                    let y = i / w * art.height() as usize / screen.height as usize;
                    let off = (y * art.width() as usize + x) * 4;
                    let src = &art.data()[off..off + 4];
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    let grain = (seed >> 27) as u8;
                    *p = u32::from_le_bytes([
                        src[0].saturating_add(grain),
                        src[1].saturating_add(grain),
                        src[2].saturating_add(grain),
                        255,
                    ]);
                }
            } else {
                for (i, p) in data.iter_mut().enumerate() {
                    *p = if i % (screen.width as usize) < (screen.width / 2) as usize {
                        0xffff0000
                    } else {
                        0xff00ff00
                    };
                }
            }
            ctx.UpdateSubresource(&source, 0, None, data.as_ptr().cast(), screen.width * 4, 0);
        }
        let mut input = None;
        video.CreateVideoProcessorInputView(
            &source,
            &en,
            &D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC {
                ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D,
                ..Default::default()
            },
            Some(&mut input),
        )?;
        let input = input.unwrap();
        let mut slots = Vec::<Slot>::new();
        for _ in 0..8 {
            let texture = texture(&device, w, h, DXGI_FORMAT_NV12, 0)?;
            let mut view = None;
            video.CreateVideoProcessorOutputView(
                &texture,
                &en,
                &D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC {
                    ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D,
                    ..Default::default()
                },
                Some(&mut view),
            )?;
            slots.push(Slot {
                texture,
                view: view.unwrap(),
            });
        }
        let period = Duration::from_secs_f64(1. / s.fps as f64);
        let pacing = Pace::new();
        let mut next = Instant::now();
        let mut last = next;
        let mut index = 0;
        let mut have_image = false;
        #[cfg(test)]
        let mut resumed = false;
        while !stop() {
            let before = encoder.received;
            encoder.drain(&mut output)?;
            if encoder.received != before {
                last = Instant::now();
            }
            if last.elapsed() > Duration::from_secs(3) {
                return Err(error("Codificatorul nu livrează cadre."));
            }
            if encoder.request == 0 || encoder.sent - encoder.received >= slots.len() as u64 {
                thread::sleep(Duration::from_millis(2));
                continue;
            }
            if let Some(delay) = next.checked_duration_since(Instant::now()) {
                pacing.wait(delay);
            }
            // Keep the video clock aligned to WASAPI over short GPU stalls.
            // Fill a missed tick without asking Desktop Duplication for a new copy.
            if have_image && next.elapsed() >= period && next.elapsed() < Duration::from_secs(2) {
                encoder.submit(&slots[index].texture)?;
                next += period;
                continue;
            }
            if have_image && next.elapsed() >= Duration::from_secs(2) {
                return Err(error("Codificatorul video a rămas în urmă."));
            }
            let changed = if use_desktop {
                match desktop.acquire(
                    &adapter,
                    &device,
                    screen,
                    &ctx,
                    &source,
                    &mut cursor,
                    encoder.sent,
                ) {
                    Ok(changed) => changed,
                    Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => false,
                    Err(e) if desktop.recover(&e, have_image) => {
                        if let Some(c) = &mut cursor {
                            c.w = 0;
                        }
                        false
                    }
                    Err(e) => return Err(e),
                }
            } else {
                true
            };
            if !changed && !have_image {
                // Capture may itself start while consent is pending.
                last = Instant::now();
                thread::sleep(Duration::from_millis(25));
                continue;
            }
            if changed {
                #[cfg(test)]
                if kind == Source::DesktopSwitch && encoder.sent >= 330 {
                    resumed = true;
                }
                #[cfg(test)]
                if kind == Source::Motion {
                    let t = encoder.sent as f64 * 0.031;
                    let (dx, dy) = (screen.width as i32 / 4, screen.height as i32 / 4);
                    let x = (dx as f64 * (0.5 + 0.5 * t.sin())) as i32;
                    let y = (dy as f64 * (0.5 + 0.5 * (t * 0.73).cos())) as i32;
                    context.VideoProcessorSetStreamSourceRect(
                        &processor,
                        0,
                        true,
                        Some(&RECT {
                            left: x,
                            top: y,
                            right: x + screen.width as i32 - dx,
                            bottom: y + screen.height as i32 - dy,
                        }),
                    );
                }
                index = (index + 1) % slots.len();
                let stream = |view: &ID3D11VideoProcessorInputView| D3D11_VIDEO_PROCESSOR_STREAM {
                    Enable: true.into(),
                    pInputSurface: ManuallyDrop::new(Some(view.clone())),
                    ..Default::default()
                };
                let mut streams = [stream(&input), Default::default()];
                let mut len = 1;
                if let Some(c) = &cursor {
                    if c.overlay(screen, (w, h), &context, &processor) {
                        streams[1] = stream(&c.view);
                        len = 2;
                    }
                }
                let r = context.VideoProcessorBlt(
                    &processor,
                    &slots[index].view,
                    encoder.sent as u32,
                    &streams[..len],
                );
                for stream in &mut streams {
                    ManuallyDrop::drop(&mut stream.pInputSurface);
                }
                r?;
                have_image = true;
            }
            if encoder.sent == 0 {
                next = Instant::now();
            }
            encoder.submit(&slots[index].texture)?;
            next += period;
        }
        #[cfg(test)]
        if kind == Source::DesktopSwitch {
            assert!(resumed, "No new desktop frame after simulated access loss");
        }
        Ok(())
    }
}
