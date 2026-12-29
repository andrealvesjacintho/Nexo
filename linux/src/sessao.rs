//! Estado do editor GTK e preferências locais. O documento tem exatamente a mesma representação nas duas plataformas.
use super::*;
use serde::{Deserialize, Serialize};
use std::time::Instant;

#[derive(Deserialize, Serialize)]
#[serde(default)]
pub struct Preferencias {
    pub claro: bool,
    pub direita: bool,
    pub grain: bool,
    pub zoom_ui: f64,
    pub grade: u8,
    pub linhas: u32,
    pub cores: HashMap<String, Ink>,
    pub fade: bool,
    pub intensidade: f64,
    pub fisica: bool,
    pub dicas: bool,
    pub animadas: bool,
    pub discord: bool,
    pub nome_discord: bool,
    pub secoes: [bool; 3],
    pub canetas: [Ink; 4],
    pub espessuras: [f64; 4],
    pub barbante: bool,
}
impl Default for Preferencias {
    fn default() -> Self {
        Self {
            claro: false,
            direita: false,
            grain: true,
            zoom_ui: 1.,
            grade: 0,
            linhas: 0x191919,
            cores: HashMap::new(),
            fade: true,
            intensidade: 0.75,
            fisica: true,
            dicas: true,
            animadas: true,
            discord: false,
            nome_discord: false,
            secoes: [true; 3],
            canetas: [
                tinta(0xffffff),
                tinta(0xffffff),
                tinta(0xffffff),
                Ink {
                    rgb: 0xffdf39,
                    alpha: 0.45,
                },
            ],
            espessuras: [3., 3., 4., 18.],
            barbante: true,
        }
    }
}
pub fn tinta(rgb: u32) -> Ink {
    Ink { rgb, alpha: 1. }
}
pub fn nome(p: &Path) -> String {
    p.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
// Preferências e recuperação ficam na mesma raiz da biblioteca de cada instalação.
pub fn config() -> PathBuf {
    biblioteca().join(".preferencias.json")
}
pub fn biblioteca() -> PathBuf {
    glib::user_data_dir().join("nexo/quadros")
}
impl Preferencias {
    pub fn ler() -> Self {
        let mut p: Self = std::fs::read(config())
            .ok()
            .and_then(|v| serde_json::from_slice(&v).ok())
            .unwrap_or_default();
        p.zoom_ui = p.zoom_ui.clamp(0.75, 1.5);
        p.grade = p.grade.min(2);
        p.intensidade = p.intensidade.clamp(0., 1.);
        for w in &mut p.espessuras {
            *w = w.clamp(1., 64.);
        }
        p
    }
    pub fn gravar(&self) -> Result<()> {
        use std::io::Write;
        let rota = config();
        let dir = rota.parent().unwrap();
        std::fs::create_dir_all(dir)?;
        let mut arquivo = tempfile::NamedTempFile::new_in(dir)?;
        arquivo.write_all(&serde_json::to_vec_pretty(self)?)?;
        arquivo.as_file().sync_all()?;
        arquivo.persist(&rota)?;
        Ok(())
    }
    pub fn fundo(&self, p: &Path) -> Ink {
        self.cores
            .get(&nome(p))
            .copied()
            .unwrap_or_else(|| tinta(0))
    }
}

pub struct Sessao {
    pub caminho: PathBuf,
    pub editor: Editor,
    pub camera: Camera,
    pub recursos: Assets,
    pub banco: Storage,
    pub ids: BTreeSet<Id>,
    pub cordas_extras: Vec<Id>,
    pub corda: Option<Id>,
    pub origens: Vec<Id>,
    pub pino_ativo: Option<Id>,
    pub ferramenta: usize,
    pub vista: Point,
    pub cursor: Point,
    pub foco: bool,
    pub gesto: Option<crate::gestos::Gesto>,
    pub recorte: Option<(Id, Crop)>,
    pub simulacao: HashMap<Id, rope::Rope>,
    pub ultima: Instant,
    pub pausa: Option<Id>,
    pub deslocamento: HashMap<Id, f64>,
    pub cache: crate::arte::Cache,
    pub altar: bool,
}
impl Sessao {
    pub fn abrir(caminho: PathBuf) -> Result<Self> {
        let (banco, estado, recursos) = Storage::open(&caminho)?;
        Ok(Self::carregar(caminho, banco, estado, recursos))
    }
    pub fn carregar(caminho: PathBuf, banco: Storage, estado: State, recursos: Assets) -> Self {
        let mut camera = estado.camera;
        camera.zoom = camera.zoom.clamp(0.01, 4.);
        Self {
            caminho,
            editor: Editor::new(estado.board),
            camera,
            recursos,
            banco,
            ids: BTreeSet::new(),
            cordas_extras: Vec::new(),
            corda: None,
            origens: vec![],
            pino_ativo: None,
            ferramenta: 0,
            vista: p(1100., 700.),
            cursor: p(550., 350.),
            foco: false,
            gesto: None,
            recorte: None,
            simulacao: HashMap::new(),
            ultima: Instant::now(),
            pausa: None,
            deslocamento: HashMap::new(),
            cache: Default::default(),
            altar: false,
        }
    }
    pub fn b(&self) -> &Board {
        &self.editor.board
    }
    pub fn m(&mut self) -> &mut Board {
        &mut self.editor.board
    }
    pub fn mundo(&self, tela: Point) -> Point {
        self.camera.world(tela, self.vista)
    }
    pub fn salvar(&self) -> Result<()> {
        self.b().validate()?;
        self.banco.save(
            State {
                board: self.b().clone(),
                camera: self.camera,
            },
            self.recursos.clone(),
        )
    }
    pub fn consolidar(&mut self, fechar: bool) -> Result<()> {
        self.cancelar();
        self.salvar()?;
        if fechar {
            self.banco.flush(true)
        } else {
            self.banco.request_checkpoint()
        }
    }
    pub fn terminar(&mut self, antes: Board) -> Result<()> {
        self.m().follow_corners();
        if let Err(e) = self.b().validate() {
            *self.m() = antes;
            return Err(e);
        }
        if self.editor.commit(antes) {
            self.salvar()?;
        }
        self.atualizar();
        Ok(())
    }
    pub fn atualizar(&mut self) {
        let b = &self.editor.board;
        self.ids.retain(|&id| b.image(id).is_some());
        self.origens.retain(|&id| b.dono_pino(id).is_some());
        self.corda = self.corda.filter(|id| b.cords.iter().any(|c| c.id == *id));
        self.simulacao
            .retain(|id, _| b.cords.iter().any(|c| c.id == *id && c.rope));
        self.pino_ativo = self
            .pino_ativo
            .filter(|id| b.dono_pino(*id).is_some_and(|i| self.ids.contains(&i.id) && i.pino(*id).is_some()));
    }
    pub fn historico(&mut self, refazer: bool) -> Result<()> {
        self.cancelar();
        self.recorte = None;
        self.origens.clear();
        if if refazer {
            self.editor.redo()
        } else {
            self.editor.undo()
        } {
            self.atualizar();
            self.salvar()?;
        }
        Ok(())
    }
    pub fn livre(&self) -> bool {
        self.escolhidas().all(|i| !i.locked)
    }
    pub fn unica(&self) -> Option<&Image> {
        if self.ids.len() == 1 {
            self.b().image(*self.ids.first()?)
        } else {
            None
        }
    }
    pub fn escolhidas(&self) -> impl Iterator<Item = &Image> {
        self.b().images.iter().filter(|i| self.ids.contains(&i.id))
    }
    pub fn selecionar(&mut self, id: Id, alternar: bool) {
        if let Some(i) = self.b().image(id) {
            let grupo = i.group;
            let remover = alternar && self.ids.contains(&id);
            if !alternar {
                self.ids.clear()
            }
            for item in &self.editor.board.images {
                if item.id == id || grupo != 0 && grupo == item.group {
                    if remover {
                        self.ids.remove(&item.id);
                    } else {
                        self.ids.insert(item.id);
                    }
                }
            }
        }
        self.corda = None;
        self.pino_ativo = None;
    }
    pub fn trocar(&mut self, tool: usize) {
        self.cancelar();
        self.pausa = None;
        self.origens.clear();
        self.pino_ativo = None;
        if tool == 3 && self.ids.len() > 1 {
            self.origens = self
                .escolhidas()
                .filter(|i| i.shape.is_none() && !i.locked)
                .map(|i| i.id)
                .collect();
        }
        if tool != 0 {
            self.ids.clear();
            self.corda = None
        }
        self.ferramenta = tool;
    }
    pub fn aplicar(&mut self, mut f: impl FnMut(&mut Image)) -> Result<()> {
        if !self.livre() {
            return Ok(());
        }
        let antes = self.b().clone();
        for i in &mut self.editor.board.images {
            if self.ids.contains(&i.id) {
                f(i)
            }
        }
        self.terminar(antes)
    }
    pub fn grupo(&mut self, separar: bool) -> Result<()> {
        if self.ids.len() < 2 || !self.livre() {
            return Ok(());
        }
        let antes = self.b().clone();
        let id = if separar { 0 } else { self.m().allocate() };
        for i in &mut self.editor.board.images {
            if !self.ids.contains(&i.id) {
                continue;
            }
            if separar {
                (i.group, i.group_angle) = i.inner.pop().unwrap_or_default();
            } else {
                if i.group != 0 {
                    i.inner.push((i.group, i.group_angle))
                }
                i.group = id;
                i.group_angle = 0.;
            }
        }
        self.terminar(antes)
    }
    pub fn nivel(&mut self, subir: bool) -> Result<()> {
        if self.ids.is_empty() || !self.livre() {
            return Ok(());
        }
        let antes = self.b().clone();
        for i in &mut self.editor.board.images {
            if self.ids.contains(&i.id) {
                i.camada = if subir {
                    (i.camada + 1).min(5)
                } else {
                    i.camada.saturating_sub(1).max(1)
                };
            }
        }
        self.m().images.sort_by_key(|i| i.camada);
        self.terminar(antes)
    }
    pub fn remover(&mut self) -> Result<()> {
        if !self.livre() {
            return Ok(());
        }
        let antes = self.b().clone();
        if let Some(id) = self.corda.take() {
            for outro in std::mem::take(&mut self.cordas_extras) { self.m().delete_cord(outro); }
            self.m().delete_cord(id)
        } else if let Some(id) = self.pino_ativo.take() {
            if self.b().image(id).is_some_and(Image::loose) {
                self.m().delete_image(id)
            } else {
                self.m().remover_pino(id);
            }
        } else {
            for id in std::mem::take(&mut self.ids) {
                self.m().delete_image(id);
            }
        }
        self.terminar(antes)
    }
    // O pino clicado é independente. Sem foco num pino, mantém a edição coletiva.
    pub fn editar_pinos(&mut self, op: impl Fn(&mut Pin)) -> Result<()> {
        let alvo = self.pino_ativo;
        self.aplicar(|i| {
            for (id, pin) in i.pinos_mut() {
                if alvo.is_none_or(|n| n == id) { op(pin); }
            }
        })
    }
    pub fn pinos(&mut self) -> Result<()> {
        if !self.livre() {
            return Ok(());
        }
        let antes = self.b().clone();
        let ativar = self
            .escolhidas()
            .any(|i| i.pin.is_none() && i.shape.is_none());
        for id in self.ids.clone() {
            if self
                .b()
                .image(id)
                .is_some_and(|i| i.pin.is_none() == ativar && i.shape.is_none())
            {
                self.m().toggle_pin(id);
            }
        }
        self.terminar(antes)
    }
    pub fn ligar(&mut self, ate: Id, barbante: bool) -> Result<()> {
        if self
            .b()
            .dono_pino(ate)
            .is_none_or(|i| i.locked || i.shape.is_some())
        {
            return Ok(());
        }
        if self.origens.is_empty() {
            self.origens.push(ate);
            return Ok(());
        }
        if self.origens.contains(&ate) {
            if self.origens.len() == 1 { self.origens.clear(); }
            return Ok(());
        }
        let antes = self.b().clone();
        for de in std::mem::take(&mut self.origens) {
            if de == ate {
                continue;
            }
            for id in [de, ate] {
                if self.b().pin_position(id).is_none() {
                    self.m().toggle_pin(id)
                }
            }
            if self.m().connect(de, ate).is_some() {
                let c = self.m().cords.last_mut().unwrap();
                c.rope = barbante;
                if barbante {
                    c.width = 6.
                }
            }
        }
        self.pausa = Some(ate);
        self.terminar(antes)
    }
    pub fn fragmento(&self) -> Result<Fragment> {
        Fragment::capture(self.b(), &self.ids, &self.recursos)
    }
    pub fn anexar(&mut self, f: Fragment, delta: Point) -> Result<()> {
        let f = f.prepare(self.b().next_id, &self.recursos, delta)?;
        let (ids, ativos) = f.append(self.m());
        self.recursos.extend(ativos);
        self.ids = ids;
        self.ferramenta = 0;
        self.corda = None;
        self.pino_ativo = None;
        Ok(())
    }
    pub fn colar(&mut self, f: Fragment, destino: Option<Point>) -> Result<()> {
        let delta = destino.map_or(p(20., 20.) / self.camera.zoom, |x| x - f.origin());
        let antes = self.b().clone();
        self.anexar(f, delta)?;
        self.terminar(antes)
    }
    pub fn inserir_imagem(&mut self, dados: Vec<u8>, centro: Point) -> Result<()> {
        let tam = crate::arte::dimensoes(&dados)?;
        self.imagem_medida(dados, centro, tam)
    }
    pub fn imagem_medida(
        &mut self,
        dados: Vec<u8>,
        centro: Point,
        (w, h): (i32, i32),
    ) -> Result<()> {
        let tamanho = p(w as f64, h as f64) * (720. / w.max(h) as f64).min(1.);
        let antes = self.b().clone();
        let id = self.m().add_image(centro - tamanho / 2., tamanho);
        self.recursos.insert(id, Arc::new(dados));
        self.trocar(0);
        self.selecionar(id, false);
        self.terminar(antes)
    }
    pub fn inserir_texto(&mut self, s: &str, pos: Point, tam: Point, nota: bool) -> Result<Id> {
        let antes = self.b().clone();
        let mut t = RichText::new(s);
        if nota {
            t.note = 1;
            t.runs[0].style.size=(tam.x.min(tam.y)/10.).round().clamp(22.,2048.) as u16;
            t.background = tinta(0xffea94);
            t.runs[0].style.ink = tinta(0x222222);
            t.runs[0].style.family = "Segoe Print".into();
        } else {
            t.auto_size = 2;
        }
        let id = self.m().add_text(pos, t);
        self.m().image_mut(id).unwrap().size = tam;
        self.trocar(0);
        self.selecionar(id, false);
        self.terminar(antes)?;
        Ok(id)
    }
    pub fn trocar_nota(i: &mut Image) {
        if i.asset != 0 {
            let ativar = !i.polaroid();
            i.moldura(ativar);
            if ativar {
                i.text = Some(i.legenda_oculta.take().unwrap_or_else(|| {
                    let mut t = RichText::new("");
                    t.align = 1;
                    t.background = tinta(0xffffff);
                    t.runs[0].style.family = "Segoe Print".into();
                    t.runs[0].style.ink = tinta(0x202020);
                    Arc::new(t)
                }))
            } else {
                i.legenda_oculta = i.text.take()
            }
        } else if let Some(t) = &mut i.text {
            let t = Arc::make_mut(t);
            if t.note != 0 {
                t.note = if t.note == 1 { 3 } else { 1 };
                t.background = t
                    .other_background
                    .replace(t.background)
                    .unwrap_or_else(|| tinta(if t.note == 1 { 0xffea94 } else { 0xffffff }));
            }
        }
    }
    pub fn desenquadrar(&mut self, selecionados: bool, zoom: bool) -> Result<()> {
        let Some((a, b)) =
            crate::arte::limites(self.b(), if selecionados { Some(&self.ids) } else { None })
        else {
            if !selecionados {
                self.camera.recenter();
                return self.salvar();
            }
            return Ok(());
        };
        self.camera.center = (a + b) / 2.;
        let escala = ((self.vista.x - 165.).max(1.) / (b.x - a.x).max(1.))
            .min((self.vista.y - 195.).max(1.) / (b.y - a.y).max(1.))
            .clamp(0.01, 4.);
        self.camera.zoom = if zoom {
            escala
        } else {
            self.camera.zoom.min(escala)
        };
        self.salvar()
    }
}
