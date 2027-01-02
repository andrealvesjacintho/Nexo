// Cores HSV, HEX e opacidade.
use super::*;
use crate::model::Ink;
use std::f32::consts::TAU;
const QUICK: [u32; 8] = [
    0xe12222, 0xff9235, 0xffd247, 0x44c977, 0x3994ff, 0xad72e8, 0xffffff, 0x242426,
];
#[derive(Clone, Copy)]
pub(super) enum Target {
    Coletivo,
    Pins,
    Connection,
    Letters,
    Background,
    Note,
    Vector,
    VectorTool(usize),
    Quadro(usize),
    Pen(usize),
}
pub(super) struct Picker {
    notes: bool,
    pin_changes: (bool,bool),
    target: Target,
    pub(super) r: BoxF,
    wheel: Option<ID2D1Bitmap1>,
    h: f32,
    s: f32,
    v: f32,
    alpha: f32,
    hex: String,
    anchor: usize,
    caret: usize,
    pub(super) drag: u8,
}
// Converte matiz, saturação e brilho em RGB.
pub(super) fn hsv(h: f32, s: f32, v: f32) -> u32 {
    let channel = |n: f32| {
        let k = (n + h * 6.).rem_euclid(6.);
        (255. * v * (1. - s * k.min(4. - k).clamp(0., 1.))).round() as u32
    };
    channel(5.) << 16 | channel(3.) << 8 | channel(1.)
}
// Separa a cor RGB em matiz, saturação e brilho.
pub(super) fn channels(c: u32) -> (f32, f32, f32) {
    let [r, g, b] = [16, 8, 0].map(|n| ((c >> n) & 255u32) as f32 / 255.);
    let v = r.max(g).max(b);
    let d = v - r.min(g).min(b);
    if d == 0. {
        return (0., 0., v);
    }
    let h = if v == r {
        (g - b) / d
    } else if v == g {
        2. + (b - r) / d
    } else {
        4. + (r - g) / d
    };
    ((h / 6.).rem_euclid(1.), d / v, v)
}
// Gera o círculo HSV em pixels com transparência.
fn disc() -> crate::media::Pixels {
    let mut bytes = Vec::with_capacity(320 * 320 * 4);
    for y in 0..320 {
        for x in 0..320 {
            let (x, y) = (x as f32 - 159.5, y as f32 - 159.5);
            let d = x.hypot(y);
            let c = hsv(y.atan2(x) / TAU, (d / 159.).min(1.), 1.);
            let a = (160. - d).clamp(0., 1.);
            for k in [0, 8, 16] {
                bytes.push((((c >> k) & 255) as f32 * a) as u8);
            }
            bytes.push((a * 255.) as u8);
        }
    }
    crate::media::Pixels {
        bytes,
        w: 320,
        h: 320,
        original: Point::new(320., 320.),
    }
}
impl Picker {
    pub(super) fn hex_box(&self)->BoxF {rect(self.r.left+16.,self.r.top+411.,256.,36.)}
    pub(super) fn fechar(&self)->BoxF {rect(self.r.left+220.,self.r.top+2.,42.,40.)}
    fn amostra(&self,p:Point)->Option<(usize,bool)> {
        let x=p.x as f32-self.r.left;
        let y=p.y as f32-self.r.top;
        if !(16.0..272.0).contains(&x) {return None}
        let i=((x-16.)/32.) as usize;
        let recente=y>348.;
        ((x-32.-32.*i as f32).hypot(y-if recente{381.}else{315.})<=14.).then_some((i,recente))
    }
    // Obtém a cor atual com opacidade.
    fn ink(&self) -> Ink {
        Ink {
            rgb: hsv(self.h, self.s, self.v),
            alpha: self.alpha,
        }
    }
    // Atualiza os canais do seletor pela cor recebida.
    fn set(&mut self, c: Ink) {
        (self.h, self.s, self.v) = channels(c.rgb);
        self.alpha = c.alpha;
        self.sync();
    }
    // Atualiza a representação HEX da cor.
    fn sync(&mut self) {
        self.hex = format!("{:06X}", self.ink().rgb);
        self.anchor=0;
        self.caret=self.hex.len();
    }
    fn range(&self)->std::ops::Range<usize>{
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }
    fn hex_x(&self,t:&Theme,i:usize)->f32{
        self.r.left+54.+t.name_width(&format!("#{}",&self.hex[..i]).encode_utf16().collect::<Vec<_>>())
    }
    pub(super) fn hex_drag(&mut self,t:&Theme,p:Point){
        self.caret=(0..self.hex.len()).find(|&i| (p.x as f32)<(self.hex_x(t,i)+self.hex_x(t,i+1))*0.5).unwrap_or(self.hex.len());
    }
    fn insert_hex(&mut self,value:&str){
        let range=self.range();
        if self.hex.len()-range.len()+value.len()>6 {return}
        self.caret=range.start+value.len();
        self.anchor=self.caret;
        self.hex.replace_range(range,value);
        self.pin_changes.0=true;
        if self.hex.len()==6 {
            (self.h,self.s,self.v)=channels(u32::from_str_radix(&self.hex,16).unwrap());
        }
    }
    // Atualiza o controle de cor em arraste.
    pub(super) fn motion(&mut self, p: Point) {
        let (x, y) = (p.x as f32 - self.r.left, p.y as f32 - self.r.top);
        match self.drag {
            1 => {
                self.h = (y - 132.).atan2(x - 116.) / TAU;
                self.s = ((x - 116.).hypot(y - 132.) / 80.).min(1.);
            }
            2 => self.v = (1. - (y - 60.) / 144.).clamp(0., 1.),
            3 => self.alpha = ((x - 25.) / 186.).clamp(0., 1.),
            _ => return,
        }
        self.sync()
    }
}
// Guarda a cor recente evitando repetições.
fn remember(list: &mut Vec<Ink>, c: Ink) {
    list.retain(|x| *x != c);
    list.insert(0, c);
    list.truncate(8);
}
impl App {
    // Mostra também a amostra da cor de digitação sem seleção de caracteres.
    pub(super) fn preview_ink(&self) -> Option<Ink> {
        self.picker
            .as_ref()
            .filter(|q| matches!(q.target, Target::Letters))
            .map(Picker::ink)
    }
    pub(super) fn cor_quadro(&self,k:usize)->Ink {
        if let Some(q)=&self.picker && matches!(q.target,Target::Quadro(n) if k==n){return q.ink()}
        if k==0 {self.fundo_salvo(&self.path)} else {self.settings.cores_quadro[k]}
    }
    // A prévia é descartada imediatamente depois da apresentação.
    pub(super) fn draw_preview(&mut self) {
        // Alterar somente o desenho deste quadro. Nem a fila de gravação nem o histórico veem a prévia.
        let Some(q) = &self.picker else {
            self.draw();
            return;
        };
        let c = q.ink();
        match (q.target, self.selection) {
            (Target::Coletivo,_) | (Target::Vector,_) if self.selected.len()>1 => {
                let antes=self.board().clone();
                self.colorir_selecao(c,q.pin_changes);
                self.draw();
                self.editor.board=antes;
                return
            }
            (Target::Pins,_) if self.popup==1 => {
                // Prévia não destrutiva dos canais que o usuário efetivamente alterou.
                let (rgb,alpha)=q.pin_changes;
                let mut saved=Vec::new();
                let alvo = self.pino_individual();
                for (index,i) in self.editor.board.images.iter_mut().enumerate() {
                    if !self.selected.contains(&i.id) || i.locked { continue; }
                    for (id, pin) in i.pinos_mut() {
                        if alvo.is_some_and(|n| n != id) { continue; }
                        saved.push((index,id,pin.color,pin.opacity));
                        if rgb {pin.color=c.rgb}
                        if alpha {pin.opacity=c.alpha}
                    }
                }
                self.draw();
                for (index,id,rgb,alpha) in saved {
                    if let Some((_,pin)) = self.editor.board.images[index].pinos_mut().find(|(n, _)| *n == id) {
                        pin.color=rgb;
                        pin.opacity=alpha;
                    }
                }
                return
            }
            (Target::Quadro(_), _) => {
                self.draw();
                return;
            }
            (Target::Pen(k), _) => {
                let old = self.pens[k].0;
                self.pens[k].0 = c;
                self.draw();
                self.pens[k].0 = old;
                return;
            }
            (Target::Connection, Some(Selection::Cord(id))) => {
                let mut antigos=Vec::new();
                for (i,r) in self.editor.board.cords.iter_mut().enumerate() {
                    if r.id==id || self.cordas_extras.contains(&r.id) {
                        antigos.push((i,r.color,r.opacity));
                        (r.color,r.opacity)=(c.rgb,c.alpha);
                    }
                }
                self.draw();
                for (i,rgb,alpha) in antigos {
                    let r=&mut self.editor.board.cords[i];
                    (r.color,r.opacity)=(rgb,alpha);
                }
                return;
            }
            (target, Some(Selection::Image(id))) => {
                if let Some(i) = self.editor.board.image_mut(id) {
                    let old = i.clone();
                    match target {
                        Target::VectorTool(_) | Target::Pins | Target::Coletivo => {},
                        Target::Pen(_) | Target::Quadro(_) => return,
                        Target::Vector => {
                            if let Some(f) = &mut i.shape {
                                f.stroke = c;
                            }
                        }
                        Target::Connection => {
                            if let Some(p) = &mut i.pin {
                                (p.color, p.opacity) = (c.rgb, c.alpha)
                            }
                        }
                        Target::Background | Target::Note => {
                            if let Some(r) = &mut i.text {
                                Arc::make_mut(r).background = c
                            }
                        }
                        Target::Letters => {
                            if let (Some(e), Some(r)) = (&self.writing, &mut i.text) {
                                let range = e.doc.range();
                                // Separar os trechos só na cópia de prévia.
                                let mut doc = crate::rich::Document::unpack(r);
                                doc.anchor = range.start;
                                doc.caret = range.end;
                                doc.formatar_texto(|s| crate::rich::Style { ink: c, ..s });
                                *r = doc.pack(r).into();
                            }
                        }
                    }
                    let cached = self.tints.borrow().contains_key(&c.rgb);
                    self.draw();
                    if !cached {
                        self.tints.borrow_mut().remove(&c.rgb);
                    }
                    *self.editor.board.image_mut(id).unwrap() = old;
                    return;
                }
            }
            _ => {}
        }
        self.draw()
    }
    // Capturar o ponteiro apenas durante o ajuste.
    pub fn picker_drag(&self) -> bool {
        self.picker.as_ref().is_some_and(|q| q.drag != 0)
    }
    // Obtém a opacidade da conexão para editar a cor.
    pub(super) fn open_connection_color(&mut self, r: BoxF, rgb: u32) {
        let alpha = match self.selection {
            Some(Selection::Image(id)) => self
                .board()
                .image(id)
                .and_then(|i| i.pin.as_ref())
                .map(|p| p.opacity),
            Some(Selection::Cord(id)) => self
                .board()
                .cords
                .iter()
                .find(|c| c.id == id)
                .map(|c| c.opacity),
            _ => None,
        }
        .unwrap_or(1.);
        self.open_picker(r, Ink { rgb, alpha }, Target::Connection);
    }
    pub(super) fn vector_tool_preview(&self, k: usize) -> Option<Ink> {
        self.picker.as_ref()
            .filter(|q| matches!(q.target, Target::VectorTool(n) if n == k))
            .map(Picker::ink)
    }
    // Posiciona o seletor para o alvo indicado.
    pub(super) fn color_disc(&self)->Option<&ID2D1Bitmap1> {
        self.wheel_cache.get_or_init(||self.graphics.upload(&disc()).ok()).as_ref()
    }
    pub(super) fn open_picker(&mut self, r: BoxF, c: Ink, target: Target) {
        let v = self.view();
        let x = if r.right + 300. < v.x as f32 {
            r.right + 8.
        } else {
            r.left - 296.
        };
        // A paleta compartilha a prévia e a confirmação do seletor.
        let notes = matches!(target, Target::Note)
            || (matches!(target,Target::Coletivo) && self.board().images.iter().any(|i|self.selected.contains(&i.id) && i.text.as_ref().is_some_and(|t|t.note!=0)))
            || (matches!(target, Target::Background)
                && matches!(self.selection,Some(Selection::Image(id)) if self.board().image(id).and_then(|i|i.text.as_ref()).is_some_and(|t|t.note!=0)));
        let top = if notes { 92. } else { 8. };
        let y = (r.top - 195.).clamp(top, (v.y as f32 - 472.).max(top));
        let mut q = Picker {
            pin_changes:(false,false),
            notes,
            target,
            r: rect(x.clamp(8., (v.x as f32 - 296.).max(8.)), y, 288., 464.),
            wheel: self.color_disc().cloned(),
            h: 0.,
            s: 0.,
            v: 0.,
            alpha: 1.,
            hex: String::new(),
            anchor: 0, caret: 0,
            drag: 0,
        };
        q.set(c);
        self.picker = Some(q);
    }
    // Interpreta entrada HEX e confirmação.
    pub fn hex_at(&self,p:Point)->bool {
        self.picker.as_ref().is_some_and(|q|inside(p,q.hex_box()))
    }
    pub fn hex_open(&self)->bool {self.picker.is_some()}
    pub fn hex_selection(&self)->Vec<u16>{
        let q=self.picker.as_ref().unwrap();
        q.hex[q.range()].encode_utf16().collect()
    }
    pub fn hex_key(&mut self,key:u32,ctrl:bool,shift:bool){
        let Some(q)=&mut self.picker else{return};
        let r=q.range();
        q.caret=match key {
            46=>{
                if r.is_empty(){q.anchor=(q.caret+1).min(q.hex.len())}
                q.insert_hex("");return
            }
            36=>0,35=>q.hex.len(),
            37 if ctrl=>0,39 if ctrl=>q.hex.len(),
            37 if !shift && !r.is_empty()=>r.start,
            39 if !shift && !r.is_empty()=>r.end,
            37=>q.caret.saturating_sub(1),
            39=>(q.caret+1).min(q.hex.len()),
            _=>return
        };
        if !shift {q.anchor=q.caret}
    }
    pub(super) fn picker_char(&mut self, key: u16) {
        let Some(q) = &mut self.picker else { return };
        match key {
            1 => {q.anchor=0;q.caret=q.hex.len()},
            27 => self.picker = None,
            13 if q.hex.len()==6 => self.apply_picker(), 13=>{},
            _ => {
                let Some(ch) = char::from_u32(key as u32) else {
                    return;
                };
                if key != 8 && !ch.is_ascii_hexdigit() {
                    return;
                }
                if key==8 {
                    if q.anchor==q.caret {q.anchor=q.caret.saturating_sub(1)}
                    q.insert_hex("");
                } else {q.insert_hex(&ch.to_ascii_uppercase().to_string());}
            }
        }
    }
    // Confirma a cor e atualiza as amostras recentes.
    fn apply_picker(&mut self) {
        // Uma entrada parcial não pode prender o foco nem confirmar outra cor.
        if self.picker.as_ref().is_none_or(|q| q.hex.len() != 6) {
            self.picker = None;
            return;
        }
        let q = self.picker.take().unwrap();
        let c = q.ink();
        if let Target::Quadro(k)=q.target {
            if k==0 {self.settings.fundos.insert(Self::chave_fundo(&self.path),c);} else {self.settings.cores_quadro[k]=c;}
        }
        if let Target::VectorTool(k) = q.target {
            self.settings.vector_colors[k] = c;
        }
        remember(&mut self.settings.recent, c);
        write_settings(&self.library.folder, &self.settings);
        match q.target {
            Target::Coletivo | Target::Vector if self.selected.len()>1 => {
                let antes=self.board().clone();
                self.colorir_selecao(c,q.pin_changes);
                self.commit(antes,Assets::new());
            }
            Target::Coletivo => {}
            Target::Pen(k) => self.pens[k].0 = c,
            Target::VectorTool(_) | Target::Quadro(_) => {}
            Target::Letters => self.mark(|s| crate::rich::Style { ink: c, ..s }),
            Target::Background => self.update_box(|r| r.background = c),
            Target::Vector => self.change_vector(|f| {
                f.stroke = c;
            }),
            Target::Note => self.change_note(|t| t.background = c),
            Target::Pins => self.tint_pins(c,q.pin_changes.0,q.pin_changes.1),
            Target::Connection => self.update_style(Some(c.rgb), Some(c.alpha), 0.),
        }
    }
    // Identifica o controle de cor sob o cursor.
    pub(super) fn picker_click(&mut self, p: Point) {
        let q = self.picker.as_mut().unwrap();
        let (x, y) = (p.x as f32 - q.r.left, p.y as f32 - q.r.top);
        if q.notes && (-84.0..0.).contains(&y) && (0.0..288.).contains(&x) {
            if (14.0..274.).contains(&x) && (8.0..80.).contains(&(y + 84.)) && (x-14.)%44.<40. && (y+76.)%36.<30. {
                let n = ((y + 76.) / 36.) as usize * 6 + ((x - 14.) / 44.) as usize;
                q.pin_changes.0=true;
                q.set(Ink {
                    rgb: notes::PALETTE[n],
                    alpha: q.alpha,
                });
            }
            return;
        }
        // Clicar fora confirma a prévia válida. X e Esc continuam cancelando.
        if !inside(p, q.r) {
            self.apply_picker();
            return;
        }
        if inside(p,q.fechar()) {
            self.picker = None;
            return;
        }
        if (x - 116.).hypot(y - 132.) <= 80. {
            q.drag = 1
        } else if (46.0..=218.).contains(&y) && (226.0..254.0).contains(&x) {
            q.drag = 2
        } else if (249.0..=277.).contains(&y) && (12.0..=224.).contains(&x) {
            q.drag = 3
        } else if let Some((i,recente))=q.amostra(p) {
            if recente {
                let Some(&ink)=self.settings.recent.get(i) else{return};
                q.set(ink);
                q.pin_changes.1=true;
            }else{q.set(Ink{rgb:QUICK[i],alpha:q.alpha});}
            q.pin_changes.0=true;
            return;
        } else {
            if inside(p,q.hex_box()) {q.drag=4;q.hex_drag(&self.theme,p);q.anchor=q.caret;}
            return;
        }
        q.pin_changes.0 |= matches!(q.drag,1|2);
        q.pin_changes.1 |= q.drag==3;
        q.motion(p);
    }
    // Desenha o seletor e as amostras de cor.
    pub(super) fn draw_picker(&self) {
        let Some(q) = &self.picker else { return };
        let g = &self.graphics;
        let t = &self.theme;
        let (x, y) = (q.r.left, q.r.top);
        let _anim=self.expandir(abertura::Painel::Cores,if q.notes {rect(x,y-84.,288.,548.)}else{q.r});
        if q.notes {
            g.panel(rect(x, y - 84., 288., 548.), self.settings.grain);
            for (n, &c) in notes::PALETTE.iter().enumerate() {
                g.round_raw(
                    rect(
                        x + 14. + 44. * (n % 6) as f32,
                        y - 76. + 36. * (n / 6) as f32,
                        40.,
                        30.,
                    ),
                    5.,
                    c,
                    0,
                );
            }
            g.fill(rect(x + 12., y, 264., 1.), rgb(if g.claro.get() { 0xdddddd } else { 0x333333 }));
        } else {
            g.panel(q.r, self.settings.grain);
        }
        let label = |s: &str, a, b, w, f, c| t.text(g, s, rect(x + a, y + b, w, 26.), f, c);
        if inside(self.cursor,q.fechar()){g.hover_round(rect(x+225.,y+6.,32.,32.));}
        g.icon(x + 241., y + 22., 20, 0xffffff);
        if let Some(w) = &q.wheel {
            g.bitmap(w, rect(x + 36., y + 52., 160., 160.), 1.);
        }
        let _ = g.gradient_capsule(rect(x + 232., y + 52., 16., 160.), 8., true,
            rgb(hsv(q.h, q.s, 1.)), rgb(0));
        let marker = |a, b| g.color_ring(x+a,y+b);
        marker(
            116. + q.s * 80. * (TAU * q.h).cos(),
            132. + q.s * 80. * (TAU * q.h).sin(),
        );
        // Mantém o marcador inteiro dentro dos extremos da trilha.
        marker(240., 60. + 144. * (1. - q.v));
        label("Opacidade", 18., 223., 124., 4, 0xbdbdbd);
        label(
            &format!("{:.0}%", q.alpha * 100.),
            230.,
            249.,
            54.,
            1,
            0xffffff,
        );
        let _ = g.gradient_capsule(rect(x + 18., y + 258., 200., 8.), 4., false,
            rgb(g.ui(0x383838)), rgb(q.ink().rgb));
        marker(25. + 186. * q.alpha, 262.);
        label("Paleta rápida", 18., 273., 180., 4, 0xbdbdbd);
        label("Recentes", 18., 339., 180., 4, 0xbdbdbd);
        for (i, c) in QUICK.iter().enumerate() {
            let a = x + 32. + 32. * i as f32;
            if let Some((j,recent))=q.amostra(self.cursor) && j==i && (!recent || i<self.settings.recent.len()) {
                g.hover_round(rect(a-15.,y+if recent{366.}else{300.},30.,30.));
            }
            g.amostra_cor(a, y + 315., 12., *c);
            g.dot(a, y + 381., 12., g.ui(0x282828));
            if let Some(c) = self.settings.recent.get(i) {
                g.dot(a, y + 381., 11., c.rgb);
            }
        }
        g.round(
            q.hex_box(),
            7.,
            0x080808,
            if q.anchor==q.caret || inside(self.cursor,q.hex_box()){0xaaaaaa}else{0x363636},
        );
        g.amostra_cor(x + 34., y + 429., 10., q.ink().rgb);
        // O realce indica substituição e o cursor acompanha a entrada parcial.
        let range=q.range();
        let a=q.hex_x(t,range.start);
        if !range.is_empty() {
            g.round(rect(a,y+418.,q.hex_x(t,range.end)-a,22.),3.,0x393939,0);
        } else {
            g.fill(rect(a,y+420.,1.4,18.),rgb(g.ui(0xffffff)));
        }
        label(&format!("#{}", q.hex), 54., 416., 146., 1, 0xffffff);
        label("HEX",222.,416.,42.,4,0xbdbdbd);
    }
}
#[test]
// Teste de regressão de cores hsv, hex e opacidade com verificação das condições esperadas.
fn hsv_preserva_hex_e_recentes() {
    for c in QUICK.into_iter().chain([0, 0x808080, 0x00ccff, 0xff00aa]) {
        let (h, s, v) = channels(c);
        assert_eq!(hsv(h, s, v), c);
    }
    let mut list = vec![];
    for rgb in 0..10 {
        remember(&mut list, Ink { rgb, alpha: 0.25 });
    }
    remember(
        &mut list,
        Ink {
            rgb: 4,
            alpha: 0.25,
        },
    );
    assert_eq!(list.len(), 8);
    assert_eq!(list[0].rgb, 4);
    assert_eq!(list[1].rgb, 9);
}

