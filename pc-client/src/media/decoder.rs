use std::io::Read;
use std::net::TcpStream;
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_APP_NEW_FRAME: u32 = WM_APP + 1;

pub struct DecodedFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Connects to Android Agent video socket, decodes H.264 via Windows MediaFoundation (low-latency NV12),
/// converts NV12 -> BGRA, and notifies the window immediately via latest-frame slot.
pub fn run_video_stream(
    addr: String,
    latest_frame: Arc<Mutex<Option<DecodedFrame>>>,
    hwnd_raw: isize,
) -> Result<(), String> {
    let mut stream = TcpStream::connect(&addr).map_err(|e| format!("Video connect failed: {e}"))?;
    let _ = stream.set_nodelay(true);

    let mut hdr = [0u8; 8];
    stream
        .read_exact(&mut hdr)
        .map_err(|e| format!("Video header read failed: {e}"))?;
    let mut width = u32::from_be_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]);
    let mut height = u32::from_be_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]);
    validate_video_dims(width, height)?;

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET)
            .map_err(|e| format!("MFStartup failed: {e}"))?;
    }

    let mut decoder = create_h264_decoder(width, height)?;
    let mut len_buf = [0u8; 4];
    let mut flag_buf = [0u8; 1];
    let mut nal_buf: Vec<u8> = Vec::with_capacity(256 * 1024);

    loop {
        if stream.read_exact(&mut len_buf).is_err() {
            break;
        }
        if stream.read_exact(&mut flag_buf).is_err() {
            break;
        }
        let payload_len = u32::from_be_bytes(len_buf) as usize;
        if payload_len == 0 || payload_len > 16 * 1024 * 1024 {
            break;
        }
        nal_buf.resize(payload_len, 0);
        if stream.read_exact(&mut nal_buf).is_err() {
            break;
        }

        if flag_buf[0] == 2 && nal_buf.len() == 8 {
            let nw = u32::from_be_bytes([nal_buf[0], nal_buf[1], nal_buf[2], nal_buf[3]]);
            let nh = u32::from_be_bytes([nal_buf[4], nal_buf[5], nal_buf[6], nal_buf[7]]);
            validate_video_dims(nw, nh)?;
            width = nw;
            height = nh;
            decoder = create_h264_decoder(width, height)?;
            continue;
        }

        if let Some(rgba) = decode_nal(&decoder, &nal_buf, width, height) {
            if let Ok(mut guard) = latest_frame.lock() {
                *guard = Some(DecodedFrame { width, height, rgba });
            }
            unsafe {
                let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
                let _ = PostMessageW(Some(hwnd), WM_APP_NEW_FRAME, WPARAM(0), LPARAM(0));
            }
        }
    }

    unsafe {
        let _ = MFShutdown();
    }
    Ok(())
}

fn validate_video_dims(w: u32, h: u32) -> Result<(), String> {
    if !(16..=4096).contains(&w) || !(16..=4096).contains(&h) || w % 2 != 0 || h % 2 != 0 {
        return Err(format!("Invalid video dimensions: {w}x{h}"));
    }
    Ok(())
}

fn create_h264_decoder(width: u32, height: u32) -> Result<IMFTransform, String> {
    unsafe {
        let mut clsids: *mut windows::core::GUID = std::ptr::null_mut();
        let mut count: u32 = 0;
        let input_type = MFT_REGISTER_TYPE_INFO {
            guidMajorType: MFMediaType_Video,
            guidSubtype: MFVideoFormat_H264,
        };
        MFTEnum(
            MFT_CATEGORY_VIDEO_DECODER,
            0,
            Some(&input_type),
            None,
            None,
            &mut clsids,
            &mut count,
        )
        .map_err(|e| format!("MFTEnum failed: {e}"))?;

        if count == 0 || clsids.is_null() {
            return Err("No MediaFoundation H.264 decoder found".to_string());
        }
        let clsid = *clsids;
        windows::Win32::System::Com::CoTaskMemFree(Some(clsids as *const _));

        let transform: IMFTransform = windows::Win32::System::Com::CoCreateInstance(
            &clsid,
            None,
            windows::Win32::System::Com::CLSCTX_INPROC_SERVER,
        )
        .map_err(|e| format!("CoCreateInstance H264 MFT failed: {e}"))?;

        // Force zero-frame-reordering low latency mode on MediaFoundation H.264 MFT
        if let Ok(attrs) = transform.GetAttributes() {
            let _ = attrs.SetUINT32(&MF_LOW_LATENCY, 1);
        }

        let in_mt: IMFMediaType = MFCreateMediaType().map_err(|e| format!("{e}"))?;
        in_mt.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(|e| format!("{e}"))?;
        in_mt.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264).map_err(|e| format!("{e}"))?;
        in_mt.SetUINT64(&MF_MT_FRAME_SIZE, ((width as u64) << 32) | (height as u64)).map_err(|e| format!("{e}"))?;
        transform.SetInputType(0, &in_mt, 0).map_err(|e| format!("SetInputType failed: {e}"))?;

        select_nv12_output(&transform)?;

        let _ = transform.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0);
        let _ = transform.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0);
        Ok(transform)
    }
}

