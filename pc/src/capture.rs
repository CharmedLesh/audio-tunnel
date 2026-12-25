//! Captures what an output device is playing (WASAPI loopback).
//!
//! A silent stream is kept open on the same device at its shortest engine
//! period. That makes Windows deliver packets steadily even when nothing is
//! playing, and as small as the driver allows.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Once};
use std::time::{Duration, Instant};

use windows::core::{w, Result, HSTRING, PCWSTR};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::Win32::System::Threading::*;

pub struct Packet<'a> {
    pub rate: u32,
    /// When the packet became available, on the `now_ms` clock.
    pub time_ms: f64,
    /// Interleaved stereo.
    pub samples: &'a [i16],
}

pub fn now_ms() -> f64 {
    let (mut count, mut freq) = (0i64, 0i64);
    // Neither call can fail on Windows XP or later.
    unsafe {
        let _ = QueryPerformanceCounter(&mut count);
        let _ = QueryPerformanceFrequency(&mut freq);
    }
    count as f64 * 1000.0 / freq as f64
}

/// Keeps the capture running through a short reconnect.
const IDLE: Duration = Duration::from_secs(3);

static RATE: AtomicU32 = AtomicU32::new(0);

/// The sample rate, while something is being captured.
pub fn current_rate() -> Option<u32> {
    Some(RATE.load(Ordering::Relaxed)).filter(|r| *r > 0)
}

/// Captures while `wanted`, reopening the device when it changes or disappears.
/// An open audio stream keeps Windows awake, so nothing is open in between.
pub fn run(
    device_filter: Option<String>,
    wanted: impl Fn() -> bool,
    mut on_packet: impl FnMut(Packet),
) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    loop {
        if !wanted() {
            std::thread::sleep(Duration::from_millis(20));
            continue;
        }
        let result = session(device_filter.as_deref(), &wanted, &mut on_packet);
        RATE.store(0, Ordering::Relaxed);
        if let Err(e) = result {
            eprintln!("Capture stopped: {e}. Trying again in a second.");
            std::thread::sleep(Duration::from_secs(1));
        }
    }
}

struct Event(HANDLE);

impl Event {
    fn new() -> Result<Self> {
        unsafe { CreateEventW(None, false, false, PCWSTR::null()).map(Event) }
    }
}

impl Drop for Event {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// The mix format allocated by Windows.
struct Format(*mut WAVEFORMATEX);

impl Format {
    fn of(client: &IAudioClient3) -> Result<Self> {
        unsafe { client.GetMixFormat().map(Format) }
    }
    fn get(&self) -> WAVEFORMATEX {
        unsafe { std::ptr::read_unaligned(self.0) }
    }
}

impl Drop for Format {
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(Some(self.0 as *const _)) }
    }
}

pub fn device_id(device: &IMMDevice) -> Result<String> {
    unsafe {
        let raw = device.GetId()?;
        let id = raw.to_string().unwrap_or_default();
        CoTaskMemFree(Some(raw.0 as *const _));
        Ok(id)
    }
}

fn device_name(device: &IMMDevice) -> Result<String> {
    unsafe {
        let store = device.OpenPropertyStore(STGM_READ)?;
        Ok(store.GetValue(&PKEY_Device_FriendlyName)?.to_string())
    }
}

pub fn device_by_id(id: &str) -> Result<IMMDevice> {
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        devices.GetDevice(&HSTRING::from(id))
    }
}

pub fn find_device(filter: Option<&str>) -> Result<IMMDevice> {
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        if let Some(filter) = filter {
            let list = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
            for i in 0..list.GetCount()? {
                let device = list.Item(i)?;
                if device_name(&device)?
                    .to_lowercase()
                    .contains(&filter.to_lowercase())
                {
                    return Ok(device);
                }
            }
            static WARN: Once = Once::new();
            WARN.call_once(|| eprintln!("No device matches \"{filter}\"; using the default one."));
        }
        devices.GetDefaultAudioEndpoint(eRender, eConsole)
    }
}

fn raise_priority() {
    let mut task = 0;
    unsafe {
        if AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut task).is_err() {
            eprintln!("Could not raise the priority of the audio thread.");
        }
    }
}

