//! Films of the screen: pictures and sound into an MP4 file, by the encoders Windows brings.
//! Some editions of Windows come without them, so they are only looked for when somebody wants to film.
use smooth_core::film::{bits, FPS, RATE};
use std::path::Path;
use windows::core::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::*;

struct Tools {
    startup: unsafe extern "system" fn(u32, u32) -> HRESULT,
    shutdown: unsafe extern "system" fn() -> HRESULT,
    attributes: unsafe extern "system" fn(*mut Option<IMFAttributes>, u32) -> HRESULT,
    kind: unsafe extern "system" fn(*mut Option<IMFMediaType>) -> HRESULT,
    sample: unsafe extern "system" fn(*mut Option<IMFSample>) -> HRESULT,
    buffer: unsafe extern "system" fn(u32, *mut Option<IMFMediaBuffer>) -> HRESULT,
    writer: unsafe extern "system" fn(PCWSTR, *mut std::ffi::c_void, *mut std::ffi::c_void, *mut Option<IMFSinkWriter>) -> HRESULT,
}
fn tools() -> Option<Tools> {
    unsafe {
        let plat = LoadLibraryExW(w!("mfplat.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let rw = LoadLibraryExW(w!("mfreadwrite.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        macro_rules! get {
            ($m:ident, $n:literal) => {
                std::mem::transmute::<unsafe extern "system" fn() -> isize, _>(GetProcAddress($m, s!($n))?)
            };
        }
        Some(Tools {
            startup: get!(plat, "MFStartup"),
            shutdown: get!(plat, "MFShutdown"),
            attributes: get!(plat, "MFCreateAttributes"),
            kind: get!(plat, "MFCreateMediaType"),
            sample: get!(plat, "MFCreateSample"),
            buffer: get!(plat, "MFCreateMemoryBuffer"),
            writer: get!(rw, "MFCreateSinkWriterFromURL"),
        })
    }
}
fn made<T>(hr: HRESULT, v: Option<T>) -> Result<T> {
    hr.ok()?;
    v.ok_or(Error::from(windows::Win32::Foundation::E_POINTER))
}
const fn pair(a: u32, b: u32) -> u64 {
    (a as u64) << 32 | b as u64
}

pub struct Writer {
    // Before the tools are put away.
    w: Option<IMFSinkWriter>,
    t: Tools,
    video: u32,
    audio: Option<u32>,
}
/// Whether this Windows can film at all.
pub fn able() -> bool {
    tools().is_some()
}
impl Writer {
    /// `w` and `h` are even. The graphics card first; if it does not want to, the processor.
    pub fn new(path: &Path, w: u32, h: u32, sound: bool) -> Result<Writer> {
        Writer::with(path, w, h, sound, true).or_else(|_| Writer::with(path, w, h, sound, false))
    }
    fn with(path: &Path, w: u32, h: u32, sound: bool, card: bool) -> Result<Writer> {
        let t = tools().ok_or(Error::from(windows::Win32::Foundation::ERROR_MOD_NOT_FOUND))?;
        unsafe {
            (t.startup)(MF_VERSION, 0).ok()?;
            let mut me = Writer { w: None, t, video: 0, audio: None };
            let mut a = None;
            let hr = (me.t.attributes)(&mut a, 2);
            let a = made(hr, a)?;
            a.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, card as u32)?;
            // Pictures come when they come; it must not wait for the clock.
            a.SetUINT32(&MF_SINK_WRITER_DISABLE_THROTTLING, 1)?;
            let mut s = None;
            let hr = (me.t.writer)(PCWSTR(HSTRING::from(path.as_os_str()).as_ptr()), std::ptr::null_mut(), a.as_raw(), &mut s);
            let s = made(hr, s)?;
            let picture = |sub: &GUID| -> Result<IMFMediaType> {
                let m = me.kind()?;
                m.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                m.SetGUID(&MF_MT_SUBTYPE, sub)?;
                m.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
                m.SetUINT64(&MF_MT_FRAME_SIZE, pair(w, h))?;
                m.SetUINT64(&MF_MT_FRAME_RATE, pair(FPS, 1))?;
                m.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pair(1, 1))?;
                m.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
                m.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)?;
                m.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32)?;
                m.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
                Ok(m)
            };
            let out = picture(&MFVideoFormat_H264)?;
            out.SetUINT32(&MF_MT_AVG_BITRATE, bits(w, h))?;
            let v = s.AddStream(&out)?;
            let into = picture(&MFVideoFormat_NV12)?;
            into.SetUINT32(&MF_MT_DEFAULT_STRIDE, w)?;
            into.SetUINT32(&MF_MT_ALL_SAMPLES_INDEPENDENT, 1)?;
            s.SetInputMediaType(v, &into, None)?;
            let mut n = None;
            if sound {
                let tone = |sub: &GUID| -> Result<IMFMediaType> {
                    let m = me.kind()?;
                    m.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
                    m.SetGUID(&MF_MT_SUBTYPE, sub)?;
                    m.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
                    m.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE)?;
                    m.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
                    Ok(m)
                };
                let out = tone(&MFAudioFormat_AAC)?;
                out.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 20_000)?;
                let i = s.AddStream(&out)?;
                let into = tone(&MFAudioFormat_PCM)?;
                into.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)?;
                into.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, RATE * 4)?;
                into.SetUINT32(&MF_MT_ALL_SAMPLES_INDEPENDENT, 1)?;
                s.SetInputMediaType(i, &into, None)?;
                n = Some(i);
            }
            s.BeginWriting()?;
            (me.w, me.video, me.audio) = (Some(s), v, n);
            Ok(me)
        }
    }
    unsafe fn kind(&self) -> Result<IMFMediaType> {
        let mut m = None;
        let hr = unsafe { (self.t.kind)(&mut m) };
        made(hr, m)
    }
    /// `at` and `long` in units of 100 nanoseconds.
    fn put(&self, stream: u32, data: &[u8], at: i64, long: i64) -> Result<()> {
        let Some(w) = &self.w else { return Ok(()) };
        unsafe {
            let (mut b, mut s) = (None, None);
            let hr = (self.t.buffer)(data.len() as u32, &mut b);
            let b = made(hr, b)?;
            let mut p = std::ptr::null_mut();
            b.Lock(&mut p, None, None)?;
            std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
            b.Unlock()?;
            b.SetCurrentLength(data.len() as u32)?;
            let hr = (self.t.sample)(&mut s);
            let s = made(hr, s)?;
            s.AddBuffer(&b)?;
            s.SetSampleTime(at)?;
            s.SetSampleDuration(long)?;
            w.WriteSample(stream, &s)
        }
    }
    pub fn picture(&self, nv12: &[u8], at: i64) -> Result<()> {
        self.put(self.video, nv12, at, 10_000_000 / FPS as i64)
    }
    /// `from`: which sample of the film these begin with.
    pub fn sound(&self, stereo: &[i16], from: u64) -> Result<()> {
        let Some(n) = self.audio.filter(|_| !stereo.is_empty()) else { return Ok(()) };
        let time = |f: u64| (f * 10_000_000 / RATE as u64) as i64;
        let data = unsafe { std::slice::from_raw_parts(stereo.as_ptr() as *const u8, stereo.len() * 2) };
        self.put(n, data, time(from), time(from + stereo.len() as u64 / 2) - time(from))
    }
    /// Without this nobody can open the file.
    pub fn finish(mut self) -> Result<()> {
        match self.w.take() {
            Some(w) => unsafe { w.Finalize() },
            None => Ok(()),
        }
    }
}
impl Drop for Writer {
    fn drop(&mut self) {
        self.w = None;
        unsafe {
            let _ = (self.t.shutdown)();
        }
    }
}

