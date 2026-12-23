//! Layout DirectWrite em coordenadas do quadro. Zoom e translação não recompõem linhas.
use super::*;
use crate::{model::Ink, rich::RichText};
use std::cell::RefCell;
use windows::{
    Win32::Graphics::{Direct2D::*, DirectWrite::*},
    core::{BOOL, PCWSTR, w},
};
use windows_numerics::{Matrix3x2, Vector2};
pub(super) const PAD: f32 = 12.;
// Margem menor nas caixas novas, mantendo o desenho dos documentos antigos.
pub(super) fn padding(t: &RichText) -> f32 {
    if t.auto_size == 0 { PAD } else { 4. }
}
// Reserva a margem vermelha no desenho e nos testes de posição do cursor.
pub(super) fn left(t: &RichText) -> f32 {
    if t.note == 3 { 40. } else { padding(t) }
}
// A pauta e o DirectWrite usam a mesma métrica, mesmo com fontes ampliadas.
pub(super) fn ruling(t: &RichText) -> (f32, f32) {
    let em = t.runs.iter().map(|s| s.style.size).max().unwrap_or(22) as f32;
    let step = (em * 1.36).max(8.).round();
    (step, (step * 0.8).round())
}
struct Cached {
    source: Arc<RichText>,
    altura: f32,
    width: f32,
    layout: IDWriteTextLayout,
}
pub(super) struct Typeset {
    factory: IDWriteFactory,
    format: IDWriteTextFormat,
    pub fonts: Vec<String>,
    names: BTreeSet<String>,
    cache: RefCell<HashMap<Id, Cached>>,
}
// Combina cor e opacidade no formato Direct2D.
fn rgba(ink: Ink) -> Common::D2D1_COLOR_F {
    let mut c = rgb(ink.rgb);
    c.a = ink.alpha;
    c
}
impl Typeset {
    // Inicializa o tipo com os parâmetros de origem.
    pub fn new() -> Result<Self> {
        unsafe {
            let factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let format = factory.CreateTextFormat(
                w!("Segoe UI"),
                None,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                22.,
                w!("pt-BR"),
            )?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_EMERGENCY_BREAK)?;
            let mut me = Self {
                factory,
                format,
                fonts: vec![],
                names: BTreeSet::new(),
                cache: Default::default(),
            };
            me.refresh()?;
            Ok(me)
        }
    }
    // Recarrega os dados locais para exibição.
    pub fn refresh(&mut self) -> Result<()> {
        unsafe {
            let mut system = None;
            self.factory.GetSystemFontCollection(&mut system, true)?;
            let system =
                system.ok_or_else(|| anyhow::anyhow!("Catálogo de fontes indisponível"))?;
            let mut fonts = vec![];
            let mut names = BTreeSet::new();
            for i in 0..system.GetFontFamilyCount() {
                let Ok(family) = system.GetFontFamily(i).and_then(|f| f.GetFamilyNames()) else {
                    continue;
                };
                for j in 0..family.GetCount() {
                    let Ok(n) = family.GetStringLength(j) else {
                        continue;
                    };
                    let mut buf = vec![0; n as usize + 1];
                    if family.GetString(j, &mut buf).is_err() {
                        continue;
                    }
                    let s = String::from_utf16_lossy(&buf[..n as usize]);
                    names.insert(s.to_lowercase());
                    if j == 0 {
                        fonts.push(s);
                    }
                }
            }
            fonts.sort_by_cached_key(|s| s.to_lowercase());
            self.fonts = fonts;
            self.names = names;
            self.clear();
            Ok(())
        }
    }
    // Descarta dados transitórios para evitar reutilização indevida.
    pub fn clear(&mut self) {
        self.cache.get_mut().clear();
    }
    // Descarta layouts de elementos removidos.
    pub fn prune(&mut self, b: &Board) {
        if self.cache.get_mut().len() > b.images.len() + 32 {
            let ids: BTreeSet<_> = b.images.iter().map(|i| i.id).collect();
            self.cache.get_mut().retain(|k, _| ids.contains(k));
        }
    }
    // Escolhe a família instalada ou a prévia Arial.
    pub fn resolve<'a>(&self, family: &'a str) -> &'a str {
        if self.names.contains(&family.to_lowercase()) {
            family
        } else {
            "Arial"
        }
    }
    // Obtém o layout e reaproveita a composição quando possível.
    pub fn layout(&self, g: &Graphics, i: &Image) -> Option<IDWriteTextLayout> {
        let text = i.text.as_ref()?;
        let altura=if i.polaroid(){i.altura_texto() as f32}else{0.};
        let width = if i.polaroid(){(i.size.x as f32*0.92).max(1.)}else{(i.size.x as f32 - padding(text) - left(text)).max(1.)};
        let mut cache = self.cache.borrow_mut();
        if let Some(c) = cache.get(&i.id)
            && c.width == width && c.altura==altura
            && Arc::ptr_eq(&c.source, text)
        {
            return Some(c.layout.clone());
        }
        let layout = self.build(g, text, width).ok()?;
        // Ajusta apenas o layout em cache, preservando os tamanhos e estilos do documento.
        if altura>0. {
            let cabe=|| unsafe {
                let mut m=DWRITE_TEXT_METRICS::default();
                layout.GetMetrics(&mut m).is_ok() && m.height<=altura*0.9 && m.width<=width+0.01
            };
            if !cabe(){
                let aplicar=|fator:f32|->Option<()>{
                    let mut inicio=0;
                    for run in &text.runs {
                        let faixa=DWRITE_TEXT_RANGE{startPosition:inicio,length:run.len.max(1)};
                        unsafe { layout.SetFontSize((run.style.size as f32*fator).max(0.1),faixa).ok()?; }
                        inicio+=run.len;
                    }
                    Some(())
                };
                let (mut baixo,mut alto)=(0.,1.);
                for _ in 0..12 {
                    let meio=(baixo+alto)*0.5;
                    aplicar(meio)?;
                    if cabe(){baixo=meio}else{alto=meio}
                }
                aplicar(baixo)?;
            }
        }
        cache.insert(
            i.id,
            Cached {
                source: text.clone(), altura,
                width,
                layout: layout.clone(),
            },
        );
        Some(layout)
    }
    // Mede o conteúdo usando as mesmas fontes e estilos da renderização.
    pub(super) fn measure(&self, g: &Graphics, t: &RichText, width: f64) -> Option<Point> {
        let pad = padding(t);
        let auto = t.auto_size == 1;
        let l = self
            .build(
                g,
                t,
                if auto {
                    1_000_000.
                } else {
                    (width as f32 - pad * 2.).max(1.)
                },
            )
            .ok()?;
        let mut m = DWRITE_TEXT_METRICS::default();
        unsafe {
            l.GetMetrics(&mut m).ok()?;
        }
        let w = if auto && t.text.is_empty() {
            112.
        } else if auto {
            (m.widthIncludingTrailingWhitespace + pad * 2. + 2.)
                .ceil()
                .max(18.) as f64
        } else {
            width
        };
        Some(Point::new(
            w,
            (m.height + pad * 2. + 2.).ceil().max(20.) as f64,
        ))
    }
    // Converte os trechos e a largura em layout DirectWrite.
    fn build(&self, g: &Graphics, r: &RichText, width: f32) -> Result<IDWriteTextLayout> {
        unsafe {
            let units: Vec<_> = r.text.encode_utf16().collect();
            let l = self
                .factory
                .CreateTextLayout(&units, &self.format, width, 10_000_000.)?;
            if r.note == 3 {
                let (step, base) = ruling(r);
                l.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, step, base)?;
            }
            if r.auto_size == 1 {
                l.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            }
            l.SetTextAlignment(if r.justified {
                DWRITE_TEXT_ALIGNMENT_JUSTIFIED
            } else {
                [
                    DWRITE_TEXT_ALIGNMENT_LEADING,
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                    DWRITE_TEXT_ALIGNMENT_TRAILING,
                ][r.align as usize]
            })?;
            let mut start = 0;
            for run in &r.runs {
                let s = &run.style;
                let range = DWRITE_TEXT_RANGE {
                    startPosition: start,
                    length: run.len.max(1),
                };
                start += run.len;
                let name: Vec<_> = self.resolve(&s.family).encode_utf16().chain([0]).collect();
                l.SetFontFamilyName(PCWSTR(name.as_ptr()), range)?;
                l.SetFontSize(s.size as f32, range)?;
                l.SetFontWeight(
                    if s.bold {
                        DWRITE_FONT_WEIGHT_BOLD
                    } else {
                        DWRITE_FONT_WEIGHT_NORMAL
                    },
                    range,
                )?;
                l.SetFontStyle(
                    if s.italic {
                        DWRITE_FONT_STYLE_ITALIC
                    } else {
                        DWRITE_FONT_STYLE_NORMAL
                    },
                    range,
                )?;
                l.SetUnderline(s.underline || s.link.is_some(), range)?;
                l.SetStrikethrough(s.strike, range)?;
                let ink = s.ink;
                let brush = g.context.CreateSolidColorBrush(&rgba(ink), None)?;
                l.SetDrawingEffect(&brush, range)?;
            }
            Ok(l)
        }
    }
}
// Localiza o cursor no layout pela posição UTF-16.
pub(super) fn caret(l: &IDWriteTextLayout, at: usize) -> (f32, f32, f32) {
    let (mut x, mut y) = (0., 0.);
    let mut m = DWRITE_HIT_TEST_METRICS::default();
    unsafe {
        let _ = l.HitTestTextPosition(at as u32, false, &mut x, &mut y, &mut m);
    }
    (x, y, m.height.max(1.))
}
// Converte um ponto em índice de texto e alvo de link.
pub(super) fn locate(l: &IDWriteTextLayout, x: f32, y: f32) -> (usize, Option<usize>) {
    let (mut trailing, mut inside) = (BOOL(0), BOOL(0));
    let mut m = DWRITE_HIT_TEST_METRICS::default();
    unsafe {
        if l.HitTestPoint(x, y, &mut trailing, &mut inside, &mut m)
            .is_err()
        {
            return (0, None);
        }
    }
    let start = m.textPosition as usize;
    (
        start
            + if trailing.as_bool() {
                m.length as usize
            } else {
                0
            },
        inside.as_bool().then_some(start),
    )
}
// Mantém o cursor e a seleção no mesmo lugar da legenda centralizada.
pub(super) fn margem_x(i:&Image)->f32 {
    if i.polaroid(){i.size.x as f32*0.04}else{left(i.text.as_ref().unwrap())}
}
pub(super) fn margem_y(i:&Image,l:&IDWriteTextLayout)->f32 {
    if !i.polaroid(){return padding(i.text.as_ref().unwrap())}
    let mut m=DWRITE_TEXT_METRICS::default();
    unsafe {let _=l.GetMetrics(&mut m);}
    ((i.altura_texto() as f32-m.height)*0.5).max(0.)
}
// Calcula o deslocamento máximo da rolagem.
pub(super) fn limit(l: &IDWriteTextLayout, i: &Image) -> f32 {
    let mut m = DWRITE_TEXT_METRICS::default();
    unsafe {
        let _ = l.GetMetrics(&mut m);
    }
    (m.height + 2. * margem_y(i,l) - i.altura_texto() as f32).max(0.)
}
impl App {
    // Atualiza o catálogo do Windows e a lista de ausências.
    pub fn refresh_fonts(&mut self) {
        if let Err(e) = self.typeset.refresh() {
            self.error(e)
        }
        self.check_fonts();
    }
    // Identifica famílias ausentes sem alterar os trechos.
    pub(super) fn check_fonts(&mut self) {
        let missing: BTreeSet<_> = self
            .board()
            .images
            .iter()
            .filter_map(|i| i.text.as_ref())
            .flat_map(|t| &t.runs)
            .map(|r| r.style.family.clone())
            .filter(|s| self.typeset.resolve(s) != s.as_ref())
            .collect();
        self.missing = if missing.is_empty() {
            None
        } else {
            Some(format!(
                "Fontes ausentes · {}   —   prévia em Arial",
                missing.into_iter().collect::<Vec<_>>().join(", ")
            ))
        };
    }
    // Recorta e desenha texto, seleção e cursor na caixa.
    // Geometria comum ao editor, miniaturas e exportação.
    pub(super) fn moldura_foto(&self,i:&Image,r:BoxF)->BoxF {
        if !i.polaroid(){return r}
        let g=&self.graphics;
        let mut tinta=rgba(i.text.as_ref().unwrap().background);
        tinta.a*=i.opacity;
        let dx=(r.right-r.left)*0.04;
        let dy=(r.bottom-r.top)*0.04;
        g.fill(r,tinta);
        let foto=rect(r.left+dx,r.top+dy,r.right-r.left-2.*dx,r.bottom-r.top-6.*dy);
        // Microrrelevo do acabamento acetinado. A mesma matriz acompanha a foto em cada bloco do PNG.
        if tinta.a>0. && let Some(pincel)=g.textura_foto.get_or_init(|| {
            let mut n=0x52a83f17u32;
            let mut relevo=[0i16;128*128];
            for h in &mut relevo {
                n^=n<<13; n^=n>>17; n^=n<<5;
                *h=(n>>24) as i16;
            }
            let mut bytes=Vec::with_capacity(128*128*4);
            for (k,&h) in relevo.iter().enumerate(){
                // Pares de luz e sombra simulam pequenos grãos sem fibras nem pautas.
                let d=h-relevo[(k+128*128-129)%(128*128)];
                let a=(d.unsigned_abs()/16) as u8;
                let c=if d>0 {a}else{0};
                bytes.extend_from_slice(&[c,c,c,a]);
            }
            let tex=g.upload(&crate::media::Pixels{bytes,w:128,h:128,original:Point::new(128.,128.)}).ok()?;
            let props=D2D1_BITMAP_BRUSH_PROPERTIES1 {
                extendModeX:D2D1_EXTEND_MODE_WRAP,extendModeY:D2D1_EXTEND_MODE_WRAP,
                interpolationMode:D2D1_INTERPOLATION_MODE_LINEAR,
            };
            unsafe {g.context.CreateBitmapBrush(&tex,Some(&props),None).ok()}
        }) {
            let escala=(r.right-r.left)/i.size.x as f32;
            unsafe {
                pincel.SetOpacity(tinta.a*((escala-0.2)*2.).clamp(0.,1.));
                pincel.SetTransform(&Matrix3x2{M11:escala,M22:escala,M31:r.left,M32:r.top,..Default::default()});
                // Só a moldura recebe textura, inclusive quando a imagem tem transparência.
                for faixa in [
                    rect(r.left,r.top,r.right-r.left,dy),
                    rect(r.left,foto.bottom,r.right-r.left,r.bottom-foto.bottom),
                    rect(r.left,foto.top,dx,foto.bottom-foto.top),
                    rect(foto.right,foto.top,dx,foto.bottom-foto.top),
                ] {g.context.FillRectangle(&faixa,pincel);}
            }
        }
        // Filete na margem interna do papel, uniforme nos quatro lados da foto.
        let espessura=((r.right-r.left)/i.size.x as f32).min(dx.min(dy)*0.12);
        if espessura>0. && tinta.a>0. {
            let mut filete=rgb(0x202020);
            filete.a=0.25*tinta.a;
            let meio=espessura*0.5;
            g.outline(rect(foto.left-meio,foto.top-meio,
                foto.right-foto.left+espessura,foto.bottom-foto.top+espessura),filete,espessura);
        }
        foto
    }
    pub(super) fn draw_text_box(&self, i: &Image, r: BoxF) {
        self.draw_caption(i, r, (self.camera.zoom / self.ui_scale) as f32, self.screen_frame(i), false);
    }