unsafe fn select_nv12_output(transform: &IMFTransform) -> Result<(), String> {
    let mut idx = 0u32;
    while let Ok(out_mt) = transform.GetOutputAvailableType(0, idx) {
        if let Ok(sub) = out_mt.GetGUID(&MF_MT_SUBTYPE) {
            if sub == MFVideoFormat_NV12 {
                transform
                    .SetOutputType(0, &out_mt, 0)
                    .map_err(|e| format!("SetOutputType NV12 failed: {e}"))?;
                return Ok(());
            }
        }
        idx += 1;
    }
    Err("H.264 MFT does not expose MFVideoFormat_NV12 output".to_string())
}

fn decode_nal(decoder: &IMFTransform, nal: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    unsafe {
        let sample: IMFSample = MFCreateSample().ok()?;
        let media_buf: IMFMediaBuffer = MFCreateMemoryBuffer(nal.len() as u32).ok()?;
        let mut ptr: *mut u8 = std::ptr::null_mut();
        media_buf.Lock(&mut ptr, None, None).ok()?;
        std::ptr::copy_nonoverlapping(nal.as_ptr(), ptr, nal.len());
        media_buf.Unlock().ok()?;
        media_buf.SetCurrentLength(nal.len() as u32).ok()?;
        sample.AddBuffer(&media_buf).ok()?;

        if decoder.ProcessInput(0, &sample, 0).is_err() {
            return None;
        }

        let nv12_size = (width * height * 3 / 2) as usize;
        for _attempt in 0..2 {
            let stream_info = decoder.GetOutputStreamInfo(0).ok()?;
            let mft_provides = (stream_info.dwFlags & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 as u32) != 0;

            let out_sample = if mft_provides {
                None
            } else {
                let s: IMFSample = MFCreateSample().ok()?;
                let buf_size = stream_info.cbSize.max(nv12_size as u32);
                let b: IMFMediaBuffer = MFCreateMemoryBuffer(buf_size).ok()?;
                s.AddBuffer(&b).ok()?;
                Some(s)
            };

            let mut output_data = MFT_OUTPUT_DATA_BUFFER {
                dwStreamID: 0,
                pSample: std::mem::ManuallyDrop::new(out_sample.clone()),
                dwStatus: 0,
                pEvents: std::mem::ManuallyDrop::new(None),
            };
            let mut status: u32 = 0;
            match decoder.ProcessOutput(0, std::slice::from_mut(&mut output_data), &mut status) {
                Ok(()) => {
                    let final_sample = std::mem::ManuallyDrop::into_inner(output_data.pSample)
                        .or(out_sample)?;
                    let buf = final_sample.ConvertToContiguousBuffer().ok()?;
                    let mut out_ptr: *mut u8 = std::ptr::null_mut();
                    let mut cur_len: u32 = 0;
                    buf.Lock(&mut out_ptr, None, Some(&mut cur_len)).ok()?;
                    let slice = std::slice::from_raw_parts(out_ptr, cur_len as usize);
                    let rgba = if slice.len() >= nv12_size {
                        nv12_to_rgba_fast(slice, width as usize, height as usize)
                    } else {
                        vec![0u8; (width * height * 4) as usize]
                    };
                    let _ = buf.Unlock();
                    return Some(rgba);
                }
                Err(e) if e.code() == MF_E_TRANSFORM_STREAM_CHANGE => {
                    let _ = select_nv12_output(decoder);
                }
                Err(_) => return None,
            }
        }
        None
    }
}

/// Fast 2x2-block NV12 -> RGBA conversion for direct GPU egui texture upload.
fn nv12_to_rgba_fast(nv12: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut rgba = vec![0u8; w * h * 4];
    let y_plane = &nv12[..w * h];
    let uv_plane = &nv12[w * h..w * h + (h / 2) * w];

    for y_pair in 0..(h / 2) {
        let y0 = y_pair * 2;
        let y1 = y0 + 1;
        let y0_off = y0 * w;
        let y1_off = y1 * w;
        let uv_off = y_pair * w;

        for x_pair in 0..(w / 2) {
            let x0 = x_pair * 2;
            let uv_idx = uv_off + x0;
            let u = uv_plane[uv_idx] as i32 - 128;
            let v = uv_plane[uv_idx + 1] as i32 - 128;

            let rv = 409 * v + 128;
            let guv = -100 * u - 208 * v + 128;
            let bu = 516 * u + 128;

            let coords = [y0_off + x0, y0_off + x0 + 1, y1_off + x0, y1_off + x0 + 1];
            for idx in coords {
                let c = 298 * (y_plane[idx] as i32 - 16);
                let dst = idx * 4;
                rgba[dst] = ((c + rv) >> 8).clamp(0, 255) as u8;
                rgba[dst + 1] = ((c + guv) >> 8).clamp(0, 255) as u8;
                rgba[dst + 2] = ((c + bu) >> 8).clamp(0, 255) as u8;
                rgba[dst + 3] = 255;
            }
        }
    }
    rgba
}