// Arrastar além da trilha preserva os dois valores extremos.
#[test]
fn limites044() {
    let mut q = Picker {
        pin_changes:(false,false),
        notes: false,
        target: Target::Note,
        r: rect(0., 0., 288., 464.),
        wheel: None,
        h: 0.,
        s: 0.,
        v: 0.,
        alpha: 0.,
        hex: String::new(),
        anchor: 0, caret: 0,
        drag: 2,
    };
    for (y, v) in [(-10., 1.), (60., 1.), (204., 0.), (230., 0.)] {
        q.motion(Point::new(240., y));
        assert_eq!(q.v, v);
    }
    q.drag = 3;
    for (x, a) in [(-10., 0.), (25., 0.), (211., 1.), (300., 1.)] {
        q.motion(Point::new(x, 262.));
        assert_eq!(q.alpha, a);
    }
}

#[test]
fn paleta_preserva_menu_e_hex_nos_dois_temas() -> Result<()> {
    use windows::Win32::Graphics::{Direct2D::{Common::*,*},Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM};
    crate::media::spawn(|| {
        let dir=tempfile::tempdir_in("target")?;
        let g=Graphics::new(Default::default(),1184,761)?;
        let mut app=App::renderer(g,dir.path().to_owned(),false)?;
        let c=app.graphics.context.clone();
        unsafe {
            let alvo=c.CreateBitmap(D2D_SIZE_U{width:1184,height:761},None,0,&D2D1_BITMAP_PROPERTIES1{
                pixelFormat:D2D1_PIXEL_FORMAT{format:DXGI_FORMAT_B8G8R8A8_UNORM,alphaMode:D2D1_ALPHA_MODE_IGNORE},
                dpiX:96.,dpiY:96.,bitmapOptions:D2D1_BITMAP_OPTIONS_TARGET|D2D1_BITMAP_OPTIONS_CANNOT_DRAW,..Default::default()
            })?;
            c.SetTarget(&alvo);
        }
        app.settings.cursor_personalizado=true;
        assert!(app.home() && app.custom_mouse());
        app.library.configurando=true;
        for claro in [true,false] {
            app.settings.claro=claro;
            app.settings.categorias=[false,true,false];
            let toggle=Point::new((355.+app.deslocamento_config()) as f64,(app.settings_rect().top+24.+36.*app.linha_menu(18).unwrap() as f32) as f64);
            app.clique_config(toggle);
            assert!(!app.settings.animacoes);
            app.atualizar_abertura();
            app.clique_config(toggle);
            assert!(app.settings.animacoes);
            app.atualizar_abertura();
            assert!(!app.abertura.ativa());
            assert!(app.custom_mouse());
            app.open_picker(rect(100.,220.,32.,32.),Ink{rgb:0x191919,alpha:1.},Target::Quadro(0));
            app.atualizar_abertura();
            assert!(app.abertura.ativa() && app.custom_mouse());
            let r=app.picker.as_ref().unwrap().r;
            let pos=|x:f32,y:f32|Point::new((r.left+x) as _,(r.top+y) as _);
            app.picker_click(pos(201.,18.));
            app.picker_click(pos(270.,262.));
            assert_eq!(app.picker.as_ref().unwrap().drag,0);
            app.cursor=pos(80.,430.);
            assert_eq!(app.pointer_action(),1);
            app.picker_click(app.cursor);
            app.picker_char(1);
            for ch in "abcdef".encode_utf16(){app.picker_char(ch);}
            let q=app.picker.as_ref().unwrap();
            let x=|i|pos(q.hex_x(&app.theme,i)-r.left,430.);
            let (start,end)=(x(1),x(2));
            app.picker_click(start);
            app.move_cursor(end,false);
            assert_eq!(app.hex_selection(),vec![66]);
            app.picker_char(55);
            assert_eq!(app.picker.as_ref().unwrap().hex,"A7CDEF");
            app.hex_key(37,false,true);
            app.picker_char(66);
            assert_eq!(app.picker.as_ref().unwrap().hex,"ABCDEF");
            app.picker_char(1);
            for ch in "a5z0".encode_utf16(){app.picker_char(ch);}
            app.picker_char(13);
            assert_eq!(app.picker.as_ref().unwrap().hex,"A50");
            for ch in "c3d".encode_utf16(){app.picker_char(ch);}
            assert_eq!(app.picker.as_ref().unwrap().ink().rgb,0xa50c3d);
            app.graphics.begin();
            app.graphics.claro.set(claro);
            app.desenhar_configuracoes();
            app.draw_picker();
            app.draw_local_pointer();
            unsafe{c.EndDraw(None,None)?;}
            app.picker_click(pos(241.,22.));
            assert!(app.picker.is_none());
            app.atualizar_abertura();
            assert!(!app.abertura.ativa());
        }
        app.offscreen=true;
        assert!(!app.custom_mouse());
        Ok(())
    }).recv()?
}
