// Decodificação de imagens via WIC.
use crate::{camera::Point, graphics::Graphics};
use anyhow::Result;
use windows::Win32::{
    Graphics::{
        Direct2D::{Common::*, *},
        Dxgi::Common::*,
        Imaging::*,
    },
    System::Com::*,
};
use windows::core::Interface;
pub struct Pixels {
    pub bytes: Vec<u8>,
    pub w: u32,
    pub h: u32,
    pub original: Point,
}
// Reconstrói os dados a partir dos bytes recebidos.
pub fn decode(bytes: &[u8], max: u32) -> Result<Pixels> {
    unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = factory.CreateStream()?;
        stream.InitializeFromMemory(bytes)?;
        let decoder = factory.CreateDecoderFromStream(
            &stream,
            std::ptr::null(),
            WICDecodeMetadataCacheOnLoad,
        )?;
        let frame = decoder.GetFrame(0)?;
        let (mut width, mut height) = (0, 0);
        frame.GetSize(&mut width, &mut height)?;
        let original = Point::new(width as f64, height as f64);

        let source: IWICBitmapSource = if width > max || height > max {
            let scale = max as f64 / width.max(height) as f64;
            let scaler = factory.CreateBitmapScaler()?;
            scaler.Initialize(
                &frame,
                (width as f64 * scale).max(1.0) as u32,
                (height as f64 * scale).max(1.0) as u32,
                WICBitmapInterpolationModeFant,
            )?;
            scaler.cast()?
        } else {
            frame.cast()?
        };
        let converter = factory.CreateFormatConverter()?;
        converter.Initialize(
            &source,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;

        converter.GetSize(&mut width, &mut height)?;
        let mut pixels = vec![0; width as usize * height as usize * 4];
        converter.CopyPixels(std::ptr::null(), width * 4, &mut pixels)?;
        Ok(Pixels {
            bytes: pixels,
            w: width,
            h: height,
            original,
        })
    }
}
impl Graphics {
    // Envia os pixels para a superfície gráfica.
    pub fn upload(&self, p: &Pixels) -> Result<ID2D1Bitmap1> {
        unsafe {
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.,
                dpiY: 96.,
                ..Default::default()
            };
            Ok(self.context.CreateBitmap(
                D2D_SIZE_U {
                    width: p.w,
                    height: p.h,
                },
                Some(p.bytes.as_ptr().cast()),
                p.w * 4,
                &props,
            )?)
        }
    }
}
// Executa trabalho de mídia em uma thread com COM.
pub fn spawn<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> std::sync::mpsc::Receiver<Result<T>> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || unsafe {
        let result = CoInitializeEx(None, COINIT_MULTITHREADED)
            .ok()
            .map_err(anyhow::Error::from)
            .and_then(|_| {
                let out = work();
                CoUninitialize();
                out
            });
        let _ = tx.send(result);
    });
    rx
}