/// Plays silence on the device until `stop` is set.
fn play_silence(device_id: &str, stop: &AtomicBool) -> Result<()> {
    unsafe {
        let device = device_by_id(device_id)?;
        let client: IAudioClient3 = device.Activate(CLSCTX_ALL, None)?;
        let format = Format::of(&client)?;
        let (mut default, mut step, mut min, mut max) = (0, 0, 0, 0);
        client.GetSharedModeEnginePeriod(format.0, &mut default, &mut step, &mut min, &mut max)?;
        client.InitializeSharedAudioStream(
            AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
            min,
            format.0,
            None,
        )?;
        let event = Event::new()?;
        client.SetEventHandle(event.0)?;
        let size = client.GetBufferSize()?;
        let render: IAudioRenderClient = client.GetService()?;
        let silent = AUDCLNT_BUFFERFLAGS_SILENT.0 as u32;
        render.GetBuffer(size)?;
        render.ReleaseBuffer(size, silent)?;
        client.Start()?;
        while !stop.load(Ordering::Relaxed) {
            WaitForSingleObject(event.0, 100);
            let free = size - client.GetCurrentPadding()?;
            if free > 0 {
                render.GetBuffer(free)?;
                render.ReleaseBuffer(free, silent)?;
            }
        }
        client.Stop()
    }
}

/// Stops the helper threads when a session ends for any reason.
struct StopOnDrop(Arc<AtomicBool>);

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

fn session(
    filter: Option<&str>,
    wanted: &impl Fn() -> bool,
    on_packet: &mut impl FnMut(Packet),
) -> Result<()> {
    let device = find_device(filter)?;
    let id = device_id(&device)?;
    let stop = Arc::new(AtomicBool::new(false));
    let changed = Arc::new(AtomicBool::new(false));
    let _guard = StopOnDrop(stop.clone());

    {
        let (id, stop) = (id.clone(), stop.clone());
        std::thread::spawn(move || {
            raise_priority();
            if let Err(e) = play_silence(&id, &stop) {
                eprintln!("Could not play silence: {e}");
            }
        });
    }
    {
        let (filter, id) = (filter.map(str::to_owned), id.clone());
        let (stop, changed) = (stop.clone(), changed.clone());
        std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(500));
                let current = find_device(filter.as_deref()).and_then(|d| device_id(&d));
                if current.is_ok_and(|c| c != id) {
                    changed.store(true, Ordering::Relaxed);
                    return;
                }
            }
        });
    }

    unsafe {
        let client: IAudioClient3 = device.Activate(CLSCTX_ALL, None)?;
        let format = Format::of(&client)?;
        let info = format.get();
        let (channels, rate, bits) = (
            info.nChannels as usize,
            info.nSamplesPerSec,
            info.wBitsPerSample,
        );
        // The shared-mode mixer always works in 32-bit float.
        if bits != 32 {
            eprintln!("Unexpected sound format: {bits} bits.");
            return Err(AUDCLNT_E_UNSUPPORTED_FORMAT.into());
        }
        client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
            2_000_000, // room for 200 ms; packets are read as soon as they arrive
            0,
            format.0,
            None,
        )?;
        let event = Event::new()?;
        client.SetEventHandle(event.0)?;
        let capture: IAudioCaptureClient = client.GetService()?;
        raise_priority();
        client.Start()?;
        RATE.store(rate, Ordering::Relaxed);

        let mut samples = Vec::new();
        let mut last_wanted = Instant::now();
        while !changed.load(Ordering::Relaxed) && last_wanted.elapsed() < IDLE {
            if wanted() {
                last_wanted = Instant::now();
            }
            WaitForSingleObject(event.0, 100);
            while capture.GetNextPacketSize()? > 0 {
                let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
                capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                let time_ms = now_ms();
                samples.clear();
                if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
                    samples.resize(frames as usize * 2, 0);
                } else {
                    let input =
                        std::slice::from_raw_parts(data as *const f32, frames as usize * channels);
                    to_stereo_i16(input, channels, &mut samples);
                }
                capture.ReleaseBuffer(frames)?;
                on_packet(Packet {
                    rate,
                    time_ms,
                    samples: &samples,
                });
            }
        }
        client.Stop()
    }
}

/// Keeps the front left and right channels; mono goes to both.
fn to_stereo_i16(input: &[f32], channels: usize, out: &mut Vec<i16>) {
    let convert = |s: f32| (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
    for frame in input.chunks_exact(channels) {
        out.push(convert(frame[0]));
        out.push(convert(frame[if channels > 1 { 1 } else { 0 }]));
    }
}

#[cfg(test)]
mod tests {
    use super::to_stereo_i16;

    fn convert(input: &[f32], channels: usize) -> Vec<i16> {
        let mut out = Vec::new();
        to_stereo_i16(input, channels, &mut out);
        out
    }

    #[test]
    fn stereo_is_scaled_and_clamped() {
        assert_eq!(
            convert(&[0.5, -1.0, 2.0, 0.0], 2),
            [16384, -32767, 32767, 0]
        );
    }

    #[test]
    fn mono_is_duplicated_and_surround_is_trimmed() {
        assert_eq!(convert(&[1.0], 1), [32767, 32767]);
        assert_eq!(convert(&[1.0, 0.0, 0.3, 0.3, 0.3, 0.3], 6), [32767, 0]);
    }
}