/// Hears what the computer plays, or what the microphone does.
pub struct Ear {
    client: IAudioClient,
    capture: IAudioCaptureClient,
}
impl Ear {
    pub fn new(microphone: bool) -> Result<Ear> {
        unsafe {
            let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let d = e.GetDefaultAudioEndpoint(if microphone { eCapture } else { eRender }, if microphone { eCommunications } else { eMultimedia })?;
            let client: IAudioClient = d.Activate(CLSCTX_ALL, None)?;
            let f = WAVEFORMATEX { wFormatTag: 1, nChannels: 2, nSamplesPerSec: RATE, nAvgBytesPerSec: RATE * 4, nBlockAlign: 4, wBitsPerSample: 16, cbSize: 0 };
            // Windows brings it into this form, whatever the device has.
            let how = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY | if microphone { 0 } else { AUDCLNT_STREAMFLAGS_LOOPBACK };
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, how, 5_000_000, 0, &f, None)?;
            let capture = client.GetService()?;
            client.Start()?;
            Ok(Ear { client, capture })
        }
    }
    /// Everything since the last time. `false`: the device is gone.
    pub fn listen(&self, mut f: impl FnMut(&[i16])) -> bool {
        unsafe {
            loop {
                match self.capture.GetNextPacketSize() {
                    Ok(0) => return true,
                    Err(_) => return false,
                    Ok(_) => {}
                }
                let (mut p, mut n, mut flags) = (std::ptr::null_mut(), 0u32, 0u32);
                if self.capture.GetBuffer(&mut p, &mut n, &mut flags, None, None).is_err() {
                    return false;
                }
                if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || p.is_null() {
                    f(&vec![0; n as usize * 2]);
                } else {
                    f(std::slice::from_raw_parts(p as *const i16, n as usize * 2));
                }
                if self.capture.ReleaseBuffer(n).is_err() {
                    return false;
                }
            }
        }
    }
}
impl Drop for Ear {
    fn drop(&mut self) {
        unsafe {
            let _ = self.client.Stop();
        }
    }
}
