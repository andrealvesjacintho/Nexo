// Renderização Direct2D e apresentação DXGI.
use anyhow::Result;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use windows::{
    Win32::{
        Foundation::{HMODULE, HWND},
        Graphics::{
            Direct2D::{Common::*, *},
            Direct3D::*,
            Direct3D11::*,
            DirectWrite::*,
            Dxgi::{Common::*, *},
            Imaging::*,
        },
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
    },
    core::{Interface, w},
};

// Monta uma cor RGBA para Direct2D.
pub fn color(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}

// Converte origem e dimensões em limites Direct2D.
pub fn rect(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}

pub struct Graphics {
    pub context: ID2D1DeviceContext,
    swap: Option<IDXGISwapChain1>,
    frame: Option<OwnedHandle>,
    pub scale: f32,
    pub chalk_cache: std::cell::RefCell<std::collections::HashMap<(usize, u32), ID2D1Bitmap1>>,
    pub pen_style: std::cell::OnceCell<Option<ID2D1StrokeStyle>>,
    pub claro: std::cell::Cell<bool>,
    captura_tema: std::cell::Cell<bool>,
    revelacao: std::cell::RefCell<Option<(ID2D1Bitmap1, ID2D1RadialGradientBrush, f32, f32)>>,
    pub pending_present: std::cell::Cell<bool>,
    pub icons: std::cell::OnceCell<Option<(ID2D1StrokeStyle, Vec<ID2D1PathGeometry>)>>,
    pub textura_foto: std::cell::OnceCell<Option<ID2D1BitmapBrush1>>,
    // Gera uma textura por tema só na primeira vez que ela é usada.
    pub grain: [std::cell::OnceCell<Option<ID2D1BitmapBrush1>>; 2],
    swap_flags: DXGI_SWAP_CHAIN_FLAG,
    pub text: IDWriteTextFormat,
    pub brush: ID2D1SolidColorBrush,
    pub width: u32,
    pub height: u32,
}

