//! Reads JPEG XR screenshots (the HDR format) with Windows' own decoder and converts them to normal colours.

use std::path::Path;
use windows::core::HSTRING;
use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;

pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<u8>,
}

/// In these files 1.0 means 80 nits, and normal white on an HDR desktop is around 203 nits.
const HDR_WHITE: f32 = 203.0 / 80.0;

fn to_srgb(v: f32) -> u8 {
    let v = if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
    (v * 255.0 + 0.5) as u8
}

/// Leaves normal brightness alone and gently squeezes highlights, keeping their colour.
fn tone_map(rgb: [f32; 3]) -> [f32; 3] {
    const KNEE: f32 = 0.75;
    let peak = rgb[0].max(rgb[1]).max(rgb[2]);
    if peak <= KNEE {
        return rgb;
    }
    let over = (peak - KNEE) / (1.0 - KNEE);
    let mapped = KNEE + (1.0 - KNEE) * (over / (1.0 + over));
    rgb.map(|c| c * mapped / peak)
}

fn with_com<T>(work: impl FnOnce() -> windows::core::Result<T>) -> Result<T, String> {
    // Safety: balanced initialise and uninitialise on this thread; `work` drops its COM objects before returning.
    unsafe {
        let initialised = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let result = work().map_err(|e| e.message());
        if initialised {
            CoUninitialize();
        }
        result
    }
}

/// Width, height and whether the picture is HDR.
pub fn describe(path: &Path) -> Result<(u32, u32, bool), String> {
    with_com(|| unsafe { open(path).map(|(_, _, w, h, hdr)| (w, h, hdr)) })
}

pub fn decode(path: &Path, max_width: u32) -> Result<Picture, String> {
    with_com(|| unsafe { decode_inner(path, max_width) })
}

unsafe fn open(path: &Path) -> windows::core::Result<(IWICImagingFactory, IWICBitmapFrameDecode, u32, u32, bool)> {
    let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
    let decoder = factory.CreateDecoderFromFilename(
        &HSTRING::from(path.as_os_str()),
        None,
        GENERIC_READ,
        WICDecodeMetadataCacheOnDemand,
    )?;
    let frame = decoder.GetFrame(0)?;
    let (mut w, mut h) = (0, 0);
    frame.GetSize(&mut w, &mut h)?;
    let info: IWICPixelFormatInfo2 =
        windows::core::Interface::cast(&factory.CreateComponentInfo(&frame.GetPixelFormat()?)?)?;
    let numbers = info.GetNumericRepresentation()?;
    let hdr = numbers == WICPixelFormatNumericRepresentationFloat || numbers == WICPixelFormatNumericRepresentationFixed;
    Ok((factory, frame, w, h, hdr))
}

unsafe fn decode_inner(path: &Path, max_width: u32) -> windows::core::Result<Picture> {
    let (factory, frame, w, h, hdr) = open(path)?;
    let white = if hdr { HDR_WHITE } else { 1.0 };

    let converter = factory.CreateFormatConverter()?;
    converter.Initialize(
        &frame,
        &GUID_WICPixelFormat128bppRGBAFloat,
        WICBitmapDitherTypeNone,
        None,
        0.0,
        WICBitmapPaletteTypeCustom,
    )?;

    // Shrink by a whole number, averaging blocks, and read in strips so a 4K file doesn't need 130 MB of RAM.
    let step = w.div_ceil(max_width).max(1);
    let (out_w, out_h) = ((w / step).max(1), (h / step).max(1));
    let strip_out = 32u32;
    let stride = w * 16;
    let mut strip = vec![0f32; (w * 4 * strip_out * step) as usize];
    let mut rgb = Vec::with_capacity((out_w * out_h * 3) as usize);
    let mut y = 0;
    while y < out_h {
        let rows = strip_out.min(out_h - y);
        let rect = WICRect { X: 0, Y: (y * step) as i32, Width: w as i32, Height: (rows * step).min(h - y * step) as i32 };
        let bytes = std::slice::from_raw_parts_mut(strip.as_mut_ptr() as *mut u8, strip.len() * 4);
        converter.CopyPixels(&rect, stride, bytes)?;
        for row in 0..rows {
            for x in 0..out_w {
                let mut sum = [0f32; 3];
                for dy in 0..step {
                    for dx in 0..step {
                        let i = (((row * step + dy) * w + x * step + dx) * 4) as usize;
                        for c in 0..3 {
                            sum[c] += strip[i + c].max(0.0);
                        }
                    }
                }
                let n = (step * step) as f32 * white;
                let px = sum.map(|c| c / n);
                rgb.extend((if hdr { tone_map(px) } else { px }).map(|c| to_srgb(c.min(1.0))));
            }
        }
        y += rows;
    }
    Ok(Picture { width: out_w, height: out_h, rgb })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlights_stay_in_range_and_normal_colours_do_not_change() {
        assert_eq!(tone_map([0.2, 0.5, 0.7]), [0.2, 0.5, 0.7]);
        let bright = tone_map([20.0, 10.0, 5.0]);
        assert!(bright[0] < 1.0 && bright[0] > 0.95);
        assert!((bright[0] / bright[1] - 2.0).abs() < 0.001);
    }
}
