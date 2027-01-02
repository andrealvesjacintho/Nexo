// Tema e controles compartilhados.
use crate::{
    camera::Point,
    graphics::{Graphics, color, rect},
};
use std::time::Instant;
use windows::{
    Win32::Graphics::{
        Direct2D::{Common::*, *},
        DirectWrite::*,
    },
    core::w,
};
use windows_numerics::Vector2;
pub type BoxF = D2D_RECT_F;
// Converte o valor hexadecimal em cor Direct2D.
pub fn rgb(n: u32) -> D2D1_COLOR_F {
    color(
        ((n >> 16) & 255) as f32 / 255.,
        ((n >> 8) & 255) as f32 / 255.,
        (n & 255) as f32 / 255.,
        1.,
    )
}
// Testa o ponto nos limites do retângulo.
pub fn inside(p: Point, r: BoxF) -> bool {
    p.x >= r.left as f64 && p.x < r.right as f64 && p.y >= r.top as f64 && p.y < r.bottom as f64
}
// Converte dois cantos em retângulo normalizado.
pub fn area(a: Point, b: Point) -> BoxF {
    rect(
        a.x.min(b.x) as f32,
        a.y.min(b.y) as f32,
        (a.x - b.x).abs() as f32,
        (a.y - b.y).abs() as f32,
    )
}
// Extrai as quatro alças do retângulo.
pub fn corners(r: BoxF) -> [Point; 4] {
    [
        (r.left, r.top),
        (r.right, r.top),
        (r.right, r.bottom),
        (r.left, r.bottom),
    ]
    .map(|(x, y)| Point::new(x as f64, y as f64))
}
#[derive(Default, PartialEq, Clone, Copy)]
pub enum Tool {
    #[default]
    Select,
    Hand,
    Pin,
    Cord,
    Text,
    Note,
    Line,
    Arrow,
    Pen,
    Marker,
    Eraser,
}
pub struct Zoom {
    pub centers: Option<(Point, Point)>,
    pub from: f64,
    pub to: f64,
    pub at: Point,
    pub time: Instant,
}
#[derive(serde::Serialize, serde::Deserialize, Clone)]
#[serde(default)]
pub struct Settings {
    pub recent: Vec<crate::model::Ink>,
    pub vector_colors: [crate::model::Ink; 2],
    // Preferências locais, independentes do arquivo do quadro.
    pub discord: bool,
    pub discord_title: bool,
    pub ui_percent: u32,
    // O campo original continua lendo o pontilhado das preferências antigas.
    pub claro: bool,
    pub fechar_direita: bool,
    pub categorias: [bool;3],
    pub fundos: std::collections::HashMap<String,crate::model::Ink>,
    pub grid: bool,
    pub linhas: bool,
    pub cores_quadro: [crate::model::Ink; 2],
    pub grain: bool,
    pub physics: bool,
    // Cada sessão começa com barbante, sem alterar conexões salvas.
    #[serde(skip)]
    pub rope: bool,
    pub pin: crate::model::Pin,
    pub tips: bool,
    pub dicas_animadas: bool,
    pub animacoes: bool,
    pub cursor_personalizado: bool,
    pub cursor_icone: u8,
    pub cursor_cor: u32,
    pub fade: bool,
    pub intensity: u8,
}
impl Default for Settings {
    // Define os valores iniciais compatíveis com o formato.
    fn default() -> Self {
        Self {
            recent: vec![],
            vector_colors: [crate::model::Ink { rgb: 0xffffff, alpha: 1. }; 2],
            discord: false,
            discord_title: false,
            ui_percent: 100,
            claro: false,
            fechar_direita:false,
            categorias: [true;3], fundos: Default::default(),
            grid: false,
            linhas: false,
            cores_quadro: [crate::model::Ink { rgb:0, alpha:1. },crate::model::Ink { rgb:0x191919, alpha:1. }],
            grain: true,
            physics: true,
            rope: true,
            pin: Default::default(),
            tips: true,
            dicas_animadas:true, animacoes:true, cursor_personalizado:false, cursor_icone:5, cursor_cor:0xffffff,
            fade: true,
            intensity: 75,
        }
    }
}
pub struct Theme {
    factory: IDWriteFactory,
    formats: Vec<IDWriteTextFormat>,
}
impl Theme {
    // Inicializa o tipo com os parâmetros de origem.
    pub fn new() -> anyhow::Result<Self> {
        unsafe {
            let f: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let mut formats = vec![];
            for (size, weight) in [
                (13., 400),
                (14., 600),
                (26., 600),
                (32., 400),
                (12., 400),
                (16., 500),
                (13., 400), // Valor numérico entre os controles de espessura.
                (12., 400), // Avisos e caminhos longos aceitam quebra de linha.
            ] {
                let fmt = f.CreateTextFormat(
                    w!("Segoe UI Variable"),
                    None,
                    DWRITE_FONT_WEIGHT(weight),
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    w!("pt-BR"),
                )?;
                fmt.SetWordWrapping(if formats.len()==7 {DWRITE_WORD_WRAPPING_WRAP} else {DWRITE_WORD_WRAPPING_NO_WRAP})?;
                fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                if formats.len() == 6 {
                    fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
                }
                formats.push(fmt);
            }
            Ok(Self { factory: f, formats })
        }
    }
    // O DirectWrite resolve a família na coleção instalada no Windows.
    pub fn font_sample(&self,g:&Graphics,name:&str,r:BoxF) {
        unsafe {
            let family=windows::core::HSTRING::from(name);
            if let Ok(fmt)=self.factory.CreateTextFormat(&family,None,DWRITE_FONT_WEIGHT_NORMAL,DWRITE_FONT_STYLE_NORMAL,DWRITE_FONT_STRETCH_NORMAL,15.,w!("pt-BR")) {
                let _=fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
                let _=fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
                g.brush.SetColor(&rgb(g.ui(0xfafafa)));
                g.context.DrawText(&name.encode_utf16().collect::<Vec<_>>(),&fmt,&r,&g.brush,D2D1_DRAW_TEXT_OPTIONS_CLIP,DWRITE_MEASURING_MODE_NATURAL);
            } else {self.text(g,name,r,0,0xfafafa)}
        }
    }
    // Inclui espaços finais ao medir o avanço do cursor no nome.
    pub fn name_width(&self,units:&[u16])->f32 {
        unsafe {
            let mut m=DWRITE_TEXT_METRICS::default();
            if let Ok(layout)=self.factory.CreateTextLayout(units,&self.formats[1],8192.,42.) {
                let _=layout.GetMetrics(&mut m);
            }
            m.widthIncludingTrailingWhitespace
        }
    }
    // Mede a dica com a mesma fonte centralizada usada no desenho.
    pub fn hint_width(&self, label: &str) -> Option<f32> {
        let units: Vec<_> = label.encode_utf16().collect();
        unsafe {
            let layout = self.factory.CreateTextLayout(&units, &self.formats[6], 2048., 32.).ok()?;
            let mut metrics = DWRITE_TEXT_METRICS::default();
            layout.GetMetrics(&mut metrics).ok()?;
            Some(metrics.width.ceil() + 24.)
        }
    }
    // Desenha o texto no estilo solicitado.
    pub fn text(&self, g: &Graphics, s: &str, r: BoxF, i: usize, c: u32) {
        unsafe {
            g.brush.SetColor(&rgb(g.ui(c)));
            g.context.DrawText(
                &s.encode_utf16().collect::<Vec<_>>(),
                &self.formats[i],
                &r,
                &g.brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }
}
impl Graphics {
    // Desenha o retângulo arredondado.
    pub fn hover_round(&self,b:BoxF) {
        unsafe {
            let rr=D2D1_ROUNDED_RECT {rect:b,radiusX:9.,radiusY:9.};
            let tom=if self.claro.get(){0.}else{1.};
            self.brush.SetColor(&color(tom,tom,tom,0.07));
            self.context.FillRoundedRectangle(&rr,&self.brush);
        }
    }
    pub fn round(&self, r: BoxF, radius: f32, c: u32, border: u32) {
        self.round_raw(r,radius,self.ui(c),self.ui(border));
    }
    // Amostras preservam os valores originais, inclusive branco e preto.
    pub fn round_raw(&self, r: BoxF, radius: f32, c: u32, border: u32) {
        unsafe {
            let rr = D2D1_ROUNDED_RECT {
                rect: r,
                radiusX: radius,
                radiusY: radius,
            };
            self.brush.SetColor(&rgb(c));
            self.context.FillRoundedRectangle(&rr, &self.brush);
            if border != 0 {
                self.brush.SetColor(&rgb(border));
                self.context
                    .DrawRoundedRectangle(&rr, &self.brush, 1., None);
            }
        }
    }
    // Separação de grupos na escala lógica das barras.
    pub fn divider(&self, x: f32, top: f32, h: f32) {
        self.fill(rect(x, top + h * 0.2, 1., h * 0.6), rgb(self.ui(0x262626)));
    }
    // Desenha o fundo do painel com granulação opcional.
    pub fn panel(&self, r: BoxF, grain: bool) {
        self.panel_radius(r, grain, 10.);
    }
    // O granulado acompanha o contorno, inclusive no indicador circular.
    pub fn panel_radius(&self, r: BoxF, grain: bool, radius: f32) {
        self.round(r, radius, 0x101010, 0x262626);
        let claro = self.claro.get();
        if grain
            && let Some(brush) = self.grain[claro as usize].get_or_init(|| {
                let mut n = 23u32;
                let mut bytes = vec![0; 128 * 128 * 4];
                for pixel in bytes.chunks_exact_mut(4) {
                    n = n.wrapping_mul(1664525).wrapping_add(1013904223);
                    if n >> 16 < 7282 {
                        // Branco sobre cinza-claro arredondava para o mesmo pixel. O alfa é igual nos dois temas.
                        pixel.copy_from_slice(&if claro { [0, 0, 0, 4] } else { [4; 4] });
                    }
                }
                let tex = self
                    .upload(&crate::media::Pixels {
                        bytes,
                        w: 128,
                        h: 128,
                        original: Point::new(128., 128.),
                    })
                    .ok()?;
                let props = D2D1_BITMAP_BRUSH_PROPERTIES1 {
                    extendModeX: D2D1_EXTEND_MODE_WRAP,
                    extendModeY: D2D1_EXTEND_MODE_WRAP,
                    interpolationMode: D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                };
                unsafe {
                    self.context
                        .CreateBitmapBrush(&tex, Some(&props), None)
                        .ok()
                }
            })
        {
            let rr = D2D1_ROUNDED_RECT {
                rect: rect(
                    r.left + 2.,
                    r.top + 2.,
                    r.right - r.left - 4.,
                    r.bottom - r.top - 4.,
                ),
                radiusX: radius - 2.,
                radiusY: radius - 2.,
            };
            unsafe {
                self.context.FillRoundedRectangle(&rr, brush);
            }
        }
    }
    pub fn amostra_cor(&self, x: f32, y: f32, raio: f32, cor: u32) {
        if self.claro.get() {
            self.dot(x, y, raio + 1., 0xaaaaaa);
        }
        self.dot(x, y, raio, cor);
    }
    // Desenha um marcador circular.
    pub fn dot(&self, x: f32, y: f32, r: f32, c: u32) {
        self.dot_alpha(x,y,r,rgb(c));
    }
    pub fn color_ring(&self,x:f32,y:f32){
        for (radius,tint) in [(5.5,0xffffff),(4.5,0x101010)]{
            unsafe {
                self.brush.SetColor(&rgb(tint));
                self.context.DrawEllipse(&D2D1_ELLIPSE{point:Vector2{X:x,Y:y},radiusX:radius,radiusY:radius},&self.brush,1.,None);
            }
        }
    }
    pub fn dot_alpha(&self,x:f32,y:f32,r:f32,c:windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F){
        unsafe {
            self.brush.SetColor(&c);
            self.context.FillEllipse(
                &D2D1_ELLIPSE {
                    point: Vector2 { X: x, Y: y },
                    radiusX: r,
                    radiusY: r,
                },
                &self.brush,
            );
        }
    }
}
#[path = "interface_icones.rs"]
mod icons;

// Dica reutilizável sem temporizador periódico. Só acorda uma vez após o repouso.
#[derive(Default)]
pub struct Tip {
    saiu: Option<Instant>,
    since: Option<Instant>,
    pub visible: bool,
}
#[cfg(test)]
#[test]
fn dicas_em_sequencia() {
    let mut t = Tip::default();
    t.motion(true);
    assert!(!t.ready());
    t.since = Some(Instant::now() - std::time::Duration::from_millis(500));
    assert!(t.ready());
    t.motion(false);
    t.motion(true);
    assert!(t.visible);
    t.motion(false);
    t.saiu = Some(Instant::now() - std::time::Duration::from_secs(1));
    t.motion(true);
    assert!(!t.visible);
}
impl Tip {
    pub fn motion(&mut self, active: bool) {
        // Atravessar a folga entre botões mantém a leitura imediata.
        if !active {
            if self.visible { self.saiu = Some(Instant::now()); }
            self.visible = false;
            self.since = None;
        } else if self.visible || self.saiu.take().is_some_and(|t| t.elapsed().as_millis() < 300) {
            self.visible = true;
            self.since = None;
        } else {
            self.since.get_or_insert_with(Instant::now);
        }
    }
    pub fn delay(&self) -> u32 {
        self.since.map_or(u32::MAX, |t| {
            500u32.saturating_sub(t.elapsed().as_millis().min(500) as u32)
        })
    }
    pub fn ready(&mut self) -> bool {
        if self.delay() == 0 {
            self.visible = true;
            self.since = None;
            true
        } else {
            false
        }
    }
}