    // Miniatura e editor compartilham métricas, estilos e quebras de linha.
    pub(super) fn draw_caption(&self, i: &Image, r: BoxF, z: f32, frame: Frame, mini: bool) {
        let Some(text) = &i.text else { return };
        let mut r=r;
        if i.polaroid(){r.top+=0.8*(r.bottom-r.top);}
        let g = &self.graphics;
        let Some(l) = self.typeset.layout(g, i) else { return };
        let pad = margem_y(i,&l);
        let edit = self.writing.as_ref().filter(|w| !mini && w.id == i.id);
        let max = if edit.is_some() { limit(&l, i) } else { 0. };
        let scroll = edit.map_or(0., |w| w.scroll.min(max));
        if text.note != 0 {
            self.draw_note_paper(text, r, frame, z, scroll);
        } else if !i.polaroid() && text.background.alpha > 0. {
            g.fill(r, rgba(text.background));
        }
        let w = i.size.x as f32;
        let h = i.altura_texto() as f32;
        unsafe {
            // Um recorte alinhado aos eixos deixaria vazar texto nos cantos girados.
            let rotated = i.angle() != 0.;
            if rotated {
                use std::mem::ManuallyDrop;
                use windows::core::Interface;
                let Ok(mask) = g
                    .context
                    .GetFactory()
                    .and_then(|factory| factory.CreateRectangleGeometry(&r))
                    .and_then(|geo| geo.cast::<ID2D1Geometry>())
                else {
                    return;
                };
                let mut params = D2D1_LAYER_PARAMETERS1 {
                    contentBounds: r,
                    opacity: 1.,
                    geometricMask: ManuallyDrop::new(Some(mask)),
                    maskTransform: Matrix3x2 {
                        M11: 1.,
                        M22: 1.,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                g.context.PushLayer(&params, None);
                ManuallyDrop::drop(&mut params.geometricMask);
            } else {
                g.context
                    .PushAxisAlignedClip(&r, D2D1_ANTIALIAS_MODE_ALIASED);
            }
            let mut old = Matrix3x2::default();
            g.context.GetTransform(&mut old);
            g.context.SetTransform(&Matrix3x2 {
                M11: z * old.M11,
                M12: z * old.M12,
                M21: z * old.M21,
                M22: z * old.M22,
                M31: r.left * old.M11 + r.top * old.M21 + old.M31,
                M32: r.left * old.M12 + r.top * old.M22 + old.M32,
            });
            let origin = Vector2 {
                X: margem_x(i),
                Y: pad - scroll,
            };
            if let Some(e) = edit {
                let range = e.doc.range();
                if !range.is_empty() {
                    let mut count = 0;
                    let mut hits =
                        vec![DWRITE_HIT_TEST_METRICS::default(); range.len().min(1024) + 1];
                    let get = |hits: &mut Vec<_>, count: &mut u32| {
                        l.HitTestTextRange(
                            range.start as u32,
                            range.len() as u32,
                            origin.X,
                            origin.Y,
                            Some(hits),
                            count,
                        )
                    };
                    let mut ok = get(&mut hits, &mut count).is_ok();
                    if !ok && count as usize > hits.len() {
                        hits.resize(count as usize, Default::default());
                        ok = get(&mut hits, &mut count).is_ok();
                    }
                    if ok {
                        for m in &hits[..count as usize] {
                            g.fill(
                                rect(m.left, m.top, m.width.max(2.), m.height),
                                color(0.28, 0.51, 0.95, 0.52),
                            );
                        }
                    }
                }
            }
            g.brush.SetColor(&rgb(0xffffff));
            g.context.DrawTextLayout(
                origin,
                &l,
                &g.brush,
                D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
            );
            if let Some(e) = edit {
                let (x, y, height) = caret(&l, e.doc.caret);
                let c = if text.background.alpha > 0.6 && (text.background.rgb >> 16) > 150 {
                    0x141414
                } else {
                    0xffffff
                };
                g.fill(rect(x + origin.X, y + origin.Y, 1.5 / z, height), rgb(c));
                if max > 0. {
                    let bh = (h * h / (h + max)).max(8.).min(h);
                    g.fill(
                        rect(w - 5., (h - bh) * scroll / max, 3., bh),
                        color(0.6, 0.6, 0.6, 0.8),
                    );
                }
            }
            g.context.SetTransform(&old);
            if rotated {
                g.context.PopLayer();
            } else {
                g.context.PopAxisAlignedClip();
            }
        }
    }
}
