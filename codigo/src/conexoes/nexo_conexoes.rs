// Ancoragem, estilos e edição das cordas.
use super::*;
use crate::model::{Cord, pin_red};
// Ajusta o número de segmentos à curvatura.
fn curve_segments(bend: Point) -> usize {
    if bend.length() < 0.01 {
        1
    } else {
        ((bend.length().sqrt() * 3.).ceil() as usize)
            .clamp(8, 128)
            .next_multiple_of(2)
    }
}
// Amostra a curva no buffer reutilizável.
fn fill_path(buf: &mut [Point; 129], a: Point, b: Point, bend: Point, n: usize) -> &[Point] {
    buf[0] = a;
    buf[n] = b;
    for (i, p) in buf.iter_mut().enumerate().take(n).skip(1) {
        let t = i as f64 / n as f64;
        *p = a + (b - a) * t + bend * (4. * t * (1. - t));
    }
    &buf[..=n]
}
// Amostra a curva a partir dos extremos e desvio.
pub(super) fn curve(a: Point, b: Point, bend: Point) -> Vec<Point> {
    fill_path(
        &mut [Point::default(); 129],
        a,
        b,
        bend,
        curve_segments(bend),
    )
    .to_vec()
}
impl App {
    // Indexa as posições das conexões para o desenho.
    // O pino tem precedência sobre o conteúdo. Uma linha não pode ser dona de um novo pino.
    pub(super) fn alvo_corda(&self,p:Point)->Option<Id> {
        // Com pouco zoom, os alvos de clique de vários pinos podem coincidir.
        // O acerto escolhe o elemento da frente e a distância desempata seus pinos.
        if let Some(i) = self.pin_at(p).and_then(|id| self.board().dono_pino(id)) {
            return Some(self.board().pino_proximo(i, self.world(p)));
        }
        self.board().images.iter().rev().find_map(|i|{
            if (i.locked && i.pin.is_none()) || i.shape.is_some() {return None}
            let (a,s)=self.image_bounds(i);
            self.vector_hit(i,p,a,s).then(|| self.board().pino_proximo(i, self.world(p)))
        })
    }
    // Religar uma corda exige um pino existente, sem criar outro no alvo.
    pub(super) fn destino_com_pino(&self, p: Point) -> Option<Id> {
        self.alvo_corda(p).filter(|id| self.board().pin_position(*id).is_some())
    }
    pub(super) fn previa_ancora(&self,id:Id)->Option<Point> {
        let i=self.board().image(id)?;
        let p=i.inactive_pin.clone().unwrap_or_else(||self.settings.pin.clone().para_elemento(i.size));
        Some(self.screen(i.frame().project(i.position+Point::new(i.size.x*p.offset.x,i.size.y*p.offset.y))+p.neck_offset()))
    }
    pub(super) fn concluir_corda(&mut self, origem:Id, p:Point) {
        let Some(alvo)=self.alvo_corda(p) else { self.origem_corda=None; self.pinos_area.clear();return };
        let lote=self.pinos_area.is_empty() && self.selected.len()>1;
        if (lote && self.board().dono_pino(alvo).is_some_and(|i| self.selected.contains(&i.id))) || (!lote && alvo==origem) {
            self.origem_corda=Some(origem);
            return;
        }
        let origens:Vec<_>=if !self.pinos_area.is_empty(){self.pinos_area.clone()} else if lote {self.selected.iter().copied().collect()} else {vec![origem]};
        let antes=self.board().clone();
        let mut ultima=None;
        for id in origens {
            if self.board().dono_pino(id).is_none_or(|i|i.pin.is_none() && (i.locked || i.shape.is_some())) {continue;}
            // Um só passo de histórico inclui os pinos necessários e a conexão.
            for k in [id,alvo] {
                if self.board().image(k).is_some_and(|i|i.pin.is_none()) {self.switch_pin(k);}
            }
            if let Some(novo)=self.editor.board.connect(id,alvo) {
                ultima=Some(novo);
                if self.settings.rope && let Some(c)=self.editor.board.cords.last_mut() {
                    c.rope=true;c.width=7.;c.color=0xdc2427;
                }
            } else if let Some(c)=self.board().cords.iter().find(|c|(c.from==id && c.to==alvo)||(c.from==alvo && c.to==id)) {
                // Reativar um pino pode ter restaurado justamente essa corda.
                ultima=Some(c.id);
            }
        }
        self.origem_corda=None; self.pinos_area.clear();
        if let Some(id)=ultima {
            self.destino_corda=Some(alvo);
            self.cord_menu=false;
            self.selected.clear();
            self.cordas_extras.clear();
            self.selection=Some(Selection::Cord(id));
            self.commit(antes,Assets::new());
        } else {self.editor.board=antes;}
    }
    pub(super) fn anchors(&self) -> std::cell::RefMut<'_, HashMap<Id, Point>> {
        let mut cache = self.anchor_cache.borrow_mut();
        cache.clear();
        cache.extend(
            self.board().ancoras().map(|(id, _, pin, ponta)| (id, self.screen(ponta + pin.neck_offset()))),
        );
        cache
    }
    // Teste de regressão de ancoragem, estilos e edição das cordas com verificação das condições esperadas.
    pub(super) fn tinted_pin(&self, c: u32) -> ID2D1Bitmap1 {
        if c == pin_red() {
            return self.pin.clone();
        }
        if let Some(pic) = self.tints.borrow().get(&c) {
            return pic.clone();
        }
        let Ok(mut p) =
            crate::media::decode(include_bytes!("../../../recursos/nexo_pino.png"), 640)
        else {
            return self.pin.clone();
        };
        for bgra in p.bytes.chunks_exact_mut(4) {
            let r = bgra[2] as f32;
            let g = bgra[1] as f32;
            let b = bgra[0] as f32;
            if r > g && r > b {
                let spec = g.min(b);
                for (i, v) in bgra[..3].iter_mut().enumerate() {
                    *v = (spec + (r - spec) * ((c >> (8 * i)) & 255) as f32 / 255.) as u8;
                }
            }
        }
        let pic = self
            .graphics
            .upload(&p)
            .unwrap_or_else(|_| self.pin.clone());
        self.tints.borrow_mut().insert(c, pic.clone());
        pic
    }
    // Calcula o traçado visível da ligação.
    fn path_points<'a>(
        &self,
        c: &Cord,
        anchors: &HashMap<Id, Point>,
        buf: &'a mut [Point; 129],
    ) -> Option<&'a [Point]> {
        let (mut a, mut b) = (*anchors.get(&c.from)?, *anchors.get(&c.to)?);
        // A prévia segue o pino compartilhado, mesmo quando ele é a outra ponta.
        let movendo=if let Some(Gesture::Relink { id, from_end }) = self.gesture
            && (id==c.id || self.cordas_extras.contains(&c.id))
            && let Some(base)=self.board().cords.iter().find(|l| l.id==id) {
            let pin=if from_end {base.from} else {base.to};
            (pin==c.from || pin==c.to).then_some(pin==c.from)
        } else {None};
        if let Some(from_end)=movendo {
            if from_end {
                a = self
                    .destino_com_pino(self.cursor)
                    .and_then(|id| anchors.get(&id).copied())
                    .unwrap_or(self.cursor)
            } else {
                b = self
                    .destino_com_pino(self.cursor)
                    .and_then(|id| anchors.get(&id).copied())
                    .unwrap_or(self.cursor)
            }
        }
        let d = if c.rope {
            Point::new(0., crate::rope::sag(a, b).min(164. * (self.camera.zoom / self.ui_scale)))
        } else {
            c.bend * (self.camera.zoom / self.ui_scale)
        };
        let margin = 12. + c.width * (self.camera.zoom / self.ui_scale);
        let v = self.view();
        if a.x.max(b.x) + d.x.abs() < -margin
            || a.y.max(b.y) + d.y.abs() < -margin
            || a.x.min(b.x) - d.x.abs() > v.x + margin
            || a.y.min(b.y) - d.y.abs() > v.y + margin
        {
            return None;
        }
        if c.rope {
            let n = crate::rope::detail(a, b, 1.);
            if self.settings.physics
                && let Some(r) = self.ropes.get(&c.id)
                && movendo.is_none()
            {
                let n = r.points.len() - 1;
                for (i, p) in buf.iter_mut().take(n + 1).enumerate() {
                    *p = self.screen(r.sample(i, self.acc / crate::rope::STEP));
                }
                buf[0] = a;
                buf[n] = b;
                return Some(&buf[..=n]);
            }
            let depth = crate::rope::sag(self.world(a), self.world(b)) * (self.camera.zoom / self.ui_scale);
            return Some(fill_path(buf, a, b, Point::new(0., depth), n));
        }
        Some(fill_path(buf, a, b, d, curve_segments(d)))
    }
    // Identifica a conexão sob o ponteiro.
    pub(super) fn cord_at(&self, p: Point) -> Option<Id> {
        self.cord_near(p,0.)
    }
    pub(super) fn cord_near(&self,p:Point,extra:f64)->Option<Id> {
        let anchors = self.anchors();
        let mut buf = [Point::default(); 129];
        self.board().cords.iter().rev().find_map(|c| {
            self.path_points(c, &anchors, &mut buf)?
                .windows(2)
                .any(|w| {
                    segment_distance(p, w[0], w[1])
                        <= (c.width * (self.camera.zoom / self.ui_scale) / 2. + 3.).max(6.) + extra
                })
                .then_some(c.id)
        })
    }
    // Desenha as ligações a partir das âncoras visíveis.
    pub(super) fn draw_connections(&self, anchors: &HashMap<Id, Point>) {
        let hovered = self.hover_pin();
        let g = &self.graphics;
        let mut buf = [Point::default(); 129];
        // Com muitas ligações, indexa os pinos uma vez por desenho.
        let indice = (self.board().cords.len() >= 64).then(|| self.board().images.iter()
            .flat_map(|i| i.pinos().map(move |(id,p)| (id,(i,p)))).collect::<HashMap<_,_>>());
        for c in &self.board().cords {
            let Some(path) = self.path_points(c, anchors, &mut buf) else {
                continue;
            };
            #[cfg(test)]
            if self.board().cords.first().map(|f| f.id) == Some(c.id) {
                crate::window::drag_bench::sample(
                    path[path.len() / 2],
                    path[0],
                    matches!(self.gesture, Some(Gesture::Move { .. })),
                );
            }
            // Compartilha a máscara do elemento com a região entre a ponta e o pescoço.
            let ends = [c.from, c.to].map(|id| {
                let (i, pin) = match &indice {
                    Some(mapa) => mapa[&id],
                    None => {
                        let i = self.board().dono_pino(id).unwrap();
                        (i, i.pino(id).unwrap())
                    }
                };
                let tip = anchors[&id] - pin.neck_offset() * self.logical_camera().zoom;
                let alpha = if hovered == Some(id) {
                    1.-self.settings.intensity.min(100) as f32/100.
                } else {
                    self.hover.borrow().pin_alpha(i.id, tip)
                };
                hover::End {
                    center: anchors[&id],
                    size: pin.size * (self.camera.zoom / self.ui_scale),
                    alpha: pin.opacity * alpha,
                }
            });
            let masked = self.hover.borrow_mut().begin(g, c.id, c.opacity, ends, path,
                c.width * (self.camera.zoom / self.ui_scale));
            let selected = matches!(self.selection,Some(Selection::Cord(id)) if id==c.id || self.cordas_extras.contains(&c.id));
            let width = (c.width * (self.camera.zoom / self.ui_scale)) as f32;
            if selected {
                for w in path.windows(2) {
                    g.line(w[0], w[1], rgb(0xffffff), width + 2.);
                }
            }
            if c.rope {
                self.fiber(path, width, c.color);
            } else {
                for w in path.windows(2) {
                    g.line(w[0], w[1], rgb(c.color), width);
                    if width >= 1. && w[0] != path[0] {
                        g.dot(w[0].x as f32, w[0].y as f32, width / 2., c.color);
                    }
                }
            }
            if masked {
                unsafe {
                    g.context.PopLayer();
                }
            }
            if selected && !c.rope {
                let p = (path[0] + path.last().copied().unwrap()) / 2. + c.bend * (self.camera.zoom / self.ui_scale);
                g.dot(p.x as f32, p.y as f32, 6., 0xffffff);
                g.dot(p.x as f32, p.y as f32, 3.5, 0x202020);
            }
        }
    }
    // Posiciona a barra contextual da seleção.
    pub(super) fn bar(&self) -> Option<(BoxF, u32, f64, bool, bool)> {
        // Durante a escrita, oculta a barra e suas áreas de clique.
        if self.editing() || self.tool==Tool::Cord && matches!(self.selection,Some(Selection::Image(_))) { return None; }
        let (loc, c, size, cord, loose) = match self.selection? {
            Selection::Image(id) if self.selected.len() == 1 => {
                let i = self.board().image(id)?;
                if i.shape.is_some_and(|s| s.kind == crate::model::Kind::Line) {
                    return None;
                }
                let (a, s) = self.controls_bounds(i);
                (
                    // Se faltar altura, desloca para o lado da alça de giro.
                    if !i.loose() {
                        // Reserva espaço para a alça projetada em cada nível de zoom.
                        let limite = self.rotation_handle().map_or(a.y-46., |(_,_,h)| (h.y-14.).min(a.y-46.));
                        let y=(limite-52.).max(70.);
                        let dx=if y+40.>limite {if i.pin.is_some() {120.} else {56.}} else {0.};
                        let center=a.x+s.x/2.;
                        Point::new((center+if center+dx+32.>self.view().x {-dx}else{dx}).max(100.),y)
                    } else {a + Point::new(s.x / 2., s.y + 14.)},
                    i.pin.as_ref().map_or(0, |p| p.color),
                    i.pin.as_ref().map_or(0., |p| p.size),
                    false,
                    i.loose(),
                )
            }
            Selection::Cord(id) => {
                let c = self.board().cords.iter().find(|c| c.id == id)?;
                let (a, b) = self.endpoints(id)?;
                (
                    (a + b) / 2.
                        + if c.rope {
                            Point::new(
                                0.,
                                crate::rope::sag(self.world(a), self.world(b)) * (self.camera.zoom / self.ui_scale),
                            )
                        } else {
                            c.bend * (self.camera.zoom / self.ui_scale)
                        }
                        + Point::new(0., 34.),
                    c.color,
                    c.width,
                    true,
                    false,
                )
            }
            _ => return None,
        };
        let v = self.view();
        // A linha simples tem um botão para restaurar a reta.
        let width = if cord || loose {
            if self.simple_line() { 288. } else if cord { 248. } else { 208. }
        } else if matches!(self.selection,Some(Selection::Image(id)) if self.pin_target==Some(id))
            && self.pin_slide.open == (size > 0.)
        {
            44. + 164. * self.pin_slide.amount() as f64
        } else if size > 0. {
            208.
        } else {
            44.
        };
        let x = (loc.x - width / 2.).clamp(8., (v.x - width - 8.).max(8.));
        let y = loc.y.clamp(70., (v.y - 106.).max(70.));
        Some((
            self.numero.as_ref().filter(|a|matches!(a.campo,Medida::Estilo)).and_then(|a|a.barra).unwrap_or_else(||rect(x as f32, y as f32, width as _, 40.)),
            c,
            size,
            cord,
            loose,
        ))
    }
    // Guarda a amostra apenas para o recolhimento visual.
    fn animate_pin(&mut self, id: Id, open: bool) {
        if open && let Some(pin) = self.board().image(id).and_then(|i| i.pin.as_ref()) {
            self.pin_sample = (pin.color, pin.size);
        }
        if self.pin_target != Some(id) || self.pin_slide.open != open {
            self.pin_slide = Slide {
                open,
                ..Default::default()
            };
        }
        self.pin_target = Some(id);
        self.pin_slide.flip();
    }
    // Mantém o menu dentro do monitor.
    fn simple_line(&self) -> bool {
        matches!(self.selection,Some(Selection::Cord(id)) if self.board().cords.iter().any(|c|c.id==id&&!c.rope))
    }
    // Exibe os ajustes de pinos e cordas.
    pub(super) fn draw_styles(&self) {
        if self.gesture.is_some() || self.popup!=0 {
            return;
        }
        let Some((r, c, size, cord, _)) = self.bar() else {
            return;
        };
        let g = &self.graphics;
        let t = &self.theme;
        let x = r.left;
        let y = r.top;
        let grain = self.settings.grain;
        g.panel(r, grain);
        let id = if cord {32} else {2};
        // Revela cada botão quando há espaço entre as extremidades.
        g.icon(x + 22., y + 20., id, 0xffffff);
        // Arredondamento evita perder o último botão com coordenadas fracionárias.
        let w = (r.right - x).round();
        if w >= 88. {
            g.divider(x + 44., y, 40.);
        }
        let (c, shown) = if size == 0. && w > 44. {
            self.pin_sample
        } else {
            (c, size)
        };
        // Pino do elemento: tamanho ao centro e cor à direita.
        if shown > 0. {
            if w >= 88. { g.icon(x + 64., y + 20., 8, 0xffffff); }
            if w >= 128. {
                t.text(g, &format!("{shown:.0}"), rect(x + 84., y, 40., 40.), 6, 0xffffff);
            }
            if w >= 168. { g.icon(x + 144., y + 20., 7, 0xffffff); }
            if w >= 208. {
                g.divider(x + 164., y, 40.);
                let cor_x = r.right - 22.;
                if cord { g.divider(cor_x - 22., y, 40.); }
                g.dot(cor_x, y + 20., 10., 0x707070);
                g.dot(cor_x, y + 20., 9., c);
            }
        }
        if cord {
            g.icon(x + 184., y + 20., 19, 0xffffff);
            if self.simple_line() && let Some(Selection::Cord(id)) = self.selection {
                let curved = self.board().cords.iter().any(|c| c.id == id && c.bend.length() >= 0.01);
                g.chalk_alpha(x + 224., y + 20., 5, 0xffffff, if curved { 1. } else { 0.25 });
            }
        }
    }
    // Altera cor ou dimensão da seleção.
    pub(super) fn set_style(&mut self, color: Option<u32>, delta: f64) {
        self.update_style(color, None, delta);
    }
    // Confirma cor e opacidade na mesma ação.
    pub(super) fn update_style(&mut self, color: Option<u32>, alpha: Option<f32>, delta: f64) {
        let before = self.board().clone();
        match self.selection {
            Some(Selection::Image(id)) => {
                if let Some(i) = self.editor.board.image_mut(id)
                    && !(i.loose() && i.locked)
                    && let Some(pin) = i.pin.as_mut()
                {
                    pin.opacity = alpha.unwrap_or(pin.opacity);
                    pin.color = color.unwrap_or(pin.color);
                    pin.size = (pin.size + 4. * delta).clamp(4., 256.);
                    if i.asset == 0 && i.text.is_none() && i.shape.is_none() {
                        let size = Point::new(pin.size, pin.size);
                        i.position = i.position + (i.size - size) / 2.;
                        i.size = size;
                    }
                }
            }
            Some(Selection::Cord(id)) => {
                for c in self.editor.board.cords.iter_mut().filter(|c| c.id == id || self.cordas_extras.contains(&c.id)) {
                    c.opacity = alpha.unwrap_or(c.opacity);
                    c.color = color.unwrap_or(c.color);
                    c.width = (c.width + delta).clamp(1., 80.);
                }
            }
            _ => {}
        }
        self.commit(before, Assets::new());
    }
    // Aplica o controle contextual acionado.
    pub(super) fn style_click(&mut self, p: Point) -> bool {
        let Some((r, c, size, cord, loose)) = self.bar() else {
            self.popup = 0;
            return false;
        };
        let x = p.x - r.left as f64;
        if !inside(p, r) {
            return false;
        }
        if cord && x<44. {
            self.delete();
        } else if cord && x >= 164. && x < (r.right-r.left-44.) as f64 {
            let before = self.board().clone();
            if let Some(Selection::Cord(id)) = self.selection {
                for c in self.editor.board.cords.iter_mut().filter(|c| c.id == id || self.cordas_extras.contains(&c.id)) {
                    if x < 204. { c.rope = !c.rope; }
                    else if !c.rope { c.bend = Point::default(); }
                }
                self.commit(before, Assets::new());
            }
        } else if (x < 44. || size == 0.) && !cord && !loose {
            if let Some(Selection::Image(id)) = self.selection {
                let before = self.board().clone();
                self.animate_pin(id, size > 0.);
                self.switch_pin(id);
                self.commit(before, Assets::new());
            }
        } else if size > 0. && x >= 44. && (r.right - r.left).round() >= 208. {
            if x < 84. {
                self.set_style(None, -1.);
            } else if x >= 164. {
                self.open_connection_color(r, c);
            } else if x >= 124. {
                self.set_style(None, 1.);
            }
        }
        true
    }
}
#[test]
// Teste de regressão de ancoragem, estilos e edição das cordas com verificação das condições esperadas.
fn control_moves_midpoint() {
    let p = curve(Point::default(), Point::new(100., 0.), Point::new(0., 64.));
    assert_eq!(p[p.len() / 2], Point::new(50., 64.));
}
