use std::io::Read;
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};

pub fn apply_pcm_gain(src: &[u8], dst: *mut u8, gain: f32) {
    let sample_count = src.len() / 2;
    let out = unsafe { std::slice::from_raw_parts_mut(dst as *mut i16, sample_count) };
    for (i, chunk) in src.chunks_exact(2).enumerate() {
        let s = i16::from_le_bytes([chunk[0], chunk[1]]) as f32;
        out[i] = (s * gain).clamp(i16::MIN as f32, i16::MAX as f32) as i16;
    }
}

/// Connects to Android Agent audio socket (48kHz 16-bit stereo PCM)
/// and plays it smoothly through the default Windows WASAPI audio device.
pub fn run_audio_stream(
    addr: String,
    muted: Arc<AtomicBool>,
    volume_bits: Arc<AtomicU32>,
) -> Result<(), String> {
    let mut stream = TcpStream::connect(&addr).map_err(|e| format!("Audio connect failed: {e}"))?;
    let _ = stream.set_nodelay(true);

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|e| format!("IMMDeviceEnumerator failed: {e}"))?;
        let device = enumerator
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .map_err(|e| format!("GetDefaultAudioEndpoint failed: {e}"))?;
        let audio_client: IAudioClient = device
            .Activate(CLSCTX_ALL, None)
            .map_err(|e| format!("Activate IAudioClient failed: {e}"))?;

        let wave_fmt = WAVEFORMATEX {
            wFormatTag: 1, // WAVE_FORMAT_PCM
            nChannels: 2,
            nSamplesPerSec: 48000,
            nAvgBytesPerSec: 48000 * 4,
            nBlockAlign: 4,
            wBitsPerSample: 16,
            cbSize: 0,
        };

        // 100ms WASAPI buffer (in 100-ns units: 1_000_000) to absorb USB/ADB jitter
        audio_client
            .Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
                1_000_000,
                0,
                &wave_fmt,
                None,
            )
            .map_err(|e| format!("AudioClient Initialize failed: {e}"))?;

        let buffer_frames = audio_client
            .GetBufferSize()
            .map_err(|e| format!("GetBufferSize failed: {e}"))?;
        let render_client: IAudioRenderClient = audio_client
            .GetService()
            .map_err(|e| format!("GetService IAudioRenderClient failed: {e}"))?;

        let prefill_frames = (48000 / 1000) * 30; // ~30ms pre-buffer before Start()
        let max_drift_frames = (48000 / 1000) * 120; // 120ms max latency cap
        let mut started = false;

        let mut read_buf = [0u8; 4096];
        let mut carry = Vec::<u8>::with_capacity(8192);

        loop {
            let n = match stream.read(&mut read_buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            carry.extend_from_slice(&read_buf[..n]);

            // Only consume whole 4-byte stereo 16-bit frames
            let total_frames = carry.len() / 4;
            if total_frames == 0 {
                continue;
            }
            let total_bytes = total_frames * 4;

            // Drift Guard: if WASAPI buffer already exceeds 120ms, drop oldest frames to stay in sync
            let cur_pad = audio_client.GetCurrentPadding().unwrap_or(0);
            if started && cur_pad > max_drift_frames {
                carry.drain(..total_bytes);
                continue;
            }

            let mut offset_frames = 0usize;

            while offset_frames < total_frames {
                let padding = audio_client.GetCurrentPadding().unwrap_or(0);
                let avail = buffer_frames.saturating_sub(padding) as usize;
                if avail == 0 {
                    if !started {
                        audio_client
                            .Start()
                            .map_err(|e| format!("AudioClient Start failed: {e}"))?;
                        started = true;
                    }
                    std::thread::sleep(Duration::from_millis(2));
                    continue;
                }

                let remaining = total_frames - offset_frames;
                let to_write = remaining.min(avail);
                if let Ok(dst) = render_client.GetBuffer(to_write as u32) {
                    let byte_count = to_write * 4;
                    let src_offset = offset_frames * 4;
                    let gain = f32::from_bits(volume_bits.load(Ordering::Relaxed)).clamp(0.0, 1.5);
                    if muted.load(Ordering::Relaxed) || gain <= 0.001 {
                        std::ptr::write_bytes(dst, 0, byte_count);
                    } else if (gain - 1.0).abs() < 0.01 {
                        std::ptr::copy_nonoverlapping(
                            carry.as_ptr().add(src_offset),
                            dst,
                            byte_count,
                        );
                    } else {
                        apply_pcm_gain(&carry[src_offset..src_offset + byte_count], dst, gain);
                    }
                    let _ = render_client.ReleaseBuffer(to_write as u32, 0);
                    offset_frames += to_write;

                    if !started && (padding + to_write as u32) >= prefill_frames {
                        audio_client
                            .Start()
                            .map_err(|e| format!("AudioClient Start failed: {e}"))?;
                        started = true;
                    }
                } else {
                    break;
                }
            }

            carry.drain(..total_bytes);
        }

        if started {
            let _ = audio_client.Stop();
        }
    }
    Ok(())
}
