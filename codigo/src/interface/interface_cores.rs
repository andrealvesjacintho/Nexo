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
    replace: bool,
    pub(super) drag: u8,
}
// Converte matiz, saturação e brilho em RGB.
fn hsv(h: f32, s: f32, v: f32) -> u32 {
    let channel = |n: f32| {
        let k = (n + h * 6.).rem_euclid(6.);
        (255. * v * (1. - s * k.min(4. - k).clamp(0., 1.))).round() as u32
    };
    channel(5.) << 16 | channel(3.) << 8 | channel(1.)
}
// Separa a cor RGB em matiz, saturação e brilho.
fn channels(c: u32) -> (f32, f32, f32) {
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
        self.replace = true;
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
            replace: true,
            drag: 0,
        };
        q.set(c);
        self.picker = Some(q);
    }
    // Interpreta entrada HEX e confirmação.
    pub(super) fn picker_char(&mut self, key: u16) {
        let Some(q) = &mut self.picker else { return };
        match key {
            1 => q.replace = true,
            27 => self.picker = None,
            13 => self.apply_picker(),
            _ => {
                let Some(ch) = char::from_u32(key as u32) else {
                    return;
                };
                if key != 8 && !ch.is_ascii_hexdigit() {
                    return;
                }
                if q.replace {
                    q.hex.clear();
                    q.replace = false;
                }
                if key == 8 {
                    q.hex.pop();
                } else if q.hex.len() < 6 {
                    q.hex.push(ch.to_ascii_uppercase());
                }
                q.pin_changes.0=true;
                if q.hex.len() == 6 {
                    (q.h, q.s, q.v) = channels(u32::from_str_radix(&q.hex, 16).unwrap());
                }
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
            if (12.0..276.).contains(&x) && (8.0..80.).contains(&(y + 84.)) {
                let n = ((y + 76.) / 36.) as usize * 6 + ((x - 12.) / 44.) as usize;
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
        if y < 44. && x > 190. {
            self.picker = None;
            return;
        }
        if (x - 116.).hypot(y - 132.) <= 84. {
            q.drag = 1
        } else if (46.0..=218.).contains(&y) && x > 210. {
            q.drag = 2
        } else if (249.0..=277.).contains(&y) {
            q.drag = 3
        } else if (300.0..330.).contains(&y) || (366.0..396.).contains(&y) {
            let i = ((x - 16.) / 32.) as usize;
            if y < 330. {
                if let Some(&rgb) = QUICK.get(i) {
                    q.set(Ink {
                        rgb,
                        alpha: q.alpha,
                    })
                }
            } else if let Some(&ink) = self.settings.recent.get(i) {
                q.set(ink)
            }
        } else if y >= 410. {
            q.replace = true;
            return;
        }
        q.pin_changes.0 |= matches!(q.drag,1|2) || (300.0..330.).contains(&y) || (366.0..396.).contains(&y);
        q.pin_changes.1 |= q.drag==3 || (366.0..396.).contains(&y);
        q.motion(p);
    }
    // Desenha o seletor e as amostras de cor.
    pub(super) fn draw_picker(&self) {
        let Some(q) = &self.picker else { return };
        let g = &self.graphics;
        let t = &self.theme;
        let (x, y) = (q.r.left, q.r.top);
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
        g.icon(x + 241., y + 22., 20, 0xffffff);
        if let Some(w) = &q.wheel {
            g.bitmap(w, rect(x + 36., y + 52., 160., 160.), 1.);
        }
        let _ = g.gradient_capsule(rect(x + 232., y + 52., 16., 160.), 8., true,
            rgb(hsv(q.h, q.s, 1.)), rgb(0));
        let marker = |a, b| {
            g.dot(x + a, y + b, 7., 0x161616);
            g.dot(x + a, y + b, 6., 0xffffff);
            g.dot(x + a, y + b, 4., q.ink().rgb);
        };
        marker(
            116. + q.s * 80. * (TAU * q.h).cos(),
            132. + q.s * 80. * (TAU * q.h).sin(),
        );
        // Mantém o marcador inteiro dentro dos extremos da trilha.
        marker(240., 60. + 144. * (1. - q.v));
        label("Opacidade", 18., 223., 124., 4, 0xaaaaaa);
        label(
            &format!("{:.0}%", q.alpha * 100.),
            230.,
            249.,
            54.,
            1,
            0xffffff,
        );
        let _ = g.gradient_capsule(rect(x + 18., y + 258., 200., 8.), 4., false,
            rgb(0x383838), rgb(q.ink().rgb));
        marker(25. + 186. * q.alpha, 262.);
        label("Paleta rápida", 18., 273., 180., 4, 0xaaaaaa);
        label("Recentes", 18., 339., 180., 4, 0xaaaaaa);
        for (i, c) in QUICK.iter().enumerate() {
            let a = x + 32. + 32. * i as f32;
            g.amostra_cor(a, y + 315., 12., *c);
            g.dot(a, y + 381., 12., 0x282828);
            if let Some(c) = self.settings.recent.get(i) {
                g.dot(a, y + 381., 11., c.rgb);
            }
        }
        g.round(
            rect(x + 16., y + 411., 256., 36.),
            7.,
            0x080808,
            if q.hex.len() == 6 { 0xaaaaaa } else { 0xe69346 },
        );
        g.amostra_cor(x + 34., y + 429., 10., q.ink().rgb);
        // O realce indica substituição e o cursor acompanha a entrada parcial.
        let largura=t.name_width(&q.hex.encode_utf16().collect::<Vec<_>>());
        let a=x+54.+t.name_width(&[35]);
        if q.replace {
            g.round(rect(a-1.,y+418.,largura+3.,22.),3.,0x393939,0);
        } else {
            g.fill(rect(a+largura+1.,y+420.,1.4,18.),rgb(g.ui(0xffffff)));
        }
        label(&format!("#{}", q.hex), 54., 416., 146., 1, 0xffffff);
        label("HEX", 222., 416., 42., 4, 0xbbbbbb);
    }
}

// Arrastar além da trilha preserva os dois valores extremos.
