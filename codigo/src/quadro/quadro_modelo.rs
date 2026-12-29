// Entidades e histórico de edição.
use crate::camera::Point;
use anyhow::{Result, bail};

// Define opacidade total para arquivos sem esse campo.
fn opaque() -> f32 {
    1.
}
use serde::{Deserialize, Serialize};
pub type Id = i64;
// A camada central conserva a ordem de inserção dos documentos anteriores.
fn centro_camada() -> u8 { 3 }
fn camada_padrao(v:&u8) -> bool { *v==3 }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Image {
    #[serde(default="centro_camada", skip_serializing_if="camada_padrao")]
    pub camada:u8,
    #[serde(default, skip_serializing_if = "zero_angle")]
    pub corner_radius: f64,
    // A legenda fica guardada mesmo quando a moldura está oculta.
    #[serde(default, skip_serializing_if="Option::is_none")]
    pub legenda_oculta: Option<std::sync::Arc<crate::rich::RichText>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crop: Option<Crop>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawing: Option<std::sync::Arc<Drawing>>,
    // Zero identifica elementos avulsos nos arquivos antigos.
    #[serde(default)]
    pub group: Id,
    // Ângulo do conjunto e pilha de grupos internos, do mais profundo ao pai imediato.
    #[serde(default, skip_serializing_if = "zero_angle")]
    pub group_angle: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inner: Vec<(Id, f64)>,
    #[serde(default)]
    pub locked: bool,
    // Forma independente da mídia, do texto e das conexões.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<Shape>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<std::sync::Arc<crate::rich::RichText>>,
    pub id: Id,
    pub asset: Id,
    pub position: Point,
    pub size: Point,
    pub pin: Option<Pin>,
    // O primeiro pino conserva o ID do elemento nos quadros antigos. Os demais
    // têm IDs próprios para que uma corda nunca troque de ponta ao mover outro pino.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pinos_extras: Vec<(Id, Pin)>,
    #[serde(default, skip_serializing_if="Option::is_none")]
    pub inactive_pin: Option<Pin>,
    #[serde(default = "opaque")]
    pub opacity: f32,
    #[serde(default)]
    pub rotation: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pin {
    #[serde(default = "opaque")]
    pub opacity: f32,
    pub size: f64,
    #[serde(default = "pin_red")]
    pub color: u32,
    #[serde(default = "top")]
    pub offset: Point,
    #[serde(default)]
    pub auto: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cord {
    #[serde(default = "opaque")]
    pub opacity: f32,
    pub id: Id,
    pub from: Id,
    pub to: Id,
    pub width: f64,
    #[serde(default = "line_red")]
    pub color: u32,
    #[serde(default)]
    pub bend: Point,
    #[serde(default)]
    pub rope: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StrokePoint {
    pub position: Point,
    pub pressure: f32,
    pub time_ms: u32,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stroke {
    pub id: Id,
    pub points: Vec<StrokePoint>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Board {
    pub next_id: Id,
    pub images: Vec<Image>,
    pub cords: Vec<Cord>,
    #[serde(default, skip_serializing_if="Vec::is_empty")]
    pub dormant: Vec<Cord>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub strokes: Vec<Stroke>,
}
impl Default for Board {
    // Define os valores iniciais compatíveis com o formato.
    fn default() -> Self {
        Self {
            next_id: 1,
            images: vec![],
            cords: vec![],
            dormant: vec![],
            strokes: vec![],
        }
    }
}
// Referencial ortogonal em coordenadas do quadro ou da tela. Ângulos em graus, sentido horário.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub center: Point,
    pub half: Point,
    pub sin: f64,
    pub cos: f64,
}
impl Frame {
    pub fn edge_point(self, uv: Point) -> Point {
        self.center + self.turn(Point::new((2.*uv.x - 1.) * self.half.x, (2.*uv.y - 1.) * self.half.y))
    }
    pub fn corner(self, n: u8) -> Point {
        self.center + self.turn(Point::new(
            if n & 1 == 0 { -self.half.x } else { self.half.x },
            if n & 2 == 0 { -self.half.y } else { self.half.y },
        ))
    }
    // Calcula os eixos uma vez, inclusive ao amostrar muitos pontos na máscara.
    pub fn new(p: Point, size: Point, degrees: f64) -> Self {
        let (sin, cos) = degrees.to_radians().sin_cos();
        Self {
            center: p + size / 2.,
            half: size / 2.,
            sin,
            cos,
        }
    }
    // Projeta um deslocamento local no quadro, sem translação.
    pub fn turn(self, d: Point) -> Point {
        Point::new(
            d.x * self.cos - d.y * self.sin,
            d.x * self.sin + d.y * self.cos,
        )
    }
    // Desfaz a rotação de um vetor com a matriz transposta.
    pub fn undo(self, d: Point) -> Point {
        Point::new(
            d.x * self.cos + d.y * self.sin,
            d.y * self.cos - d.x * self.sin,
        )
    }
    // Ponto da caixa original para o ponto visível.
    pub fn project(self, p: Point) -> Point {
        self.center + self.turn(p - self.center)
    }
    // Converte um clique visível ao referencial original da caixa.
    pub fn unproject(self, p: Point) -> Point {
        self.center + self.undo(p - self.center)
    }
    // Distância interna à aresta mais próxima. Valores negativos indicam o exterior.
    pub fn inset(self, p: Point) -> f64 {
        let q = self.undo(p - self.center);
        (self.half.x - q.x.abs()).min(self.half.y - q.y.abs())
    }
    // Semiextensão da projeção horizontal e vertical.
    fn extent(self, h: Point) -> Point {
        Point::new(
            self.cos.abs() * h.x + self.sin.abs() * h.y,
            self.sin.abs() * h.x + self.cos.abs() * h.y,
        )
    }
    // Caixa envolvente para descarte, barras e dimensionamento da máscara.
    pub fn bounds(self) -> (Point, Point) {
        let h = self.extent(self.half);
        (self.center - h, h * 2.)
    }
    // Teorema dos eixos separadores nos dois eixos da tela e nos dois do elemento.
    pub fn intersects(self, a: Point, b: Point) -> bool {
        let h = (b - a) / 2.;
        let d = a + h - self.center;
        let screen = self.extent(self.half) + h;
        let local = self.extent(h) + self.half;
        let v = self.undo(d);
        d.x.abs() <= screen.x
            && d.y.abs() <= screen.y
            && v.x.abs() <= local.x
            && v.y.abs() <= local.y
    }
}
// Quadros planos sem giro de grupo mantêm a representação anterior.
fn zero_angle(value: &f64) -> bool {
    *value == 0.
}
impl Image {
    // A ponta acompanha o referencial local mesmo com o elemento girado.
    pub fn pin_uv(&self, world: Point) -> Point {
        let offset = self.frame().unproject(world) - self.position;
        Point::new(
            (offset.x / self.size.x).clamp(0., 1.),
            (offset.y / self.size.y).clamp(0., 1.),
        )
    }

    // Linhas, formas legadas e pinos livres permanecem no referencial original.
    pub fn rotatable(&self) -> bool {
        self.shape.is_none() && !self.loose()
    }
    // Campos legados não ativam o giro em vetores ou pinos independentes.
    pub fn angle(&self) -> f64 {
        if self.rotatable() { self.rotation } else { 0. }
    }
    // A caixa do modelo continua guardando as pontas. Para selecionar, usamos
    // também os extremos de cada eixo da parábola e a meia espessura do traço.
    pub fn moldura_selecao(&self) -> Frame {
        let Some(f) = self.shape else { return self.frame() };
        let Some(d) = f.bend else { return self.frame() };
        let (a, b) = f.ends(self.position, self.size);
        let intervalo = |de: f64, ate: f64, desvio: f64| {
            let t = if desvio == 0. { 0. } else {
                (0.5 + (ate - de) / (8. * desvio)).clamp(0., 1.)
            };
            let extremo = de + (ate - de) * t + 4. * desvio * t * (1. - t);
            let raio = f.width as f64 * 0.5;
            (de.min(ate).min(extremo) - raio, de.max(ate).max(extremo) + raio)
        };
        let (x, fim_x) = intervalo(a.x, b.x, d.x);
        let (y, fim_y) = intervalo(a.y, b.y, d.y);
        Frame::new(Point::new(x, y), Point::new(fim_x - x, fim_y - y), 0.)
    }
    // Mantém o centro do elemento como pivô.
    pub fn frame(&self) -> Frame {
        Frame::new(self.position, self.size, self.angle())
    }
}
impl Image {
    // O interruptor do elemento suspende todos os seus pinos juntos.
    pub fn pinos(&self) -> impl DoubleEndedIterator<Item = (Id, &Pin)> {
        self.pin.iter().map(|p| (self.id, p)).chain(
            self.pinos_extras.iter().filter(|_| self.pin.is_some()).map(|(id, p)| (*id, p))
        )
    }
    pub fn pinos_mut(&mut self) -> impl Iterator<Item = (Id, &mut Pin)> {
        let ativo = self.pin.is_some();
        let id = self.id;
        self.pin.iter_mut().map(move |p| (id, p)).chain(
            self.pinos_extras.iter_mut().filter(move |_| ativo).map(|(id, p)| (*id, p))
        )
    }
    pub fn pino(&self, id: Id) -> Option<&Pin> {
        self.pinos().find(|(n, _)| *n == id).map(|(_, p)| p)
    }
    // Inclui os pinos suspensos para duplicação, exclusão e remapeamento das cordas.
    pub fn ids_pinos(&self) -> impl Iterator<Item = Id> {
        std::iter::once(self.id).chain(self.pinos_extras.iter().map(|p| p.0))
    }

    // Distingue o pino avulso de imagem e texto.
    pub fn loose(&self) -> bool {
        self.asset == 0 && self.drawing.is_none() && self.text.is_none() && self.shape.is_none()
    }
}
impl Board {
    // Insere a caixa de texto e devolve seu identificador.
    pub fn add_text(&mut self, p: Point, text: crate::rich::RichText) -> Id {
        let id = self.add_image(p, Point::new(400., 180.));
        let i = self.images.last_mut().unwrap();
        i.asset = 0;
        i.text = Some(text.into());
        id
    }
    /// Validação compartilhada entre arquivos locais e seleções copiadas.
    // Rejeita referências inválidas no quadro.
    pub fn validate(&self) -> Result<()> {
        if self.next_id < 1 || self.next_id == i64::MAX {
            bail!("Identificador inválido.");
        }
        let mut seen = std::collections::HashSet::new();
        let mut pinos = std::collections::HashMap::new();
        for image in &self.images {
            if !image.group_angle.is_finite()
                || image
                    .inner
                    .iter()
                    .any(|&(id, a)| id <= 0 || id >= self.next_id || !a.is_finite())
                || image.group < 0
                || image.group >= self.next_id
                || image.id <= 0
                || !(1..=5).contains(&image.camada)
                || !image.rotation.is_finite()
                || !(0.0..=1.0).contains(&image.opacity)
                || image.asset < 0
                || image.crop.is_some_and(|c| image.asset == 0 || !c.valid())
                || image.drawing.as_ref().is_some_and(|d| {
                    image.text.is_some() || image.shape.is_some() || image.asset != 0 || !d.valid()
                })
                || image
                    .shape
                    .is_some_and(|s| image.asset != 0 || image.text.is_some() || !s.valid())
                || (image.pin.is_some() && image.inactive_pin.is_some())
                || (image.loose() && image.pin.is_none())
                || image
                    .text
                    .as_ref()
                    .is_some_and(|r| !r.valid() || (image.asset!=0 && (r.note!=0 || r.auto_size!=0)) )
                || image.legenda_oculta.as_ref().is_some_and(|r| image.asset==0 || image.text.is_some() || !r.valid() || r.note!=0 || r.auto_size!=0)
                || image
                    .pin
                    .as_ref().or(image.inactive_pin.as_ref())
                    .is_some_and(|p| p.size <= 0. || !(0.0..=1.).contains(&p.opacity))
                || image.asset >= self.next_id
                || image.id >= self.next_id
                || !seen.insert(image.id)
                || image.size.x <= 0.0
                || image.size.y <= 0.0
            {
                bail!("Elemento inválido no quadro.");
            }
            let ativo = image.pin.is_some();
            if ativo || image.inactive_pin.is_some() {
                pinos.insert(image.id, ativo);
            }
            for (id, p) in &image.pinos_extras {
                if image.loose() || image.shape.is_some() || (!ativo && image.inactive_pin.is_none())
                    || !(1..self.next_id).contains(id) || !seen.insert(*id)
                    || !p.size.is_finite() || p.size <= 0. || p.color > 0xffffff
                    || !(0.0..=1.).contains(&p.opacity) || !(0.0..=1.).contains(&p.offset.x)
                    || !(0.0..=1.).contains(&p.offset.y)
                {
                    bail!("Pino adicional inválido.");
                }
                pinos.insert(*id, ativo);
            }
        }
        // Impede vínculos órfãos, autorreferência e cadeias de linhas.
        if self.images.iter().any(|i| i.shape.is_some_and(|s| s.linked())) {
            let targets: std::collections::HashSet<_> = self.images.iter()
                .filter(|i| i.shape.is_none() && !i.loose()).map(|i| i.id).collect();
            if self.images.iter().filter_map(|i| i.shape).flat_map(|s| s.links)
                .flatten().any(|(id,_)| !targets.contains(&id)) {
                bail!("Canto de destino inválido.");
            }
        }
        for (cord, asleep) in self.cords.iter().map(|c|(c,false)).chain(self.dormant.iter().map(|c|(c,true))) {
            if cord.id <= 0
                || cord.from == cord.to
                || !(0.0..=1.).contains(&cord.opacity)
                || cord.width <= 0.0
                || cord.id >= self.next_id
                || !seen.insert(cord.id)
                || !pinos.contains_key(&cord.from) || !pinos.contains_key(&cord.to)
                || (asleep == (pinos[&cord.from] && pinos[&cord.to]))
            {
                bail!("Conexão inválida no quadro.");
            }
        }

        Ok(())
    }
    // Localiza um elemento pelo identificador.
    pub fn image(&self, id: Id) -> Option<&Image> {
        self.images.iter().find(|i| i.id == id)
    }
    // A sequência de pinos acompanha a caixa girada, inclusive sobre áreas transparentes.
    pub fn dentro_do_elemento_fixado(&self, id: Id, mundo: Point) -> bool {
        self.image(id).is_some_and(|i| {
            i.pin.is_some() && !i.locked && !i.loose() && i.frame().inset(mundo) >= -1e-8
        })
    }
    // Localiza o elemento para edição exclusiva.
    pub fn image_mut(&mut self, id: Id) -> Option<&mut Image> {
        self.images.iter_mut().find(|i| i.id == id)
    }
    pub fn dono_pino(&self, id: Id) -> Option<&Image> {
        self.image(id).or_else(|| self.images.iter()
            .find(|i| i.pinos_extras.iter().any(|p| p.0 == id)))
    }
    pub fn pontas(&self, ids: &std::collections::BTreeSet<Id>) -> std::collections::BTreeSet<Id> {
        self.images.iter().filter(|i| ids.contains(&i.id)).flat_map(Image::ids_pinos).collect()
    }
    pub fn adicionar_pino(&mut self, dono: Id, pino: Pin) -> Option<Id> {
        let i = self.image(dono)?;
        if i.locked || i.loose() || i.shape.is_some() || i.pin.is_none() {
            return None;
        }
        let id = self.allocate();
        self.image_mut(dono)?.pinos_extras.push((id, pino));
        Some(id)
    }
    // Excluir um pino selecionado preserva o elemento e os outros pinos.
    // Se o principal sair, o primeiro adicional assume seu ID e leva suas ligações.
    pub fn remover_pino(&mut self, id: Id) -> bool {
        let Some(i) = self.dono_pino(id) else { return false };
        if i.locked || i.loose() || i.pino(id).is_none() { return false }
        let dono = i.id;
        let i = self.image_mut(dono).unwrap();
        let anterior = if id == dono {
            if i.pinos_extras.is_empty() {
                self.toggle_pin(dono);
                return true;
            }
            let (antigo, p) = i.pinos_extras.remove(0);
            i.pin = Some(p);
            Some(antigo)
        } else {
            i.pinos_extras.retain(|p| p.0 != id);
            None
        };
        for conjunto in [&mut self.cords, &mut self.dormant] {
            conjunto.retain(|c| c.from != id && c.to != id);
            if let Some(antigo) = anterior {
                for c in conjunto {
                    if c.from == antigo { c.from = dono; }
                    if c.to == antigo { c.to = dono; }
                }
            }
        }
        true
    }
    // A ferramenta de corda usa a ponta projetada no elemento, inclusive após
    // rotação. Sem pinos ativos, mantém o destino que criará o primeiro pino.
    pub fn pino_proximo(&self, i: &Image, cursor: Point) -> Id {
        if i.pinos_extras.is_empty() { return i.id }
        i.pinos()
            .map(|(id, p)| (id, (self.ancora_pino(i, id, p) + p.neck_offset() - cursor).length()))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(i.id, |(id, _)| id)
    }
    // Resolve a posição do pino pelo identificador.
    pub fn pin_position(&self, id: Id) -> Option<Point> {
        let i = self.dono_pino(id)?;
        Some(self.ancora_pino(i, id, i.pino(id)?))
    }
    /// A posição do quadro independe do tamanho do PNG.
    // Localiza o pescoço do pino onde a corda se prende.
    pub fn knot(&self, image: &Image) -> Option<Point> {
        Some(self.anchor(image)? + image.pin.as_ref()?.neck_offset())
    }
    pub fn no_pino(&self, id: Id) -> Option<Point> {
        let i = self.dono_pino(id)?;
        if i.id == id { return self.knot(i); }
        let p = i.pino(id)?;
        Some(self.ancora_pino(i, id, p) + p.neck_offset())
    }
    // Percorre todos os pontos em uma só passagem para a renderização.
    pub fn ancoras(&self) -> impl DoubleEndedIterator<Item = (Id, &Image, &Pin, Point)> {
        self.images.iter().flat_map(move |i| i.pinos().map(move |(id, p)| {
            (id, i, p, self.ancora_pino(i, id, p))
        }))
    }
    pub fn anchor(&self, image: &Image) -> Option<Point> {
        Some(self.ancora_pino(image, image.id, image.pin.as_ref()?))
    }
    // Calcula a posição da ponta do pino no elemento.
    pub fn ancora_pino(&self, image: &Image, id: Id, pin: &Pin) -> Point {
        let frame = image.frame();
        let mut uv = pin.offset;
        if pin.auto
            && let Some(other) = self
                .cords
                .iter()
                .find_map(|c| {
                    if c.from == id {
                        Some(c.to)
                    } else if c.to == id {
                        Some(c.from)
                    } else {
                        None
                    }
                })
                .and_then(|id| self.dono_pino(id))
        {
            let d = frame.undo((other.position - image.position) + (other.size - image.size) / 2.);
            let t = Point::new(d.x / image.size.x, d.y / image.size.y);
            uv = Point::new(0.5, 0.5) + t * (0.5 / t.x.abs().max(t.y.abs()).max(1e-12));
        }
        frame.project(image.position + Point::new(uv.x * image.size.x, uv.y * image.size.y))
    }
    // Cria um pino avulso no ponto indicado.
    pub fn add_pin(&mut self, p: Point) -> Id {
        let size = Point::new(36., 36.);
        let id = self.add_image(p - size / 2., size);
        let i = self.images.last_mut().unwrap();
        i.asset = 0;
        i.pin = Some(Pin {
            offset: Point::new(0.5, 0.5),
            ..Pin::default()
        });
        id
    }
    // Reserva o próximo identificador sem reutilizar os anteriores.
    pub fn allocate(&mut self) -> Id {
        let id = self.next_id;
        self.next_id += 1;
        id
    }
    // Cria a imagem e devolve seu identificador.
    pub fn add_image(&mut self, position: Point, size: Point) -> Id {
        let id = self.allocate();
        self.images.push(Image {
            camada:centro_camada(),
            corner_radius: 0., legenda_oculta: None,
            group: 0,
            group_angle: 0.,
            inner: Vec::new(),
            locked: false,
            id,
            asset: id,
            text: None,
            shape: None,
            drawing: None,
            crop: None,
            position,
            size,
            pin: None,
            inactive_pin: None,
            pinos_extras: Vec::new(),
            opacity: 1.,
            rotation: 0.,
        });
        id
    }
    // Suspende cada conexão uma vez, mesmo se as duas pontas forem desligadas.
    pub fn toggle_pin(&mut self, id: Id) {
        let Some(i) = self.image_mut(id) else {return};
        if i.loose() {return}
        if i.pin.is_some() {
            i.inactive_pin = i.pin.take();
            let ids: std::collections::HashSet<_> = i.ids_pinos().collect();
            let (off,on) = self.cords.drain(..).partition::<Vec<_>,_>(|c| ids.contains(&c.from) || ids.contains(&c.to));
            self.dormant.extend(off);
            self.cords = on;
        } else if i.inactive_pin.is_some() || !i.shape.is_some_and(|s| s.kind == Kind::Line) {
            i.pin = Some(i.inactive_pin.take().unwrap_or_else(||Pin::default().para_elemento(i.size)));
            if self.dormant.is_empty() {return}
            let active: std::collections::HashSet<_> = self.images.iter().filter(|i| i.pin.is_some()).flat_map(Image::ids_pinos).collect();
            let (on,off) = self.dormant.drain(..).partition::<Vec<_>,_>(|c| active.contains(&c.from) && active.contains(&c.to));
            self.dormant = off;
            self.cords.extend(on);
        }
    }
    // Liga dois pinos distintos sem duplicar a conexão.
    pub fn connect(&mut self, from: Id, to: Id) -> Option<Id> {
        if from == to || self.pin_position(from).is_none() || self.pin_position(to).is_none() {
            return None;
        }
        if self
            .cords
            .iter()
            .any(|c| (c.from == from && c.to == to) || (c.from == to && c.to == from))
        {
            return None;
        }
        let id = self.allocate();
        self.cords.push(Cord {
            id,
            from,
            to,
            opacity: 1.,
            width: 2.0,
            color: line_red(),
            bend: Point::default(),
            rope: false,
        });
        Some(id)
    }
    // Troca o pino de uma extremidade após validação.
    pub fn relink(&mut self, id: Id, from_end: bool, target: Id) -> bool {
        if self.pin_position(target).is_none() {
            return false;
        }
        let Some(cord) = self.cords.iter().find(|c| c.id == id) else {
            return false;
        };
        let other = if from_end { cord.to } else { cord.from };
        if other == target
            || self.cords.iter().any(|c| {
                c.id != id
                    && ((c.from == other && c.to == target) || (c.to == other && c.from == target))
            })
        {
            return false;
        }
        let cord = self.cords.iter_mut().find(|c| c.id == id).unwrap();
        if from_end {
            cord.from = target;
        } else {
            cord.to = target;
        }
        true
    }
    // Religa em uma única ação inclusive quando as cordas têm sentidos opostos.
    pub fn religar_selecao(&mut self, id: Id, inicio: bool, extras: &[Id], alvo: Id) -> bool {
        let Some(c)=self.cords.iter().find(|c| c.id==id) else {return false};
        let pino=if inicio {c.from} else {c.to};
        if alvo==pino {return false}
        if extras.is_empty() {return self.relink(id,inicio,alvo)}
        let anteriores=self.cords.clone();
        for c in &anteriores {
            if (c.id==id || extras.contains(&c.id)) && (c.from==pino || c.to==pino)
                && !self.relink(c.id,c.from==pino,alvo) {
                self.cords=anteriores;
                return false;
            }
        }
        true
    }
    // Dissolve grupos reduzidos a um membro por remoção ou cópia interna.
    pub fn clean_groups(&mut self) {
        let mut counts = std::collections::HashMap::new();
        for i in &self.images {
            if i.group != 0 {
                *counts.entry(i.group).or_insert(0) += 1;
                for &(id, _) in &i.inner {
                    *counts.entry(id).or_insert(0) += 1;
                }
            }
        }
        for i in &mut self.images {
            i.inner
                .retain(|(id, _)| counts.get(id).is_some_and(|n| *n > 1));
            if counts.get(&i.group) == Some(&1) {
                (i.group, i.group_angle) = i.inner.pop().unwrap_or_default();
            }
        }
    }
    // Limpa apenas os tipos antigos conhecidos. A persistência protege o original antes de gravar.
    pub fn retire_legacy(&mut self) -> usize {
        let old: std::collections::HashSet<_> = self
            .images
            .iter()
            .filter(|i| i.shape.is_some_and(|s| s.kind == Kind::Legacy))
            .map(|i| i.id)
            .collect();
        if !old.is_empty() {
            self.dormant.retain(|c| !old.contains(&c.from) && !old.contains(&c.to));
            self.images.retain(|i| !old.contains(&i.id));
            self.cords
                .retain(|c| !old.contains(&c.from) && !old.contains(&c.to));
            self.clean_groups();
        }
        for i in &mut self.images {
            if let Some(t) = &mut i.text
                && t.note == 2
            {
                std::sync::Arc::make_mut(t).note = 1;
            }
        }
        old.len()
    }
    // Projeta nas quatro arestas locais. Um canto antigo continua sendo uma âncora válida.
    pub fn nearest_edge(&self, p: Point, radius: f64) -> Option<(Point, Id, u8, Point)> {
        let mut best = None;
        let mut distance = radius;
        for i in self.images.iter().rev().filter(|i| i.shape.is_none() && !i.loose()) {
            let f = i.frame();
            let d = f.undo(p - f.center);
            let x = (0.5 + d.x / i.size.x).clamp(0., 1.);
            let y = (0.5 + d.y / i.size.y).clamp(0., 1.);
            for uv in [Point::new(x,0.), Point::new(x,1.), Point::new(0.,y), Point::new(1.,y)] {
                let q = f.edge_point(uv);
                let dist = (q-p).length();
                if dist < distance {
                    let corner = u8::from(uv.x >= 0.5) + 2 * u8::from(uv.y >= 0.5);
                    best = Some((q, i.id, corner, uv));
                    distance = dist;
                }
            }
        }
        best
    }
    pub fn follow_corners(&mut self) {
        if !self.images.iter().any(|i| i.shape.is_some_and(|s| s.linked())) { return; }
        let frames: std::collections::HashMap<_,_> = self.images.iter()
            .filter(|i| i.shape.is_none() && !i.loose()).map(|i| (i.id, i.frame())).collect();
        for i in &mut self.images {
            let Some(s) = i.shape.filter(|s| s.linked()) else {continue};
            let (a,b) = s.ends(i.position, i.size);
            let mut ends = [a,b];
            for (k, link) in s.links.into_iter().enumerate() {
                if let Some((id, n)) = link {
                    if let Some(frame) = frames.get(&id) {
                        ends[k] = s.edge_uv[k].map_or_else(|| frame.corner(n), |uv| frame.edge_point(uv));
                    } else {
                        let shape = i.shape.as_mut().unwrap();
                        shape.links[k] = None;
                        shape.edge_uv[k] = None;
                    }
                }
            }
            if ends != [a,b] { i.stretch(ends[0], ends[1], false, false); }
        }
    }
    // Remove o elemento e as ligações dependentes.
    pub fn delete_image(&mut self, id: Id) {
        let Some(i) = self.image(id) else { return };
        let ids: std::collections::HashSet<_> = i.ids_pinos().collect();
        self.images.retain(|i| i.id != id);
        self.follow_corners();
        self.clean_groups();
        self.dormant.retain(|c| !ids.contains(&c.from) && !ids.contains(&c.to));
        self.cords.retain(|c| !ids.contains(&c.from) && !ids.contains(&c.to));
    }
    // Desfaz a ligação identificada.
    pub fn delete_cord(&mut self, id: Id) {
        self.dormant.retain(|c| c.id != id);
        self.cords.retain(|c| c.id != id);
    }
}

#[derive(Default)]
pub struct Editor {
    pub board: Board,
    past: Vec<Board>,
    future: Vec<Board>,
}
impl Editor {
    // Inicializa o tipo com os parâmetros de origem.
    pub fn new(board: Board) -> Self {
        Self {
            board,
            ..Default::default()
        }
    }
    // Registra uma alteração efetiva no histórico.
    pub fn commit(&mut self, before: Board) -> bool {
        if self.board == before {
            return false;
        }
        self.past.push(before);
        self.future.clear();
        true
    }
    // Indica quais setas da barra superior estão habilitadas.
    pub fn history_available(&self) -> (bool, bool) {
        (!self.past.is_empty(), !self.future.is_empty())
    }
    // Restaura a ação anterior.
    pub fn undo(&mut self) -> bool {
        let Some(mut previous) = self.past.pop() else {
            return false;
        };
        previous.next_id = previous.next_id.max(self.board.next_id);
        self.future
            .push(std::mem::replace(&mut self.board, previous));
        true
    }
    // Reaplica a última ação desfeita.
    pub fn redo(&mut self) -> bool {
        let Some(mut next) = self.future.pop() else {
            return false;
        };
        next.next_id = next.next_id.max(self.board.next_id);
        self.past.push(std::mem::replace(&mut self.board, next));
        true
    }
}

// Define o centro da borda superior.
pub fn top() -> Point {
    Point::new(0.5, 0.)
}
// Define o vermelho padrão do pino.
pub fn pin_red() -> u32 {
    0xe12222
}
// Define a cor inicial das linhas.
pub fn line_red() -> u32 {
    0xeb4040
}
impl Pin {
    // Crescimento suave, respeitando o tamanho base escolhido e os limites do formato.
    pub fn para_elemento(mut self, tamanho: Point) -> Self {
        let lado=(tamanho.x*tamanho.y).sqrt();
        let fator=(lado/220.).sqrt().clamp(0.5,4.);
        self.size=(self.size*fator).round().clamp(4.,256.);
        self
    }
    // Referências em pixels da imagem original de 1280 × 1204.
    pub const WIDTH: f64 = 1280.;
    pub const HEIGHT: f64 = 1204.;
    // O centro da base vermelha coincide com o ponto escolhido na borda.
    pub const TIP: Point = Point::new(890., 445.);
    pub const NECK: Point = Point::new(946., 352.);
    pub const HEAD: Point = Point::new(1072., 216.);
    // Converte o ponto de amarração do PNG em deslocamento.
    pub fn neck_offset(&self) -> Point {
        (Self::NECK - Self::TIP) * (self.size / Self::WIDTH)
    }
}
impl Default for Pin {
    // Define os valores iniciais compatíveis com o formato.
    fn default() -> Self {
        Self {
            opacity: 1.,
            size: 36.,
            offset: top(),
            color: pin_red(),
            auto: false,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Ink {
    pub rgb: u32,
    pub alpha: f32,
}

// Dados vetoriais em unidades do quadro. Os sinais preservam a orientação da linha ao copiar.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Kind {
    Line,
    // Apenas para reconhecer formatos antigos antes de migrar, sem aceitar nomes desconhecidos.
    #[serde(
        alias = "Rect",
        alias = "Square",
        alias = "Circle",
        alias = "Ellipse",
        alias = "Triangle",
        alias = "Diamond",
        alias = "Pentagon",
        alias = "Hexagon",
        alias = "Octagon",
        alias = "Star"
    )]
    Legacy,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    pub kind: Kind,
    pub stroke: Ink,
    pub width: f32,
    pub dashed: bool,
    pub heads: u8,
    pub reverse_x: bool,
    pub reverse_y: bool,
    // Desvio do meio da curva e cantos locais da origem e do destino.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bend: Option<Point>,
    #[serde(default, skip_serializing_if = "no_links")]
    pub links: [Option<(Id, u8)>; 2],
    // Fração de cada borda, opcional para os vínculos antigos por canto.
    #[serde(default, skip_serializing_if = "empty_edges")]
    pub edge_uv: [Option<Point>; 2],
}
fn empty_edges(p: &[Option<Point>; 2]) -> bool { *p == [None; 2] }
fn no_links(links: &[Option<(Id, u8)>; 2]) -> bool {
    *links == [None; 2]
}
impl Shape {
    pub fn linked(&self) -> bool { !no_links(&self.links) }

    // Define cores iniciais legíveis em preto e uma ponta opcional no destino.
    pub fn new(kind: Kind, arrow: bool) -> Self {
        Self {
            kind,
            stroke: Ink {
                rgb: 0xffffff,
                alpha: 1.,
            },
            width: 3.,
            dashed: false,
            heads: arrow as u8,
            reverse_x: false,
            reverse_y: false,
            bend: None,
            links: [None; 2],
            edge_uv: [None; 2],
        }
    }
    // Valida dados de arquivo e de cópia antes de desenhar.
    fn valid(self) -> bool {
        (1.0..=64.).contains(&self.width)
            && self.edge_uv.iter().flatten().all(|p| (0.0..=1.).contains(&p.x)
                && (0.0..=1.).contains(&p.y) && (p.x == 0. || p.x == 1. || p.y == 0. || p.y == 1.))
            && self.links.iter().flatten().all(|&(id,n)| id > 0 && n < 4)
            && self.bend.is_none_or(|p| p.length().is_finite())
            && self.heads <= 2
            && [self.stroke]
                .iter()
                .all(|c| c.rgb <= 0xffffff && (0.0..=1.).contains(&c.alpha))
    }
    // Reconstrói as pontas na caixa informada, em coordenadas de tela ou do quadro.
    pub fn ends(self, p: Point, s: Point) -> (Point, Point) {
        let start = Point::new(
            if self.reverse_x { s.x } else { 0. },
            if self.reverse_y { s.y } else { 0. },
        );
        (p + start, p + s - start)
    }
}
impl Image {
    // Arraste em qualquer direção, inclusive passando pela origem.
    pub fn stretch(&mut self, fixed: Point, mut cursor: Point, from: bool, shift: bool) {
        // Projeta só a ponta móvel. Em 45 graus, prioriza a horizontal.
        if shift {
            let delta = cursor - fixed;
            if delta.x.abs() >= delta.y.abs() {
                cursor.y = fixed.y;
            } else {
                cursor.x = fixed.x;
            }
        }
        let (a, b) = if from {
            (cursor, fixed)
        } else {
            (fixed, cursor)
        };
        let f = self.shape.as_mut().unwrap();
        let d = b - a;
        f.reverse_x = d.x < 0.;
        f.reverse_y = d.y < 0.;
        self.position = a + Point::new(d.x.min(0.), d.y.min(0.));
        let min = 0.001;
        self.size = Point::new(d.x.abs().max(min), d.y.abs().max(min));
    }
}

// Mede a caixa nos quatro sentidos e rejeita estilos inválidos antes da persistência.

// Uma caixa estreita diagonal rejeita cliques e seleções no canto vazio da envolvente.
// A ponta acompanha o elemento. O deslocamento até o nó permanece vertical na tela.

// Cada ponto é uma fração da caixa local. A pressão fica reservada e não afeta a pintura.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Drawing {
    pub points: Vec<StrokePoint>,
    pub width: f64,
    pub ink: Ink,
}
impl Drawing {
    // Duas médias locais sem deslocar as extremidades. A prévia e o traço salvo usam
    // os mesmos pontos no Windows e no Linux, sem filtrar novamente ao reabrir.
    pub fn ponto_caneta(pontos: &[Point], k: usize) -> Point {
        let meio = |i: usize| {
            let p = pontos[i];
            if i == 0 || i + 1 == pontos.len() {
                p
            } else {
                p + ((pontos[i - 1] - p) + (pontos[i + 1] - p)) * 0.25
            }
        };
        let p = meio(k);
        if pontos.len() < 5 || k == 0 || k + 1 == pontos.len() {
            return p;
        }
        p + ((meio(k - 1) - p) + (meio(k + 1) - p)) * 0.25
    }

    fn valid(&self) -> bool {
        !self.points.is_empty()
            && self.width > 0.
            && self.width <= 1.
            && self.ink.rgb <= 0xffffff
            && (0.0..=1.).contains(&self.ink.alpha)
            && self.points.iter().all(|p| {
                p.pressure == 1.
                    && (0.0..=1.).contains(&p.position.x)
                    && (0.0..=1.).contains(&p.position.y)
            })
    }
}

// Frações dos limites do bitmap original. O recorte nunca altera os bytes incorporados.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Crop {
    pub a: Point,
    pub b: Point,
}
impl Default for Crop {
    fn default() -> Self {
        Self {
            a: Point::default(),
            b: Point::new(1., 1.),
        }
    }
}
impl Crop {
    pub fn valid(self) -> bool {
        self.a.x >= 0.
            && self.a.y >= 0.
            && self.b.x <= 1.
            && self.b.y <= 1.
            && self.b.x - self.a.x >= 1e-7
            && self.b.y - self.a.y >= 1e-7
    }
    pub fn scale(v: Point, s: Point) -> Point {
        Point::new(v.x * s.x, v.y * s.y)
    }
    // Os índices pares representam cantos e os ímpares lados, no sentido horário.
    pub fn handles(self) -> [Point; 8] {
        let (a, b) = (self.a, self.b);
        let m = (a + b) / 2.;
        [
            a,
            Point::new(m.x, a.y),
            Point::new(b.x, a.y),
            Point::new(b.x, m.y),
            b,
            Point::new(m.x, b.y),
            Point::new(a.x, b.y),
            Point::new(a.x, m.y),
        ]
    }
    // O Shift preserva a proporção inicial e mantém fixa a alça oposta.
    pub fn drag(self, k: usize, p: Point, shift: bool) -> Self {
        let handles = self.handles();
        let fixed = handles[(k + 4) % 8];
        let d = handles[k] - fixed;
        let size = self.b - self.a;
        let center = (self.b + self.a) / 2.;
        let factor = |v: f64, origin: f64, axis: f64, extent: f64, mid: f64| {
            if axis == 0. {
                return (1., 2. * mid.min(1. - mid) / extent);
            }
            let max = if axis > 0. {
                (1. - origin) / axis
            } else {
                -origin / axis
            };
            (
                ((v - origin) / axis).clamp((1e-5 / extent).min(1.), max.max(1.)),
                max.max(1.),
            )
        };
        let (mut x, mx) = factor(p.x, fixed.x, d.x, size.x, center.x);
        let (mut y, my) = factor(p.y, fixed.y, d.y, size.y, center.y);
        if shift {
            let f = if d.x == 0. {
                y
            } else if d.y == 0. {
                x
            } else {
                (x + y) / 2.
            };
            x = f.min(mx).min(my);
            y = x;
        }
        let mid = fixed + Self::scale(d, Point::new(x, y)) / 2.;
        let half = Self::scale(size, Point::new(x, y)) / 2.;
        let bound = |p: Point| Point::new(p.x.clamp(0., 1.), p.y.clamp(0., 1.));
        let next = Self {
            a: bound(mid - half),
            b: bound(mid + half),
        };
        if next.valid() { next } else { self }
    }
}
impl Image {
    // Reconstrói origem e escala integrais a partir do enquadramento visível, inclusive após um giro.
    // A moldura oculta o raio sem perder o ajuste original da foto.
    pub fn raio_visivel(&self)->f64 {if self.polaroid(){0.}else{self.corner_radius}}
    pub fn polaroid(&self)->bool {self.asset!=0 && self.text.is_some()}
    pub fn altura_texto(&self)->f64 {if self.polaroid(){self.size.y*0.2}else{self.size.y}}
    // A foto permanece na mesma posição, inclusive com rotação.
    pub fn moldura(&mut self, ativar:bool) {
        let f=self.frame();
        let foto=if ativar {self.size} else {Point::new(self.size.x*0.92,self.size.y*0.76)};
        let externo=if ativar {Point::new(foto.x/0.92,foto.y/0.76)} else {self.size};
        self.size=if ativar {externo}else{foto};
        self.position=f.center+f.turn(Point::new(0.,externo.y*if ativar {0.08}else{-0.08}))-self.size/2.;
    }
    pub fn full_photo(&self) -> Frame {
        if self.polaroid(){
            let mut foto=self.clone(); foto.moldura(false);foto.text=None;
            return foto.full_photo()
        }
        let crop = self.crop.unwrap_or_default();
        let span = crop.b - crop.a;
        let size = Point::new(self.size.x / span.x, self.size.y / span.y);
        let half = size / 2.;
        let offset = Crop::scale((crop.a + crop.b) / 2., size) - half;
        let mut frame = self.frame();
        frame.center = frame.center - frame.turn(offset);
        frame.half = half;
        frame
    }
    pub fn apply_crop(&mut self, crop: Crop) {
        let frame = self.full_photo();
        let size = frame.half * 2.;
        let offset = Crop::scale((crop.a + crop.b) / 2., size) - frame.half;
        self.size = Crop::scale(crop.b - crop.a, size);
        self.position = frame.center + frame.turn(offset) - self.size / 2.;
        if self.polaroid(){self.moldura(true);}
        self.crop = (crop != Crop::default()).then_some(crop);
    }
}


// As quatro bordas conservam a fração local depois de mover, redimensionar e girar.