impl Graphics {
    // Inicializa o tipo com os parâmetros de origem.
    pub fn new(hwnd: HWND, width: u32, height: u32) -> Result<Self> {
        Self::create(hwnd, width, height, false)
    }
    // Cria o contexto gráfico usado no editor.
    pub fn editor(hwnd: HWND, width: u32, height: u32) -> Result<Self> {
        Self::create(hwnd, width, height, true)
    }
    // Expõe o sinal de apresentação para evitar espera ativa.
    pub fn frame_handle(&self) -> Option<windows::Win32::Foundation::HANDLE> {
        self.frame
            .as_ref()
            .map(|h| windows::Win32::Foundation::HANDLE(h.as_raw_handle()))
    }
    // Inicializa os recursos necessários à criação.
    fn create(hwnd: HWND, width: u32, height: u32, interactive: bool) -> Result<Self> {
        unsafe {
            let mut device = None;
            let create = |driver, output: &mut Option<ID3D11Device>| {
                D3D11CreateDevice(
                    None,
                    driver,
                    HMODULE::default(),
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                    None,
                    D3D11_SDK_VERSION,
                    Some(output),
                    None,
                    None,
                )
            };
            if create(D3D_DRIVER_TYPE_HARDWARE, &mut device).is_err() {
                create(D3D_DRIVER_TYPE_WARP, &mut device)?;
            }
            let device = device.unwrap();
            let dxgi: IDXGIDevice = device.cast()?;
            #[cfg(test)]
            if let Ok(adapter) = dxgi.GetAdapter().and_then(|a| a.GetDesc()) {
                println!(
                    "DXGI: {}",
                    String::from_utf16_lossy(&adapter.Description).trim_end_matches('\0')
                );
            }
            let factory: ID2D1Factory1 =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let d2d = factory.CreateDevice(&dxgi)?;
            let context = d2d.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            context.SetDpi(96.0, 96.0);
            let factory: IDXGIFactory2 = CreateDXGIFactory1()?;
            let mut swap_flags = if interactive {
                DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT
            } else {
                DXGI_SWAP_CHAIN_FLAG(0)
            };
            let mut desc = DXGI_SWAP_CHAIN_DESC1 {
                Flags: swap_flags.0 as u32,
                Width: width,
                Height: height,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_IGNORE,
                ..Default::default()
            };
            let swap = if hwnd.is_invalid() {
                None
            } else {
                Some(
                    factory
                        .CreateSwapChainForHwnd(&device, hwnd, &desc, None, None)
                        .or_else(|err| {
                            if !interactive {
                                return Err(err);
                            }
                            swap_flags = DXGI_SWAP_CHAIN_FLAG(0);
                            desc.Flags = 0;
                            factory.CreateSwapChainForHwnd(&device, hwnd, &desc, None, None)
                        })?,
                )
            };
            let mut frame = None;
            if swap_flags.0 != 0 {
                let chain: IDXGISwapChain2 = swap.as_ref().unwrap().cast()?;
                chain.SetMaximumFrameLatency(1)?;
                let h = chain.GetFrameLatencyWaitableObject();
                if !h.is_invalid() {
                    frame = Some(OwnedHandle::from_raw_handle(h.0));
                }
            } else if interactive {
                dxgi.cast::<IDXGIDevice1>()?.SetMaximumFrameLatency(1)?;
            }
            #[cfg(test)]
            if interactive {
                println!("espera DXGI: {}", frame.is_some());
            }
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let text = write.CreateTextFormat(
                w!("Segoe UI"),
                None,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                14.0,
                w!("pt-BR"),
            )?;
            let brush = context.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 1.0), None)?;
            let graphics = Self {
                context,
                swap,
                frame,
                textura_foto: Default::default(),
                grain: Default::default(),
                scale: 1.,
                chalk_cache: Default::default(),
                pen_style: Default::default(),
                icons: Default::default(),
                claro: Default::default(),
                captura_tema: Default::default(),
                revelacao: Default::default(),
                pending_present: Default::default(),
                swap_flags,
                text,
                brush,
                width,
                height,
            };
            if graphics.swap.is_some() {
                graphics.bind_target()?;
            }
            Ok(graphics)
        }
    }

    // Vincula a superfície de apresentação ao Direct2D.
    fn bind_target(&self) -> Result<()> {
        unsafe {
            let surface: IDXGISurface = self.swap.as_ref().unwrap().GetBuffer(0)?;
            let properties = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_IGNORE,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                ..Default::default()
            };
            let bitmap = self
                .context
                .CreateBitmapFromDxgiSurface(&surface, Some(&properties))?;
            self.context.SetTarget(&bitmap);
        }
        Ok(())
    }

    // Ajusta a escala gráfica ao monitor.
    pub fn set_dpi(&mut self, dpi: u32) {
        self.set_ui_dpi(dpi as f32);
    }

    // Preserva as frações de DPI dos passos de 10%.
    pub fn set_ui_dpi(&mut self, dpi: f32) {
        self.scale = dpi / 96.;
        unsafe {
            self.context.SetDpi(dpi, dpi);
        }
    }
    // Obtém as dimensões corrigidas pelo DPI.
    pub fn logical_size(&self) -> crate::camera::Point {
        crate::camera::Point::new(self.width as f64, self.height as f64) / self.scale as f64
    }
    // Recria a superfície conforme o tamanho da janela.
    pub fn resize(&mut self, width: u32, height: u32) -> Result<()> {
        if width == 0 || height == 0 || (width == self.width && height == self.height) {
            return Ok(());
        }
        unsafe {
            self.context.SetTarget(None);
            self.swap.as_ref().unwrap().ResizeBuffers(
                0,
                width,
                height,
                DXGI_FORMAT_UNKNOWN,
                self.swap_flags,
            )?;
        }
        self.width = width;
        self.height = height;
        self.bind_target()
    }

    // Prepara o contexto gráfico para a próxima camada.
    // Apenas tons neutros da interface. Fotos e documentos são desenhados antes do tema.
    pub fn ui(&self,c:u32)->u32 {
        if self.claro.get() {Self::tom_claro(c)} else {c}
    }
    pub(super) fn tom_claro(c:u32)->u32 {
        match c {
            0x060606|0x080808|0x070707=>0xf3f3f3, 0x101010=>0xfafafa, 0x111111=>0xffffff,
            0x212121|0x222222|0x191919|0x202020|0x1e1e1e|0x161616|0x141414|0x1c1c1c|0x181818=>0xeeeeee,
            0x242424|0x282828|0x292929|0x262626=>0xdadada,
            0x363636|0x343434|0x383838|0x404040|0x2b2b2b|0x303030|0x393939|0x373737|0x313131|0x353535=>0xcacaca, 0x333333=>0xcccccc,
            0xfafafa|0xeeeeee|0xf4f4f4|0xf2f2f2|0xf0f0f0|0xf5f5f5|0xffffff|0xededed|0xe5e5e5|0xe8e8e8=>0x191919,
            0xbebebe|0xbbbbbb|0xcdcdcd|0xd0d0d0|0xbdbdbd|0xdddddd|0xcccccc|0xaaaaaa=>0x565656,
            _=>c
        }
    }
    // Uma única captura na GPU. Falha de alocação mantém a troca instantânea.
    pub fn capturar_tema(&self,p:crate::camera::Point,desenhar:impl FnOnce())->Result<()> {
        use windows_numerics::Vector2;
        self.revelacao.borrow_mut().take();
        if self.width as u64*self.height as u64>9_000_000 {return Ok(())}
        unsafe {
            let ctx=&self.context;
            let anterior=ctx.GetTarget()?;
            let foto=ctx.CreateBitmap(D2D_SIZE_U{width:self.width,height:self.height},None,0,&D2D1_BITMAP_PROPERTIES1{
                pixelFormat:ctx.GetPixelFormat(),dpiX:96.*self.scale,dpiY:96.*self.scale,
                bitmapOptions:D2D1_BITMAP_OPTIONS_TARGET,..Default::default()
            })?;
            let alvo:ID2D1RenderTarget=ctx.cast()?;
            let stops=alvo.CreateGradientStopCollection(&[
                D2D1_GRADIENT_STOP{position:0.984,color:color(1.,1.,1.,0.)},
                D2D1_GRADIENT_STOP{position:1.,color:color(1.,1.,1.,1.)},
            ],D2D1_GAMMA_2_2,D2D1_EXTEND_MODE_CLAMP)?;
            let mascara=alvo.CreateRadialGradientBrush(&D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES{
                center:Vector2{X:p.x as _,Y:p.y as _},radiusX:1.,radiusY:1.,..Default::default()
            },None,&stops)?;
            ctx.SetTarget(&foto);
            self.captura_tema.set(true);
            desenhar();
            self.captura_tema.set(false);
            ctx.SetTarget(&anterior);
            let v=self.logical_size();
            let raio=p.x.max(v.x-p.x).hypot(p.y.max(v.y-p.y)) as f32;
            *self.revelacao.borrow_mut()=Some((foto,mascara,raio*1.02,self.scale));
        }
        Ok(())
    }
    // Reutiliza a textura e a máscara somente durante a animação do interruptor.
    pub fn revelar(&self,t:f32) {
        use std::mem::ManuallyDrop;
        let mut cache=self.revelacao.borrow_mut();
        let Some((foto,mascara,raio,escala))=cache.as_ref() else{return};
        unsafe {
            let size=foto.GetPixelSize();
            if t>=1. || size.width!=self.width || size.height!=self.height || *escala!=self.scale {cache.take();return}
            let r=(raio*t).max(1.);
            mascara.SetRadiusX(r);
            mascara.SetRadiusY(r);
            let v=self.logical_size();
            let area=rect(0.,0.,v.x as _,v.y as _);
            let mut params=D2D1_LAYER_PARAMETERS1{contentBounds:area,opacity:1.,opacityBrush:ManuallyDrop::new(mascara.cast().ok()),..Default::default()};
            self.context.PushLayer(&params,None);
            ManuallyDrop::drop(&mut params.opacityBrush);
            self.bitmap(foto,area,1.);
            self.context.PopLayer();
        }
    }
    pub fn begin(&self) {
        self.claro.set(false);
        unsafe {
            self.context.BeginDraw();
            self.context.Clear(Some(&color(0.0, 0.0, 0.0, 1.0)));
        }
    }

    // Encerra o desenho e apresenta o resultado.
    pub fn finish(&self) -> Result<()> {
        unsafe {
            self.context.EndDraw(None, None)?;
            #[cfg(test)]
            if self.swap.is_none(){return Ok(());}
            if self.captura_tema.get() { return Ok(()); }
            let flags = if self.frame.is_some() { DXGI_PRESENT_DO_NOT_WAIT } else { DXGI_PRESENT(0) };
            // Separa a espera da sincronização vertical no ensaio local.
            #[cfg(test)]
            let inicio = std::time::Instant::now();
            let result = self.swap.as_ref().unwrap().Present(1, flags);
            #[cfg(test)]
            ESPERA.set(inicio.elapsed());
            self.pending_present.set(result == DXGI_ERROR_WAS_STILL_DRAWING);
            if !self.pending_present.get() {
                result.ok()?;
            }

        }
        Ok(())
    }

    // Preenche a cápsula inteira com um gradiente contínuo.
    pub fn gradient_capsule(&self, bounds: D2D_RECT_F, radius: f32, vertical: bool,
        start: D2D1_COLOR_F, end: D2D1_COLOR_F) -> windows::core::Result<()> {
        unsafe {
            let target: ID2D1RenderTarget = self.context.cast()?;
            let stops = target.CreateGradientStopCollection(&[
                D2D1_GRADIENT_STOP { position: 0., color: start },
                D2D1_GRADIENT_STOP { position: 1., color: end },
            ], D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
            let xy = |x, y| windows_numerics::Vector2 { X: x, Y: y };
            let props = if vertical {
                D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: xy(bounds.left, bounds.top + radius),
                    endPoint: xy(bounds.left, bounds.bottom - radius),
                }
            } else {
                D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: xy(bounds.left + 7., bounds.top),
                    endPoint: xy(bounds.right - 7., bounds.top),
                }
            };
            let brush = target.CreateLinearGradientBrush(&props, None, &stops)?;
            self.context.FillRoundedRectangle(&D2D1_ROUNDED_RECT {
                rect: bounds, radiusX: radius, radiusY: radius,
            }, &brush);
        }
        Ok(())
    }

    // Preenche o retângulo com a cor indicada.
    pub fn fill(&self, bounds: D2D_RECT_F, tint: D2D1_COLOR_F) {
        unsafe {
            self.brush.SetColor(&tint);
            self.context.FillRectangle(&bounds, &self.brush);
        }
    }

    // Desenha o rótulo na área especificada.
    pub fn label(&self, text: &str, bounds: D2D_RECT_F, tint: D2D1_COLOR_F) {
        unsafe {
            self.brush.SetColor(&tint);
            self.context.DrawText(
                &text.encode_utf16().collect::<Vec<_>>(),
                &self.text,
                &bounds,
                &self.brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }
}

impl Graphics {
    // Converte os bytes em bitmap e dimensões.
    pub fn decode_bitmap(&self, bytes: &[u8]) -> Result<(ID2D1Bitmap1, crate::camera::Point)> {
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
            let original = crate::camera::Point::new(width as f64, height as f64);
            let max = self.context.GetMaximumBitmapSize();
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
            let bitmap = self.context.CreateBitmapFromWicBitmap(&converter, None)?;
            Ok((bitmap, original))
        }
    }

    // Desenha a imagem no destino com a opacidade escolhida.
    pub fn bitmap(&self, bitmap: &ID2D1Bitmap1, bounds: D2D_RECT_F, opacity: f32) {
        unsafe {
            self.context.DrawBitmap(
                bitmap,
                Some(&bounds),
                opacity,
                D2D1_INTERPOLATION_MODE_LINEAR,
                None,
                None,
            );
        }
    }
    // Desenha a borda da área selecionada.
    pub fn outline(&self, bounds: D2D_RECT_F, tint: D2D1_COLOR_F, width: f32) {
        unsafe {
            self.brush.SetColor(&tint);
            self.context
                .DrawRectangle(&bounds, &self.brush, width, None);
        }
    }
    // Desenha um segmento com a espessura indicada.
    pub fn line(
        &self,
        a: crate::camera::Point,
        b: crate::camera::Point,
        tint: D2D1_COLOR_F,
        width: f32,
    ) {
        use windows_numerics::Vector2;
        unsafe {
            self.brush.SetColor(&tint);
            self.context.DrawLine(
                Vector2 {
                    X: a.x as f32,
                    Y: a.y as f32,
                },
                Vector2 {
                    X: b.x as f32,
                    Y: b.y as f32,
                },
                &self.brush,
                width,
                None,
            );
        }
    }
}

// Medição exclusiva dos testes, por janela na thread atual.
#[cfg(test)]
thread_local! {pub(crate) static ESPERA: std::cell::Cell<std::time::Duration> = const { std::cell::Cell::new(std::time::Duration::ZERO) };}

// Consulta o uso local do processo no adaptador que apresenta a janela.
#[cfg(test)]
impl Graphics {
    pub fn memoria_local(&self) -> Result<(u64,u64)> {
        unsafe {
            let dev: IDXGIDevice = self.swap.as_ref().unwrap().GetDevice()?;
            let gpu: IDXGIAdapter3 = dev.GetAdapter()?.cast()?;
            let mut info = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
            gpu.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut info)?;
            Ok((info.CurrentUsage,info.Budget))
        }
    }
}
