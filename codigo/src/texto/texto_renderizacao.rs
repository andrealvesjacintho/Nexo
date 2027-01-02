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
pub(super) fn left(t: &RichText, lado: f32) -> f32 {
    if t.note == 3 { 40. * (lado / 220.) } else { padding(t) }
}
// A pauta e o DirectWrite usam a mesma métrica, mesmo com fontes ampliadas.
pub(super) fn ruling(t: &RichText) -> (f32, f32) {
    let em = t.runs.iter().map(|s| s.style.size).max().unwrap_or(22) as f32;
    let step = (em * 1.36).max(8.).round();
    (step, (step * 0.8).round())
}
// DirectWrite define alinhamento por layout. Só separamos linhas quando divergem.
struct Trecho {
    tarefas: Vec<(f32,f32,f32,bool,Ink)>,
    inicio: usize, fim: usize, topo: f32, altura: f32, layout: IDWriteTextLayout,
}
#[derive(Clone)]
pub(super) struct Composicao {
    partes: std::rc::Rc<Vec<Trecho>>,
    altura: f32,
    largura: f32,
    largura_espacos: f32,
}
struct Cached {
    source: Arc<RichText>,
    altura: f32,
    width: f32,
    layout: Composicao,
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
    #[cfg(test)]
    // Oculta uma família no teste sem desinstalá-la.
    pub fn simulate_missing(&mut self, name: &str) {
        self.names.remove(&name.to_lowercase());
        self.clear();
    }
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
    pub fn layout(&self, g: &Graphics, i: &Image) -> Option<Composicao> {
        let text = i.text.as_ref()?;
        let altura=if i.polaroid(){i.altura_texto() as f32}else{0.};
        let width = if i.polaroid(){(i.size.x as f32*0.92).max(1.)}else{(i.size.x as f32 - padding(text) - margem_x(i)).max(1.)};
        let mut cache = self.cache.borrow_mut();
        if let Some(c) = cache.get(&i.id)
            && c.width == width && c.altura==altura
            && Arc::ptr_eq(&c.source, text)
        {
            return Some(c.layout.clone());
        }
        let mut layout = self.build(g, text, width, 1.).ok()?;
        // Legendas de Polaroid encolhem sem alterar os estilos persistidos.
        if altura>0. && (layout.altura>altura*0.9 || layout.largura>width+0.01) {
            let (mut baixo,mut alto)=(0.,1.);
            for _ in 0..12 {
                let meio=(baixo+alto)*0.5;
                let tentativa=self.build(g,text,width,meio).ok()?;
                if tentativa.altura<=altura*0.9 && tentativa.largura<=width+0.01 {
                    baixo=meio;
                } else { alto=meio; }
            }
            layout=self.build(g,text,width,baixo).ok()?;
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
                }, 1.,
            )
            .ok()?;
        let w = if auto && t.text.is_empty() {
            112.
        } else if auto {
            (l.largura_espacos + pad * 2. + 2.)
                .ceil()
                .max(18.) as f64
        } else {
            width
        };
        Some(Point::new(
            w,
            (l.altura + pad * 2. + 2.).ceil().max(20.) as f64,
        ))
    }
    // Converte os trechos e a largura em layout DirectWrite.
    fn build(&self, g: &Graphics, r: &RichText, width: f32, escala: f32) -> Result<Composicao> {
        let texto: Vec<_> = r.text.encode_utf16().collect();
        let mut partes = Vec::new();
        let (mut altura, mut largura, mut largura_espacos) = (0f32,0f32,0f32);
        let (mut inicio,mut indice,mut primeiro) = (0usize,0usize,0usize);
        let mut linhas = texto.split(|&u| u==10);
        for n in 0..r.alinhamentos.len().max(1) {
            let units = if r.alinhamentos.is_empty() {texto.as_slice()} else {linhas.next().unwrap_or_default()};
            let alinhamento = r.alinhamentos.get(n).copied().unwrap_or(if r.justified {3} else {r.align});
            let fim = inicio + units.len();
            while indice+1<r.runs.len() && primeiro+r.runs[indice].len as usize<=inicio {
                primeiro+=r.runs[indice].len as usize;
                indice+=1;
            }
            unsafe {
            // Um espaço tipográfico mantém o índice UTF-16 e evita o emoji colorido sob a caixa.
            let mut reserva=Vec::new();
            let visual=if units.contains(&0x2610) || units.contains(&0x2611) {
                reserva.extend_from_slice(units);
                for (k,u) in reserva.iter_mut().enumerate() {
                    if matches!(*u,0x2610|0x2611) && (k==0 || units[k-1]==10) && units.get(k+1)==Some(&32) {
                        *u=0x2003;
                    }
                }
                reserva.as_slice()
            } else {units};
            let l = self
                .factory
                .CreateTextLayout(visual, &self.format, width, 10_000_000.)?;
            if r.note == 3 {
                let (step, base) = ruling(r);
                l.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, step, base)?;
            }
            if r.auto_size == 1 {
                l.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            }
            l.SetTextAlignment(if alinhamento==3 {
                DWRITE_TEXT_ALIGNMENT_JUSTIFIED
            } else {
                [
                    DWRITE_TEXT_ALIGNMENT_LEADING,
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                    DWRITE_TEXT_ALIGNMENT_TRAILING,
                ][alinhamento as usize]
            })?;
            // Mantém os caracteres salvos e a área de clique do DirectWrite.
            let tem_lista=units.contains(&0x2610) || units.contains(&0x2611);
            let mut marcadores=Vec::new();
            let mut start = primeiro;
            for run in &r.runs[indice..] {
                let s = &run.style;
                let de = start.max(inicio);
                let ate = (start+run.len as usize).min(fim);
                let range = DWRITE_TEXT_RANGE {
                    startPosition: (de-inicio) as u32,
                    length: (ate-de).max(1) as u32,
                };
                start += run.len as usize;
                let name: Vec<_> = self.resolve(&s.family).encode_utf16().chain([0]).collect();
                l.SetFontFamilyName(PCWSTR(name.as_ptr()), range)?;
                l.SetFontSize((s.size as f32*escala).max(0.1), range)?;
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
                if tem_lista {
                    for k in de..ate {
                        if matches!(texto[k],0x2610|0x2611) && (k==0 || texto[k-1]==10) && texto.get(k+1)==Some(&32) {
                            marcadores.push(((k-inicio) as u32,texto[k]==0x2611,ink));
                        }
                    }
                }
                if start>=fim {break;}
            }
            let mut m=DWRITE_TEXT_METRICS::default();
            l.GetMetrics(&mut m)?;
            // Mede depois de aplicar todas as fontes e alinhamentos, inclusive nas linhas seguintes.
            let mut tarefas=Vec::new();
            if !marcadores.is_empty() {
                for (pos,feito,ink) in marcadores {
                    let mut hit=DWRITE_HIT_TEST_METRICS::default();
                    let (mut x,mut y)=(0.,0.);
                    l.HitTestTextPosition(pos,false,&mut x,&mut y,&mut hit)?;
                    let d=(hit.width*0.87).min(hit.height*0.68);
                    tarefas.push((x+(hit.width-d)*0.5,y+(hit.height-d)*0.5,d,feito,ink));
                }
            }
            partes.push(Trecho{tarefas,inicio,fim,topo:altura,altura:m.height,layout:l});
            altura+=m.height;
            largura=largura.max(m.width);
            largura_espacos=largura_espacos.max(m.widthIncludingTrailingWhitespace);
            inicio=fim+1;
            }
        }
        Ok(Composicao{partes:std::rc::Rc::new(partes),altura,largura,largura_espacos})
    }
}
fn texto_distante(t:&RichText,r:BoxF)->bool {
    !t.text.is_empty() && (r.right-r.left).max(r.bottom-r.top)<=88.
}
// Localiza o cursor no layout pela posição UTF-16.
pub(super) fn caret(l: &Composicao, at: usize) -> (f32, f32, f32) {
    let parte=&l.partes[l.partes.partition_point(|t| t.inicio<=at).saturating_sub(1)];
    let at=at.saturating_sub(parte.inicio);
    let l=&parte.layout;
    let (mut x, mut y) = (0., 0.);
    let mut m = DWRITE_HIT_TEST_METRICS::default();
    unsafe {
        let _ = l.HitTestTextPosition(at as u32, false, &mut x, &mut y, &mut m);
    }
    (x, y + parte.topo, m.height.max(1.))
}
// Converte um ponto em índice de texto e alvo de link.
pub(super) fn locate(l: &Composicao, x: f32, y: f32) -> (usize, Option<usize>) {
    let parte=&l.partes[l.partes.partition_point(|t| t.topo<=y).saturating_sub(1)];
    let y=y-parte.topo;
    let l=&parte.layout;
    let (mut trailing, mut inside) = (BOOL(0), BOOL(0));
    let mut m = DWRITE_HIT_TEST_METRICS::default();
    unsafe {
        if l.HitTestPoint(x, y, &mut trailing, &mut inside, &mut m)
            .is_err()
        {
            return (0, None);
        }
    }
    let start = parte.inicio + m.textPosition as usize;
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
    if i.polaroid(){i.size.x as f32*0.04}else{left(i.text.as_ref().unwrap(), i.size.x.min(i.size.y) as f32)}
}
pub(super) fn margem_y(i:&Image,l:&Composicao)->f32 {
    if !i.polaroid(){return padding(i.text.as_ref().unwrap())}
    ((i.altura_texto() as f32-l.altura)*0.5).max(0.)
}
pub(super) fn limit(l: &Composicao, i: &Image) -> f32 {
    (l.altura + 2. * margem_y(i,l) - i.altura_texto() as f32).max(0.)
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
        if let Some(aviso)=self.missing.clone() {
            self.avisar(aviso,13);
        }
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

    // A prévia não exige criar layouts nem altera os dados usados na exportação.
    fn previa_distante(&self, texto:&RichText, r:BoxF, z:f32, frame:Frame) {
        let g=&self.graphics;
        if texto.note != 0 { self.draw_note_paper(texto,r,frame,z,0.); }
        else if texto.background.alpha>0. {g.fill(r,rgba(texto.background));}
        let margem=left(texto,(r.right-r.left).min(r.bottom-r.top)/z)*z;
        let largura=r.right-r.left-margem-padding(texto)*z;
        if largura<0.5 {return}
        let em=texto.runs[0].style.size as f32*z;
        let mut tinta=rgba(texto.runs[0].style.ink);
        tinta.a*=0.58;
        let passo=(em*1.36).max(1.5);
        let mut y=r.top+padding(texto)*z+passo*0.35;
        let altura=(em*0.36).clamp(0.6,1.8);
        let limite=r.bottom-altura;
        let mut linhas=0;
        for (n,linha) in texto.text.split('\n').enumerate() {
            let mut w=linha.chars().take(8192).count() as f32*em*0.53;
            let a=texto.alinhamentos.get(n).copied().unwrap_or(texto.align);
            loop {
                if y>limite || linhas>=256 {return;}
                let trecho=w.min(largura);
                let x=r.left+margem+(largura-trecho)*if a==1 {0.5} else if a==2 {1.} else {0.};
                if trecho>0. {g.fill(rect(x,y,trecho,altura),tinta);}
                linhas+=1;
                y+=passo;
                w-=trecho;
                if w<=0. {break;}
            }
        }
    }
    // A máscara só atenua os glifos. O papel, a foto e o cursor continuam nítidos.
    fn iniciar_fade(&self,w:f32,h:f32,acima:bool,abaixo:bool) -> windows::core::Result<()> {
        use windows::core::Interface;
        use std::mem::ManuallyDrop;
        let g=&self.graphics;
        let faixa=(22./h.max(1.)).min(0.32);
        let ponto=|position,alpha| Common::D2D1_GRADIENT_STOP{position,color:color(1.,1.,1.,alpha)};
        unsafe {
            let target:ID2D1RenderTarget=g.context.cast()?;
            let stops=target.CreateGradientStopCollection(&[
                ponto(0.,if acima {0.} else {1.}),ponto(faixa,1.),
                ponto(1.-faixa,1.),ponto(1.,if abaixo {0.} else {1.})
            ],D2D1_GAMMA_2_2,D2D1_EXTEND_MODE_CLAMP)?;
            let mascara=target.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint:Vector2{X:0.,Y:0.},endPoint:Vector2{X:0.,Y:h},
            },None,&stops)?;
            let mut p=D2D1_LAYER_PARAMETERS1{contentBounds:rect(0.,0.,w,h),opacity:1.,
                opacityBrush:ManuallyDrop::new(Some(mascara.cast()?)),..Default::default()};
            g.context.PushLayer(&p,None);
            ManuallyDrop::drop(&mut p.opacityBrush);
        }
        Ok(())
    }
    // Miniatura e editor compartilham métricas, estilos e quebras de linha.
    pub(super) fn draw_caption(&self, i: &Image, r: BoxF, z: f32, frame: Frame, mini: bool) {
        let Some(text) = &i.text else { return };
        let mut r=r;
        if i.polaroid(){r.top+=0.8*(r.bottom-r.top);}
        let g = &self.graphics;
        let edit = self.writing.as_ref().filter(|w| !mini && w.id == i.id);
        if !mini && !self.offscreen && edit.is_none() && !i.polaroid()
            && texto_distante(text,r) {
            self.previa_distante(text,r,z,frame);
            return;
        }
        let Some(l) = self.typeset.layout(g, i) else { return };
        let pad = margem_y(i,&l);
        let max = limit(&l, i);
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
            let fade=max>0.5 && !self.offscreen && !mini &&
                self.iniciar_fade(w,h,scroll>0.5,max-scroll>0.5).is_ok();
            for parte in l.partes.iter() {
                if origin.Y+parte.topo>h {break;}
                if origin.Y+parte.topo+parte.altura<0. {continue;}
                let l=&parte.layout;
                let origin=Vector2{X:origin.X,Y:origin.Y+parte.topo};
            if let Some(e) = edit {
                let selecao=e.doc.range();
                let range=selecao.start.saturating_sub(parte.inicio)..selecao.end.min(parte.fim).saturating_sub(parte.inicio);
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
                l,
                &g.brush,
                D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
            );
            // Quadrados arredondados com visto recortado em contraste.
            for &(x,y,d,feito,ink) in &parte.tarefas {
                let (x,y)=(origin.X+x,origin.Y+y);
                let rr=D2D1_ROUNDED_RECT{rect:rect(x,y,d,d),radiusX:d*0.24,radiusY:d*0.24};
                g.brush.SetColor(&rgba(ink));
                if feito {
                    g.context.FillRoundedRectangle(&rr,&g.brush);
                    let mut cor=rgb(super::library::contraste_capa(ink.rgb));
                    cor.a=ink.alpha;
                    let pt=|u:f32,v:f32| Point::new((x+d*u) as _,(y+d*v) as _);
                    g.line(pt(0.19,0.51),pt(0.42,0.73),cor,d*0.13);
                    g.line(pt(0.42,0.73),pt(0.82,0.28),cor,d*0.13);
                    g.dot_alpha(x+d*0.42,y+d*0.73,d*0.065,cor);
                } else {g.context.DrawRoundedRectangle(&rr,&g.brush,d*0.095,None);}
            }
            }
            if fade {g.context.PopLayer();}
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
