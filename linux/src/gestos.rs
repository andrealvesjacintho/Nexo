//! Gestos medidos em pixels da janela. O histórico só recebe o resultado ao soltar o botão.
use super::*;
use arte::*;
use gtk::cairo::Context as C;
use std::time::Instant;

#[derive(Copy, Clone, PartialEq)]
enum Tipo {
    Camera,
    Caixa,
    Mover,
    Pino(Id),
    Giro(Frame),
    Escala(Frame, u8),
    Raio(Id),
    Recorte(Id, usize, Crop),
    Ponta(Id, usize),
    Curvar(Id),
    PontaCorda(Id, bool),
    CurvaCorda(Id),
    Criar(usize),
    Desenhar,
    Apagar,
}
pub struct Gesto {
    modo: Tipo,
    inicio: Point,
    camera: Camera,
    antes: Board,
    shift: bool,
    ids: BTreeSet<Id>,
    desenho: Vec<Point>,
}
pub enum Pedido {
    Nenhum,
    Escrever(Id),
    Link(String),
}
use Pedido::*;

fn perto(q: Point, pts: &[Point], raio: f64) -> bool {
    if pts.len() == 1 {
        return (pts[0] - q).length() <= raio;
    }
    pts.windows(2).any(|par| {
        let u = q - par[0];
        let v = par[1] - par[0];
        let t = ((u.x * v.x + u.y * v.y) / (v.x * v.x + v.y * v.y).max(1e-9)).clamp(0., 1.);
        (u - v * t).length() <= raio
    })
}
pub fn alvo(b: &Board, q: Point, z: f64) -> Option<Id> {
    b.images
        .iter()
        .rev()
        .find(|i| {
            if i.loose() {
                return false;
            }
            if let Some(f) = i.shape {
                return perto(q, &trajeto(i, f), 6. / z + f.width as f64 / 2.);
            }
            if !i.frame().intersects(q - p(5., 5.) / z, q + p(5., 5.) / z) {
                return false;
            }
            if let Some(d) = &i.drawing {
                return perto(
                    q,
                    &trilha(i, d),
                    5. / z + d.width * i.size.x.min(i.size.y) / 2.,
                );
            }
            i.frame().inset(q) >= 0.
        })
        .map(|i| i.id)
}
fn no(b: &Board, id: Id) -> Option<Point> {
    b.no_pino(id)
}
fn pin_at(b: &Board, q: Point, z: f64) -> Option<Id> {
    b.ancoras().rev().find_map(|(id, _, pin, a)| {
        let centro = a + (Pin::HEAD - Pin::TIP) * (pin.size / Pin::WIDTH);
        ((a - q).length().min((centro - q).length()) <= (pin.size * 0.25).max(7. / z))
            .then_some(id)
    })
}
// A prévia e o clique apontam para a mesma extremidade.
fn alvo_corda(b: &Board, q: Point, z: f64) -> Option<Id> {
    // Mesmo com os alvos de clique sobrepostos, a ponta mais perto ganha.
    if let Some(i) = pin_at(b, q, z).and_then(|id| b.dono_pino(id)) {
        return Some(b.pino_proximo(i, q));
    }
    let i = b.image(alvo(b, q, z)?)?;
    i.shape.is_none().then(|| b.pino_proximo(i, q))
}
fn cabo(b: &Board, q: Point, z: f64) -> Option<Id> {
    b.cords
        .iter()
        .rev()
        .find(|c| fio(b, c).is_some_and(|pts| perto(q, &pts, c.width / 2. + 6. / z)))
        .map(|c| c.id)
}
fn trava(v: Point, shift: bool) -> Point {
    if !shift {
        v
    } else if v.x.abs() >= v.y.abs() {
        p(v.x, 0.)
    } else {
        p(0., v.y)
    }
}
fn soltar(i: &mut Image, ids: &BTreeSet<Id>) {
    if let Some(s) = &mut i.shape {
        for j in 0..2 {
            if s.links[j].is_some_and(|(id, _)| !ids.contains(&id)) {
                s.links[j] = None;
                s.edge_uv[j] = None
            }
        }
    }
}
fn centro(a: Point, b: Point, d: Point) -> Point {
    (a + b) / 2. + d
}
fn rodada(f: Frame, z: f64) -> Point {
    f.center + f.turn(p(0., -f.half.y - 32. / z))
}
fn bola_raio(i: &Image, z: f64) -> Point {
    let r = i.size.x.min(i.size.y);
    let o = (i.corner_radius * r + 15. / z).min(r * 0.46);
    i.frame().project(i.position + p(o, o))
}
fn quadro_selecao(b: &Board, ids: &BTreeSet<Id>) -> Option<Frame> {
    let i = b.image(*ids.first()?)?;
    if ids.len() == 1 {
        return (i.rotatable() && !i.loose()).then_some(i.frame());
    }
    let mut eixo = Frame::new(
        Point::default(),
        Point::default(),
        if i.group != 0
            && b.images
                .iter()
                .all(|f| (f.group == i.group) == ids.contains(&f.id))
        {
            i.group_angle
        } else {
            0.
        },
    );
    let mut a = p(f64::INFINITY, f64::INFINITY);
    let mut z = a * (-1.);
    for item in b.images.iter().filter(|x| ids.contains(&x.id)) {
        let frame = item.frame();
        let pts = if let Some(f) = item.shape {
            trajeto(item, f)
        } else {
            (0..4).map(|n| frame.corner(n)).collect()
        };
        for ponto in pts {
            let q = eixo.undo(ponto);
            a.x = a.x.min(q.x);
            a.y = a.y.min(q.y);
            z.x = z.x.max(q.x);
            z.y = z.y.max(q.y);
        }
    }
    eixo.center = eixo.turn((a + z) / 2.);
    eixo.half = (z - a) / 2.;
    Some(eixo)
}
fn transformar(b: &mut Board, ids: &BTreeSet<Id>, origem: Point, fator: f64, graus: f64) {
    let eixo = Frame::new(Point::default(), Point::default(), graus);
    let rodar = |q: Point| origem + eixo.turn(q - origem) * fator;
    let angulo = |grau: f64| (grau + graus + 180.).rem_euclid(360.) - 180.;
    for i in b.images.iter_mut().filter(|i| ids.contains(&i.id)) {
        soltar(i, ids);
        if i.group != 0 {
            i.group_angle = angulo(i.group_angle);
            for x in &mut i.inner {
                x.1 = angulo(x.1)
            }
        }
        if let Some(f) = i.shape {
            let (a, h) = f.ends(i.position, i.size);
            i.stretch(rodar(a), rodar(h), false, false);
            i.shape.as_mut().unwrap().bend = f.bend.map(|d| eixo.turn(d) * fator);
        } else {
            let novo = rodar(i.frame().center);
            i.size = i.size * fator;
            i.position = novo - i.size / 2.;
            if !i.loose() {
                i.rotation = angulo(i.rotation);
            }
            if let Some(t) = i.text.as_mut().filter(|_| fator != 1.) {
                for r in &mut Arc::make_mut(t).runs {
                    r.style.size = (r.style.size as f64 * fator).round().clamp(1., 2048.) as u16;
                }
            }
            for (_, pin) in i.pinos_mut() {
                pin.size = (pin.size * fator).clamp(4., 256.)
            }
        }
    }
    let pontas = b.pontas(ids);
    for l in b
        .cords
        .iter_mut()
        .filter(|c| pontas.contains(&c.from) && pontas.contains(&c.to))
    {
        l.bend = eixo.turn(l.bend) * fator;
        l.width = (l.width * fator).clamp(1., 80.);
    }
}
fn mudar_ponta(b: &mut Board, id: Id, j: usize, q: Point, z: f64, shift: bool) {
    let hit = b.nearest_edge(q, 11. / z);
    if let Some(i) = b.image_mut(id)
        && let Some(f) = i.shape
    {
        let (a, h) = f.ends(i.position, i.size);
        i.stretch(
            if j == 0 { h } else { a },
            hit.map_or(q, |v| v.0),
            j == 0,
            shift && hit.is_none(),
        );
        let f = i.shape.as_mut().unwrap();
        f.links[j] = hit.map(|v| (v.1, v.2));
        f.edge_uv[j] = hit.map(|v| v.3);
    }
}
impl Sessao {
    fn caixa(&self) -> Option<Frame> {
        quadro_selecao(self.b(), &self.ids)
    }
    pub fn conector(&self) -> Option<&Cord> {
        self.b().cords.iter().find(|l| Some(l.id) == self.corda)
    }
    fn pegar(&self, q: Point) -> Option<Tipo> {
        let z = self.camera.zoom;
        let t = 9. / z;
        let perto = |a: Point| (a - q).length() < t;
        if let Some((id, crop)) = self.recorte
            && let Some(i) = self.b().image(id)
        {
            let f = i.full_photo();
            return Some(Tipo::Recorte(
                id,
                crop.handles()
                    .iter()
                    .position(|&uv| perto(f.edge_point(uv)))
                    .unwrap_or(8),
                crop,
            ));
        }
        if let Some(c) = self.conector() {
            let a = no(self.b(), c.from)?;
            let b = no(self.b(), c.to)?;
            if perto(a) || perto(b) {
                return Some(Tipo::PontaCorda(c.id, perto(a)));
            }
            if !c.rope && perto(centro(a, b, c.bend)) {
                return Some(Tipo::CurvaCorda(c.id));
            }
        }
        if !self.livre() {
            return None;
        }
        if let Some(i) = self.unica() {
            if let Some(f) = i.shape {
                let (a, b) = f.ends(i.position, i.size);
                if perto(a) || perto(b) {
                    return Some(Tipo::Ponta(i.id, usize::from(!perto(a))));
                }
                if perto(centro(a, b, f.bend.unwrap_or_default())) {
                    return Some(Tipo::Curvar(i.id));
                }
            } else if i.asset != 0
                && !i.polaroid()
                && i.group == 0
                && i.size.x.min(i.size.y) * z > 42.
                && perto(bola_raio(i, z))
            {
                return Some(Tipo::Raio(i.id));
            }
        }
        if let Some(f) = self.caixa() {
            if perto(rodada(f, z)) {
                return Some(Tipo::Giro(f));
            }
            for k in 0..4 {
                if perto(f.corner(k)) {
                    return Some(Tipo::Escala(f, k));
                }
            }
        }
        None
    }
    pub fn cursor_nome(&self, ctrl: bool) -> &'static str {
        let q = self.mundo(self.cursor);
        let z = self.camera.zoom;
        let handle = self
            .gesto
            .as_ref()
            .map(|g| g.modo)
            .or_else(|| self.pegar(q));
        if let Some(tipo) = handle {
            return match tipo {
                Tipo::Escala(_, 0 | 3) => "nwse-resize",
                Tipo::Escala(..) => "nesw-resize",
                Tipo::Giro(_) => "grab",
                Tipo::Pino(_) | Tipo::Mover | Tipo::Camera | Tipo::Recorte(..) => "grabbing",
                _ => "crosshair",
            };
        }
        if self.ferramenta == 1 {
            return "grab";
        }
        if self.ferramenta == 4 {
            return "text";
        }
        if self.ferramenta != 0 {
            return "crosshair";
        }
        if ctrl && self.link(q).is_some() {
            return "pointer";
        }
        if pin_at(self.b(), q, z).is_some() {
            return "grab";
        }
        if alvo(self.b(), q, z).is_some() || cabo(self.b(), q, z).is_some() {
            "pointer"
        } else {
            "default"
        }
    }
    fn link(&self, q: Point) -> Option<String> {
        let id = alvo(self.b(), q, self.camera.zoom)?;
        let i = self.b().image(id)?;
        let t = i.text.as_ref()?;
        let mut k = indice(i, q, *self.deslocamento.get(&id).unwrap_or(&0.))?;
        for r in &t.runs {
            if k < r.len as usize {
                return r.style.link.as_deref().map(String::from);
            }
            k -= r.len as usize;
        }
        None
    }
    pub fn cancelar(&mut self) {
        if let Some(g) = self.gesto.take() {
            self.camera = g.camera;
            *self.m() = g.antes;
            self.ids = g.ids;
            self.atualizar()
        }
    }
    pub fn cortar(&mut self, aplicar: bool) -> Result<()> {
        if let Some((id, crop)) = self.recorte.take()
            && aplicar
        {
            let antes = self.b().clone();
            if let Some(i) = self.m().image_mut(id) {
                i.apply_crop(crop)
            }
            self.terminar(antes)?;
        }
        Ok(())
    }
    fn iniciar(&mut self, modo: Tipo, shift: bool) {
        let q = self.mundo(self.cursor);
        self.gesto = Some(Gesto {
            modo,
            shift,
            inicio: self.cursor,
            camera: self.camera,
            antes: self.b().clone(),
            ids: self.ids.clone(),
            desenho: vec![q],
        });
    }
    // A pausa da ferramenta P termina na borda do elemento, a da corda termina no pino.
    fn verificar_saida_do_elemento(&mut self, q: Point) {
        if self.ferramenta == 2 && let Some(id) = self.pausa
            && !self.b().dentro_do_elemento_fixado(id, q)
        {
            self.trocar(0);
        }
    }
    pub fn pressionar(
        &mut self,
        tela: Point,
        botao: u32,
        duplo: bool,
        m: gdk::ModifierType,
        espaco: bool,
        pref: &Preferencias,
    ) -> Result<Pedido> {
        self.cancelar();
        self.cursor = tela;
        let shift = m.contains(gdk::ModifierType::SHIFT_MASK);
        let ctrl = m.contains(gdk::ModifierType::CONTROL_MASK);
        let q = self.mundo(tela);
        let z = self.camera.zoom;
        if botao == 2 || botao == 3 || espaco || self.ferramenta == 1 {
            self.iniciar(Tipo::Camera, shift);
            return Ok(Nenhum);
        }
        if botao != 1 {
            return Ok(Nenhum);
        }
        if let Some((id, _)) = self.recorte {
            let f = self.b().image(id).unwrap().full_photo();
            if f.inset(q) < -9. / z {
                self.cortar(true)?;
                return Ok(Nenhum);
            }
        }
        self.verificar_saida_do_elemento(q);
        let pin = pin_at(self.b(), q, z);
        let item = alvo(self.b(), q, z);
        if self.ferramenta == 3 {
            if let Some(id) = alvo_corda(self.b(), q, z) {
                self.ligar(id, pref.barbante)?
            } else {
                // Com a corda, arrastar no fundo seleciona as origens da próxima ligação.
                self.pausa = None;
                self.ids.clear();
                if shift {
                    self.ids.extend(self.origens.iter().copied());
                }
                self.origens.clear();
                self.iniciar(Tipo::Caixa, shift);
            }
            return Ok(Nenhum);
        }
        if self.ferramenta == 2 || self.ferramenta == 0 {
            if let Some(id) = pin.filter(|_| self.recorte.is_none() && self.corda.is_none()) {
                let Some(dono) = self.b().dono_pino(id).map(|i| i.id) else { return Ok(Nenhum) };
                self.selecionar(dono, shift);
                if self.ids.contains(&dono) {
                    self.pino_ativo = Some(id);
                    if self.livre() {
                        self.iniciar(Tipo::Pino(id), shift)
                    }
                }
                return Ok(Nenhum);
            }
        }
        match self.ferramenta {
            2 => {
                let antes = self.b().clone();
                let id = if let Some(id) = item {
                    if self
                        .b()
                        .image(id)
                        .is_some_and(|i| i.locked || i.shape.is_some())
                    {
                        return Ok(Nenhum);
                    }
                    if self.b().pin_position(id).is_none() {
                        self.m().toggle_pin(id);
                        id
                    } else {
                        let offset = self.b().image(id).unwrap().pin_uv(q);
                        let pin = Pin { offset, ..Pin::default().para_elemento(self.b().image(id).unwrap().size) };
                        let Some(novo) = self.m().adicionar_pino(id, pin) else { return Ok(Nenhum) };
                        novo
                    }
                } else {
                    self.m().add_pin(q)
                };
                let dono = self.b().dono_pino(id).unwrap().id;
                self.selecionar(dono, false);
                self.pino_ativo = Some(id);
                self.terminar(antes)?;
                self.pausa = item;
            }
            4..=7 => {
                // Como no Windows, a alça central visível tem prioridade sobre um novo traço.
                if matches!(self.ferramenta, 6 | 7)
                    && !m.contains(gdk::ModifierType::ALT_MASK)
                    && let Some(alca @ Tipo::Curvar(_)) = self.pegar(q)
                {
                    self.iniciar(alca, shift);
                } else {
                    self.iniciar(Tipo::Criar(self.ferramenta), shift);
                }
            }
            8 | 9 => self.iniciar(Tipo::Desenhar, shift),
            10 => {
                self.iniciar(Tipo::Apagar, shift);
                self.apagar(q);
            }
            _ => {
                if ctrl && let Some(url) = self.link(q) {
                    return Ok(Link(url));
                }
                if duplo
                    && self.recorte.is_none()
                    && let Some(id) = item
                    && let Some(i) = self.b().image(id).filter(|i| !i.locked)
                {
                    if i.text.is_some() && (!i.polaroid() || i.pin_uv(q).y >= 0.8) {
                        return Ok(Escrever(id));
                    }
                    if i.asset != 0 {
                        let crop = i.crop.unwrap_or_default();
                        self.selecionar(id, false);
                        self.recorte = Some((id, crop));
                        return Ok(Nenhum);
                    }
                }
                if let Some(h) = self.pegar(q).filter(|_| !shift || self.corda.is_none()) {
                    self.iniciar(h, shift);
                    return Ok(Nenhum);
                }
                if let Some(id) = cabo(self.b(), q, z) {
                    self.ids.clear();
                    self.pino_ativo = None;
                    // Shift inclui ou retira apenas a corda clicada.
                    if shift && let Some(atual)=self.corda {
                        if atual==id { self.corda=self.cordas_extras.pop(); }
                        else if let Some(k)=self.cordas_extras.iter().position(|&n|n==id){self.cordas_extras.remove(k);}
                        else { self.cordas_extras.push(atual); self.corda=Some(id); }
                    } else { self.cordas_extras.clear(); self.corda=Some(id); }
                    return Ok(Nenhum);
                }
                self.corda = None;
                self.pino_ativo = None;
                if let Some(id) = item {
                    if shift || !self.ids.contains(&id) {
                        self.selecionar(id, shift);
                    }
                    if !shift && self.livre() {
                        if m.contains(gdk::ModifierType::ALT_MASK) {
                            let f = self.fragmento()?;
                            let antes = self.b().clone();
                            let ids = self.ids.clone();
                            self.anexar(f, p(0., 0.))?;
                            self.iniciar(Tipo::Mover, false);
                            let g = self.gesto.as_mut().unwrap();
                            g.antes = antes;
                            g.ids = ids;
                        } else {
                            self.iniciar(Tipo::Mover, false)
                        }
                    }
                } else {
                    if !shift {
                        self.ids.clear()
                    }
                    self.iniciar(Tipo::Caixa, shift);
                }
            }
        }
        Ok(Nenhum)
    }
    fn apagar(&mut self, q: Point) {
        if let Some(id) = alvo(self.b(), q, self.camera.zoom)
            && self
                .b()
                .image(id)
                .is_some_and(|i| i.drawing.is_some() && !i.locked)
        {
            self.m().delete_image(id);
        }
    }
    pub fn movimento(&mut self, tela: Point, shift: bool) {
        let anterior = self.cursor;
        self.cursor = tela;
        self.altar = shift;
        let z = self.camera.zoom;
        let q = self.mundo(tela);
        let Some(mut g) = self.gesto.take() else {
            self.verificar_saida_do_elemento(q);
            if self.ferramenta == 3 && let Some(id) = self.pausa
                && pin_at(self.b(), q, z) != Some(id)
                && self.origens.is_empty()
            {
                self.trocar(0)
            }
            return;
        };
        g.shift = shift;
        let delta = tela - g.inicio;
        let inicio = g.desenho[0];
        match g.modo {
            Tipo::Camera => {
                self.camera = g.camera;
                self.camera.pan(delta);
            }
            Tipo::Caixa | Tipo::Criar(_) | Tipo::PontaCorda(..) => {}
            Tipo::Mover if delta.length() > 2. || g.desenho.len() > 1 => {
                // Guarda o deslocamento já aplicado, inclusive na primeira cópia com Alt.
                let aplicado = g.desenho.get(1).copied().unwrap_or_default();
                let total = trava(delta, shift) / z;
                if g.desenho.len() == 1 {
                    g.desenho.push(total)
                } else {
                    g.desenho[1] = total
                }
                for i in &mut self.editor.board.images {
                    if self.ids.contains(&i.id) {
                        soltar(i, &self.ids);
                        i.position = i.position + total - aplicado;
                    }
                }
            }
            Tipo::Mover => {}
            Tipo::Pino(id) => {
                if (delta.length() > 2. || g.desenho.len() > 1)
                    && let Some(dono) = self.b().dono_pino(id).map(|i| i.id)
                    && let Some(i) = self.m().image_mut(dono)
                {
                    if g.desenho.len() == 1 {
                        g.desenho.push(q)
                    }
                    if i.loose() {
                        i.position = q - i.size / 2.
                    } else {
                        let mut uv = i.pin_uv(q);
                        if shift {
                            uv = p((uv.x * 2.).round(), (uv.y * 2.).round()) / 2.
                        }
                        if let Some((_,pin)) = i.pinos_mut().find(|(n,_)| *n == id) {
                            pin.auto = false;
                            pin.offset = uv
                        }
                    }
                }
            }
            Tipo::Raio(id) => {
                if let Some(i) = self.m().image_mut(id) {
                    let span = i.size.x.min(i.size.y);
                    let a = i.frame().unproject(q) - i.position;
                    i.corner_radius = ((a.x + a.y - 30. / z) / (span * 2.)).clamp(0., 0.5);
                }
            }
            Tipo::Recorte(id, k, crop) => {
                if let Some(i) = self.b().image(id) {
                    let f = i.full_photo();
                    let v = if k == 8 {
                        f.undo(q - inicio)
                    } else {
                        f.undo(q - f.center) + f.half
                    };
                    let uv = p(v.x / f.half.x, v.y / f.half.y) / 2.;
                    let novo = if k == 8 {
                        let d = p(
                            uv.x.clamp(-crop.a.x, 1. - crop.b.x),
                            uv.y.clamp(-crop.a.y, 1. - crop.b.y),
                        );
                        Crop {
                            a: crop.a + d,
                            b: crop.b + d,
                        }
                    } else {
                        crop.drag(k, uv, shift)
                    };
                    if novo.valid() {
                        self.recorte = Some((id, novo));
                    }
                }
            }
            Tipo::Giro(f) => {
                let a = inicio - f.center;
                let b = q - f.center;
                let mut graus = (b.y.atan2(b.x) - a.y.atan2(a.x)).to_degrees();
                if shift {
                    let r = f.sin.atan2(f.cos).to_degrees();
                    graus = ((graus + r) / 15.).round() * 15. - r;
                }
                self.editor.board = g.antes.clone();
                transformar(&mut self.editor.board, &self.ids, f.center, 1., graus)
            }
            Tipo::Escala(f, k) => {
                let base = f.corner(k ^ 3);
                let d = f.corner(k) - base;
                let u = q - base;
                let k = ((u.x * d.x + u.y * d.y) / (d.x * d.x + d.y * d.y).max(1e-6))
                    .clamp(0.002, 1024.);
                self.editor.board = g.antes.clone();
                transformar(&mut self.editor.board, &self.ids, base, k, 0.)
            }
            Tipo::Ponta(id, j) => mudar_ponta(self.m(), id, j, q, z, shift),
            Tipo::Curvar(id) => {
                if let Some(i) = self.m().image_mut(id)
                    && let Some(f) = &mut i.shape
                {
                    let (a, b) = f.ends(i.position, i.size);
                    f.bend = Some(q - (a + b) / 2.);
                }
            }
            Tipo::CurvaCorda(id) => {
                if let Some(c) = self.conector()
                    && let (Some(a), Some(b)) = (no(self.b(), c.from), no(self.b(), c.to))
                    && let Some(f) = self.m().cords.iter_mut().find(|l| l.id == id)
                {
                    f.bend = q - (a + b) / 2.
                }
            }
            Tipo::Desenhar => {
                if (q - *g.desenho.last().unwrap()).length() * z >= 1. {
                    g.desenho.push(q)
                }
            }
            Tipo::Apagar => self.apagar(q),
        }
        if anterior != tela {
            self.m().follow_corners();
        }
        self.gesto = Some(g);
    }
    pub fn liberar(&mut self, tela: Point, shift: bool, pref: &Preferencias) -> Result<Pedido> {
        if self.gesto.is_none() {
            return Ok(Nenhum);
        }
        self.movimento(tela, shift);
        let g = self.gesto.take().unwrap();
        let q = self.mundo(tela);
        let inicio = g.desenho[0];
        let z = self.camera.zoom;
        let d = q - inicio;
        let pixels = d.length() * z;
        let a = p(q.x.min(inicio.x), q.y.min(inicio.y));
        let b = p(q.x.max(inicio.x), q.y.max(inicio.y));
        match g.modo {
            Tipo::Camera => {
                self.salvar()?;
                return Ok(Nenhum);
            }
            Tipo::Caixa => {
                if pixels > 3. {
                    let mut grupos = BTreeSet::new();
                    for i in &self.editor.board.images {
                        if i.moldura_selecao().intersects(a, b) {
                            self.ids.insert(i.id);
                            if i.group != 0 {
                                grupos.insert(i.group);
                            }
                        }
                    }
                    self.ids.extend(
                        self.editor
                            .board
                            .images
                            .iter()
                            .filter(|i| grupos.contains(&i.group))
                            .map(|i| i.id),
                    )
                }
                if self.ferramenta == 3 {
                    let dentro=|p:Point|p.x>=a.x && p.x<=b.x && p.y>=a.y && p.y<=b.y;
                    let pinos:Vec<_>=self.b().ancoras().filter_map(|(id,i,pin,q)| (!i.locked && (dentro(q)||dentro(q+pin.neck_offset()))).then_some(id)).collect();
                    self.origens = if !pinos.is_empty(){pinos}else{self.escolhidas()
                        .filter(|i| i.shape.is_none() && !i.locked)
                        .map(|i| i.id).collect()};
                    self.ids.clear();
                }
                return Ok(Nenhum);
            }
            Tipo::Recorte(..) => return Ok(Nenhum),
            Tipo::Criar(k) if k == 4 || k == 5 => {
                let nota = k == 5;
                let (origem, tamanho) = if d.x.abs() * z < 32. || pixels < 8. || (nota && (d.y.abs()*z<16. || d.y.abs()<48.)) {
                    (inicio, if nota { p(230., 230.) } else { p(400., 140.) })
                } else {
                    (
                        a,
                        p(
                            d.x.abs().max(50.),
                            d.y.abs().max(if nota { 65. } else { 40. }),
                        ),
                    )
                };
                return Ok(Escrever(self.inserir_texto("", origem, tamanho, nota)?));
            }
            Tipo::Criar(k) => {
                if pixels < 16. {
                    return Ok(Nenhum);
                }
                let a = self.b().nearest_edge(inicio, 11. / z);
                let b = self.b().nearest_edge(q, 11. / z);
                let mut f = Shape::new(Kind::Line, k == 7);
                f.stroke = pref.canetas[k - 6];
                f.width = pref.espessuras[k - 6] as f32;
                f.links = [a, b].map(|h| h.map(|x| (x.1, x.2)));
                f.edge_uv = [a, b].map(|h| h.map(|x| x.3));
                let id = self.m().add_image(inicio, p(1., 1.));
                let i = self.m().image_mut(id).unwrap();
                i.asset = 0;
                i.shape = Some(f);
                i.stretch(
                    a.map_or(inicio, |h| h.0),
                    b.map_or(q, |h| h.0),
                    false,
                    shift && b.is_none(),
                );
                // A seta volta à seleção. A linha mantém L e também exibe suas alças.
                if k == 7 {
                    self.trocar(0);
                }
                self.selecionar(id, false);
            }
            Tipo::Desenhar => {
                if !g.desenho.iter().any(|pt| (*pt - inicio).length() * z > 5.) {
                    return Ok(Nenhum);
                }
                let j = self.ferramenta - 6;
                let w = pref.espessuras[j];
                let mut ini = inicio;
                let mut fim = inicio;
                for v in &g.desenho {
                    ini = p(ini.x.min(v.x), ini.y.min(v.y));
                    fim = p(fim.x.max(v.x), fim.y.max(v.y));
                }
                let pos = ini - p(w, w) / 2.;
                let tam = fim - ini + p(w, w);
                let pontos = g
                    .desenho
                    .iter()
                    .enumerate()
                    .map(|(k, pt)| {
                        let v = if j == 2 {
                            Drawing::ponto_caneta(&g.desenho, k)
                        } else {
                            *pt
                        };
                        StrokePoint {
                            position: p((v.x - pos.x) / tam.x, (v.y - pos.y) / tam.y),
                            pressure: 1.,
                            time_ms: k as u32 * 4,
                        }
                    })
                    .collect();
                let id = self.m().add_image(pos, tam);
                let i = self.m().image_mut(id).unwrap();
                i.asset = 0;
                i.drawing = Some(Arc::new(Drawing {
                    points: pontos,
                    width: w / tam.x.min(tam.y),
                    ink: pref.canetas[j],
                }));
            }
            Tipo::PontaCorda(id, origem) => {
                if pixels >= 4.
                    && let Some(ate) = alvo_corda(self.b(), q, z)
                {
                    let extras=self.cordas_extras.clone();
                    self.m().religar_selecao(id, origem, &extras, ate);
                }
            }
            Tipo::Mover if pixels < 2. => {
                if let Some(i) = self.unica().filter(|i| !i.locked && i.text.is_some())
                    && let Some(idx) = indice(i, q, *self.deslocamento.get(&i.id).unwrap_or(&0.))
                {
                    let id = i.id;
                    let t = i.text.as_ref().unwrap();
                    let mut doc = Document::unpack(t);
                    if doc.caixa(idx) {
                        doc.marcar(idx);
                        let novo = doc.pack(t);
                        self.m().image_mut(id).unwrap().text = Some(Arc::new(novo));
                    }
                }
            }
            _ => {}
        }
        self.terminar(g.antes)?;
        Ok(Nenhum)
    }
    pub fn seta(&mut self, dir: Point, shift: bool, linhas: bool) -> Result<()> {
        if self.ids.is_empty() {
            self.camera.pan(dir * (-if shift { 192. } else { 48. }));
            return self.salvar();
        }
        if !self.livre() {
            return Ok(());
        }
        let Some((base, _)) = crate::arte::limites(self.b(), Some(&self.ids)) else {
            return Ok(());
        };
        let passo = crate::arte::passo_grade(self.camera.zoom, linhas);
        let eixo = |d: f64, a: f64| {
            if d == 0. {
                0.
            } else {
                ((d * a / passo + 1e-8).floor() + 1.) * passo * d - a
            }
        };
        let v = p(eixo(dir.x, base.x), eixo(dir.y, base.y));
        let ids = self.ids.clone();
        self.aplicar(|i| {
            soltar(i, &ids);
            i.position = i.position + v
        })
    }
    pub fn fisica(&mut self, habilitada: bool) -> bool {
        if !habilitada {
            self.simulacao.clear();
            return false;
        }
        let mut animar = false;
        let b = &self.editor.board;
        let agora = Instant::now();
        let n = (agora.duration_since(self.ultima).as_secs_f64() / rope::STEP)
            .round()
            .clamp(1., 5.) as usize;
        self.ultima = agora;
        for l in &b.cords {
            if !l.rope {
                continue;
            }
            if let (Some(a), Some(z)) = (no(b, l.from), no(b, l.to)) {
                let objeto = self
                    .simulacao
                    .entry(l.id)
                    .or_insert_with(|| rope::Rope::new(a, z, rope::detail(a, z, self.camera.zoom)));
                objeto.anchor(a, z);
                for _ in 0..n {
                    if !objeto.asleep {
                        objeto.step();
                        animar = true
                    }
                }
            }
        }
        animar
    }
    pub fn alcas(&self, c: &C, pref: &Preferencias) {
        let z = self.camera.zoom;
        let a = 1. / z;
        let bola = |x| ponto(c, x, 4.6 * a, 0x171717, 0xffffff, 1.6 * a);
        let contorno = |f: Frame| {
            let v = [0, 1, 3, 2, 0].map(|k| f.corner(k));
            poligono(c, &v, 0x151515, 0.42, 2.5 * a);
            poligono(c, &v, 0xffffff, 0.95, a)
        };
        if let Some((id, crop)) = self.recorte
            && let Some(i) = self.b().image(id)
        {
            let f = i.full_photo();
            let s = f.half * 2.;
            let _ = c.save();
            c.translate(f.center.x, f.center.y);
            c.rotate(f.sin.atan2(f.cos));
            if let Some(img) = self
                .cache
                .foto(i.asset, &self.recursos, (s.x.max(s.y) * z) as i32)
            {
                bitmap(c, &img, f.half * (-1.), s, 0.55);
                let _ = c.save();
                let ini = Crop::scale(crop.a, s) - f.half;
                let tam = Crop::scale(crop.b - crop.a, s);
                c.rectangle(ini.x, ini.y, tam.x, tam.y);
                c.clip();
                bitmap(c, &img, f.half * (-1.), s, 1.);
                let _ = c.restore();
            }
            let _ = c.restore();
            let v = crop.handles().map(|u| f.edge_point(u));
            poligono(c, &[v[0], v[2], v[4], v[6], v[0]], 0xffffff, 1., 1.5 * a);
            for pt in v {
                bola(pt)
            }
            return;
        }
        if let Some(f) = self.caixa() {
            contorno(f);
            if self.livre() {
                for j in 0..4 {
                    bola(f.corner(j))
                }
                let h = rodada(f, z);
                poligono(c, &[f.edge_point(p(0.5, 0.)), h], 0xffffff, 1., a);
                bola(h);
            }
        }
        if let Some(i) = self.unica() {
            if let Some(f) = i.shape {
                if f.bend.is_some() { contorno(i.moldura_selecao()); }
                let (u, v) = f.ends(i.position, i.size);
                bola(u);
                bola(v);
                bola(centro(u, v, f.bend.unwrap_or_default()));
            } else if i.asset != 0
                && !i.polaroid()
                && i.group == 0
                && i.size.x.min(i.size.y) * z > 42.
                && self.livre()
            {
                bola(bola_raio(i, z))
            }
            if self.altar
                && let Some(pin) = i.pino(self.pino_ativo.unwrap_or(i.id))
                && !i.loose()
            {
                for n in 0..9 {
                    let uv = p((n % 3) as f64, (n / 3) as f64) / 2.;
                    ponto(
                        c,
                        i.frame().edge_point(uv),
                        7. * a,
                        if pin.offset == uv {
                            pin.color
                        } else {
                            0x171717
                        },
                        0xffffff,
                        2. * a,
                    )
                }
            }
        }
        for l in self.b().cords.iter().filter(|l| self.corda.is_some() && (Some(l.id)==self.corda || self.cordas_extras.contains(&l.id))) {
            if let (Some(u), Some(v)) = (no(self.b(), l.from), no(self.b(), l.to))
        {
            bola(u);
            bola(v);
            if !l.rope {
                bola(centro(u, v, l.bend))
            }
        }
        }
        let q = self.mundo(self.cursor);
        let destino = if self.origens.is_empty() { None } else {
            alvo_corda(self.b(), q, z).and_then(|n| no(self.b(), n))
        };
        for &id in &self.origens {
            if let Some(i) = self.b().dono_pino(id) {
                contorno(i.frame());
                poligono(
                    c,
                    &[no(self.b(), id).unwrap_or(i.frame().center), destino.unwrap_or(q)],
                    0xfa4a48,
                    0.88,
                    2. * a,
                )
            }
        }
        if let Some(g) = &self.gesto {
            let inicio = g.desenho[0];
            match g.modo {
                Tipo::Caixa | Tipo::Criar(4 | 5) => {
                    let s = q - inicio;
                    c.rectangle(inicio.x, inicio.y, s.x, s.y);
                    cor(c, 0x89bcfa, 0.11);
                    let _ = c.fill_preserve();
                    cor(c, 0xc9e2ff, 1.);
                    c.set_line_width(a);
                    let _ = c.stroke();
                }
                Tipo::Criar(k) => {
                    let mut f = Shape::new(Kind::Line, k == 7);
                    f.stroke = pref.canetas[k - 6];
                    f.width = pref.espessuras[k - 6] as f32;
                    vetor(c, &[inicio, inicio + trava(q - inicio, g.shift)], f)
                }
                Tipo::PontaCorda(id, origem) => {
                    if let Some(base)=self.b().cords.iter().find(|l|l.id==id) {
                        let pin=if origem {base.from} else {base.to};
                        for l in &self.b().cords {
                            if (l.id==id || self.cordas_extras.contains(&l.id)) && (pin==l.from || pin==l.to)
                                && let Some(ponta)=no(self.b(),if l.from==pin {l.to} else {l.from}) {
                                poligono(c,&[ponta,q],l.color,0.8,1.6*a);
                            }
                        }
                    }
                },
                Tipo::Desenhar => {
                    let j = self.ferramenta - 6;
                    let ink = pref.canetas[j];
                    // O marca-texto conserva o percurso original.
                    let filtrado: Vec<_>;
                    let pontos = if j == 2 {
                        filtrado = (0..g.desenho.len())
                            .map(|k| Drawing::ponto_caneta(&g.desenho, k))
                            .collect();
                        &filtrado
                    } else {
                        &g.desenho
                    };
                    poligono(c, pontos, ink.rgb, ink.alpha as f64, pref.espessuras[j]);
                }
                _ => {}
            }
        }
    }
}
