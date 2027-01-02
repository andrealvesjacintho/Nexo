// Um painel atende aos padrões da ferramenta e à edição de um ou mais pinos.
use super::*;
use crate::model::Ink;

// Clareia o realce no fundo escuro sem perder o matiz do pino.
fn realce_pino(cor: u32, base: u32, peso: u32) -> u32 {
    let canal = |n: u32| (base + ((cor >> n) & 255) * peso / 255) << n;
    canal(16) | canal(8) | canal(0)
}

#[test]
fn realce_acompanha_pino() {
    assert_eq!(realce_pino(0x0000ff, 92, 163), 0x5c5cff);
    assert_eq!(realce_pino(0x00ff00, 20, 24), 0x142c14);
    assert_eq!(realce_pino(0xffffff, 92, 163), 0xffffff);
}

impl App {
    pub(super) fn switch_pin(&mut self, id: Id) {
        let fresh = self
            .board()
            .image(id)
            .is_some_and(|i| i.pin.is_none() && i.inactive_pin.is_none());
        self.editor.board.toggle_pin(id);
        if fresh && let Some(i) = self.editor.board.image_mut(id) && let Some(p)=i.pin.as_mut() {
            *p = self.settings.pin.clone().para_elemento(i.size);
        }
    }
    pub(super) fn open_pins(&mut self, p: Point, defaults: bool) {
        self.menu = false;
        self.cord_menu = false;
        self.pin_context_id = None;
        self.popup = if defaults { 2 } else { 1 };
        // Só a ferramenta lateral usa coordenadas fixas de tela.
        self.pin_origin = if defaults { p } else { self.world(p) };
    }
    pub fn context_at(&mut self, p: Point) {
        if self.modal() || self.home() || self.busy() || self.dragging() || self.focus {
            return;
        }
        if self.menu && inside(p / self.menu_factor(), self.settings_rect()) {
            return;
        }
        self.finish_edit();
        self.popup = 0;
        self.cursor = p;
        let y = self.sidebar() + 6.;
        let step = self.step_tool();
        if inside(p, rect(16., y, 54., step * 12.)) {
            let slot = ((p.y - y as f64) / step as f64) as usize;
            if slot == 2 {
                self.open_pins(Point::new(80., p.y - 24.), true)
            } else if matches!(slot, 3 | 6..=11) {
                self.controls(p);
            }
            return;
        }
        self.menu = false;
        self.cord_menu = false;
        let hit = self.pin_at(p).or_else(|| {
            self.board()
                .images
                .iter()
                .rev()
                .find(|i| {
                    let (a, s) = self.image_bounds(i);
                    self.vector_hit(i, p, a, s)
                })
                .map(|i| i.id)
        });
        self.tool = Tool::Select;
        // A corda pintada por cima também aceita o menu contextual.
        if self.pin_at(p).is_none()
            && !hit.is_some_and(|i| self.selected.contains(&i))
            && let Some(id) = self.cord_at(p)
        {
            self.selected.clear();
            self.cordas_extras.clear();
            self.selection = Some(Selection::Cord(id));
            return;
        }
        if let Some(id) = hit {
            let Some(dono) = self.board().dono_pino(id).map(|i| i.id) else { return };
            if !self.selected.contains(&dono) {
                self.pick_unit(dono, false)
            }
            if self.pins_now().next().is_some() {
                self.open_pins(p, false);
                self.pin_context_id = Some(id);
            }
        }
    }
    // A seleção coletiva continua editando todos os pinos. Um clique direto
    // num único pino modifica só aquele ponto e mantém o elemento selecionado.
    pub(super) fn pino_individual(&self) -> Option<Id> {
        if self.popup == 1 && self.selected.len() == 1 { self.pin_context_id } else { None }
    }
    fn pins_now(&self) -> impl Iterator<Item = &Pin> {
        let alvo = self.pino_individual();
        self.board()
            .images
            .iter()
            .filter(|i| self.selected.contains(&i.id) && !i.locked)
            .flat_map(|i| i.pinos())
            .filter(move |(id, _)| alvo.is_none_or(|n| n == *id))
            .map(|(_, p)| p)
    }
    pub(super) fn first_pin(&self) -> Option<&Pin> {
        if self.popup == 2 {
            Some(&self.settings.pin)
        } else {
            self.pins_now().next()
        }
    }
    pub(super) fn pins_box(&self) -> BoxF {
        if let Some(b)=self.numero.as_ref().filter(|a|matches!(a.campo,Medida::Painel)).and_then(|a|a.barra){return b}
        let v = self.view();
        // Fora do encaixe, acompanha a cabeça do PNG mesmo ao mover a câmera.
        if self.popup==1 && !self.encaixando()
            && let Some(id)=self.pin_context_id
            && let Some(pin)=self.board().dono_pino(id).and_then(|i|i.pino(id))
            && let Some(ponta)=self.board().pin_position(id) {
            let escala=pin.size*self.logical_camera().zoom/Pin::WIDTH;
            let base=self.screen(ponta);
            let x=base.x+(Pin::NECK.x-Pin::TIP.x)*escala;
            let acima=base.y-Pin::TIP.y*escala-56.;
            let y=if acima>=8. {acima} else {base.y+12.};
            return rect((x-106.).clamp(8.,(v.x-220.).max(8.)) as _,y.clamp(8.,(v.y-52.).max(8.)) as _,212.,44.)
        }
        // Desenho e clique seguem a mesma projeção da câmera.
        if let Some((f, _)) = self.moldura_pinos() {
            let (a, _) = f.bounds();
            let x = (f.center.x - 106.).clamp(8., (v.x - 220.).max(8.));
            return rect(x as _, (a.y-72.) as _, 212., 44.);
        }
        let origin = if self.popup == 1 { self.screen(self.pin_origin) } else { self.pin_origin };
        let mut y = origin.y;
        if y + 254. > v.y {
            y -= 254.
        }
        rect(
            origin.x.clamp(8., (v.x - 220.).max(8.)) as _,
            y.clamp(8., (v.y - 254.).max(8.)) as _,
            212.,
            246.,
        )
    }
    fn edit_pins(&mut self, op: impl Fn(&mut Pin, bool)) {
        if self.popup == 2 {
            op(&mut self.settings.pin, false);
            write_settings(&self.library.folder, &self.settings);
            return;
        }
        let before = self.board().clone();
        let alvo = self.pino_individual();
        for i in &mut self.editor.board.images {
            if i.locked || !self.selected.contains(&i.id) {
                continue;
            }
            let loose = i.loose();
            for (id, pin) in i.pinos_mut() {
                if alvo.is_none_or(|n| n == id) { op(pin, loose); }
            }
            if loose && let Some(pin) = &i.pin {
                let next = Point::new(pin.size, pin.size);
                i.position = i.position + (i.size - next) / 2.;
                i.size = next;
            }
        }
        if self.board() != &before {
            self.commit(before, Assets::new())
        }
    }
    pub(super) fn tint_pins(&mut self, c: Ink, rgb: bool, alpha: bool) {
        self.edit_pins(|p, _| {
            if rgb {
                p.color = c.rgb
            }
            if alpha {
                p.opacity = c.alpha
            }
        })
    }
    fn grid_uv(k: usize) -> Point {
        Point::new((k % 3) as f64 / 2., (k / 3) as f64 / 2.)
    }
    pub(super) fn click_pins(&mut self, p: Point) {
        let r = self.pins_box();
        let Some(pin) = self.first_pin().cloned() else {
            self.popup = 0;
            return;
        };
        let escolha = (0..9).filter(|_|self.popup==2 || self.encaixando()).find(|&k| inside(p, self.pin_cell(r, k)));
        if !inside(p, r) && escolha.is_none() {
            self.popup = 0;
            return;
        }
        let x = p.x as f32 - r.left;
        let y = p.y as f32 - r.top;
        if escolha.is_none() && y < 44. {
            match ((x / 42.) as usize).min(4) {
                4 => self.open_picker(
                    r,
                    Ink {
                        rgb: pin.color,
                        alpha: pin.opacity,
                    },
                    picker::Target::Pins,
                ),
                k @ (1 | 3) => self.edit_pins(|v, _| {
                    v.size = (pin.size + if k == 1 { -4. } else { 4. }).clamp(4., 256.)
                }),
                0 => self.edit_pins(|v, loose| {
                    if !loose {
                        v.auto = true;
                        v.offset = crate::model::top()
                    }
                }),
                _ => {}
            }
        } else {
            let Some(k) = escolha else {
                return;
            };
            self.edit_pins(|v, loose| {
                if !loose {
                    v.auto = false;
                    v.offset = Self::grid_uv(k)
                }
            });
            self.popup = 0;
        }
    }
    pub(super) fn draw_pins_panel(&self) {
        if self.popup == 0 {
            return;
        }
        let Some(pin) = self.first_pin() else { return };
        let mixed =
            |diff: fn(&Pin, &Pin) -> bool| self.popup == 1 && self.pins_now().any(|p| diff(pin, p));
        let pos = mixed(|a, b| a.offset != b.offset || a.auto != b.auto);
        let r = self.pins_box();
        let (x, y) = (r.left, r.top);
        let g = &self.graphics;
        let _anim=self.expandir(abertura::Painel::Pinos,r);
        let hover=if self.modal() || self.busy(){Point::new(-10000.,-10000.)}else{self.cursor};
        g.panel(r, self.settings.grain);
        for (k, icon) in [(1, 8), (3, 7), (0, 0)] {
            let cell = rect(x + 42. * k as f32 + 3., y + 4., 36., 36.);
            if inside(hover, cell) || k == 0 && pin.auto && !pos {
                g.round(cell, 10., 0x292929, 0);
            }
            g.icon(cell.left + 18., y + 22., icon, 0xffffff);
        }
        // O destaque fica atrás da amostra, inclusive quando há várias cores.
        let amostra = rect(x + 171., y + 4., 36., 36.);
        if inside(hover, amostra) {
            g.round(amostra, 10., 0x292929, 0);
        }
        g.dot(x + 189., y + 22., 11., 0x686868);
        g.dot(x + 189., y + 22., 10., pin.color);
        let cores_mistas = mixed(|a, b| a.color != b.color);
        let destaque = if cores_mistas { 0xaaaaaa } else { pin.color };
        if cores_mistas {
            // Uma única amostra cromática, compartilhada com o seletor.
            if let Some(wheel) = self.color_disc() {
                g.bitmap(wheel, rect(x + 179., y + 12., 20., 20.), 1.);
            }
        }
        let size = if mixed(|a, b| a.size != b.size) {
            "≠".to_owned()
        } else {
            format!("{:.0}", pin.size)
        };
        self.theme
            .text(g, &size, rect(x + 84., y, 42., 44.), 6, 0xffffff);
        if self.popup==1 && !self.encaixando() {return}
        let moldura = self.moldura_pinos();
        for k in 0..9 {
            let cell = self.pin_cell(r, k);
            let on = !pos && !pin.auto && pin.offset == Self::grid_uv(k);
            if moldura.is_none() {
            g.round(
                cell,
                10.,
                if on && g.claro.get() {
                    realce_pino(destaque,if inside(hover,cell){170}else{198},40)
                } else if on {
                    realce_pino(destaque, if inside(hover, cell) { 34 } else { 20 }, 24)
                } else if inside(hover, cell) {
                    0x292929
                } else {
                    0x141414
                },
                if on { realce_pino(destaque, 72, 155) } else { 0x242424 },
            );
            }
            let center = Point::new(((cell.left + cell.right)/2.) as _, ((cell.top + cell.bottom)/2.) as _);
            let tint = if on { realce_pino(destaque, 92, 163) } else { 0xe8e8e8 };
            // A seta do Nexo aponta para nordeste na orientação original.
            let angle = [-90., -45., 0., -135., 0., 45., 180., 135., 90.][k];
            if let Some((_,giro)) = moldura {
                let sobre = inside(hover,cell);
                let angulo = if k==4 {0.} else {angle+giro};
                let icone = if k==4 {9} else {15};
                let cor = if on {tint} else if sobre {0xffffff} else {0xdadada};
                // Contorno suave para manter o ícone legível também sobre papel branco.
                g.oriented(Frame::new(center-Point::new(14.,14.),Point::new(28.,28.),angulo), || {
                    let (x,y) = (center.x as f32,center.y as f32);
                    for (dx,dy) in [(-1.,0.),(1.,0.),(0.,-1.),(0.,1.)] {
                        g.chalk_scaled(x+dx,y+dy,icone,0,0.78,1.5);
                    }
                    g.chalk_scaled(x,y,icone,cor,1.,1.5);
                });
                continue;
            }
            let size = Point::new(28., 28.);
            g.oriented(Frame::new(center - size / 2., size, angle), || {
                g.icon(
                    center.x as _,
                    center.y as _,
                    if k == 4 { 9 } else { 15 },
                    tint,
                )
            });
        }
    }
    // Mantém as direções locais do elemento e reserva espaço para a barra de estilo.
    fn moldura_pinos(&self) -> Option<(Frame, f64)> {
        if self.popup != 1 { return None; }
        let id = self.pin_context_id?;
        let i = self.board().dono_pino(id)?;
        if i.loose() { return None; }
        let mut f = self.screen_frame(i);
        let v = self.view();
        let folga = i.pino(id).map_or(42., |p|
            (p.size*self.logical_camera().zoom*0.6+20.).max(42.));
        let largura = (v.x-124.).max(1.);
        let altura = (v.y-178.).max(1.);
        f.half = f.half + Point::new(folga,folga);
        let (_,s) = f.bounds();
        let fator = (largura/s.x).min(altura/s.y).min(1.);
        f.half = Point::new((f.half.x*fator).max(48.),(f.half.y*fator).max(48.));
        let h = f.bounds().1/2.;
        f.center.x = f.center.x.clamp(96.+h.x,(v.x-28.-h.x).max(96.+h.x));
        f.center.y = f.center.y.clamp(148.+h.y,(v.y-30.-h.y).max(148.+h.y));
        Some((f,i.angle()))
    }
    pub(super) fn pin_cell(&self, b: BoxF, i: usize) -> BoxF {
        if let Some((f,_)) = self.moldura_pinos() {
            let uv = Self::grid_uv(i);
            let centro = f.center + f.turn(Point::new((2.*uv.x-1.)*f.half.x,(2.*uv.y-1.)*f.half.y));
            return rect(centro.x as f32-16.,centro.y as f32-16.,32.,32.);
        }
        rect(
            b.left + 12. + (i % 3) as f32 * 64.,
            b.top + 48. + (i / 3) as f32 * 64.,
            60.,
            60.,
        )
    }
}
