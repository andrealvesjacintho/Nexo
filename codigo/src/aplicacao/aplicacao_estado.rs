// Estado e gestos do quadro.
mod discord;
mod ponteiro;
mod abertura;
mod avisos;
#[path = "../conexoes/painel_pinos.rs"]
mod pins;
#[path="../quadro/detalhe_imagens.rs"]
mod detail;
#[path="../interface/dicas.rs"]
mod hints;
#[path="../interface/dicas_animadas.rs"]
mod demos;
#[path="../interface/ajuda.rs"]
mod ajuda;
use crate::ui::*;
use crate::{
    camera::{Camera, Point},
    graphics::{Graphics, color, rect},
    model::{Board, Editor, Frame, Id, Image, Pin},
    storage::{Assets, State, Storage},
    transfer::Fragment,
};
use anyhow::Result;
use std::{collections::BTreeSet, time::Instant};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;

#[derive(Clone, Copy, PartialEq)]
enum Selection {
    Image(Id),
    Cord(Id),
}
#[path = "../quadro/quadro_recorte.rs"]
mod crop;
#[path = "../quadro/quadro_desenho.rs"]
mod drawing;
#[path="../quadro/edicao_coletiva.rs"]
mod coletivo;
enum Gesture {
    Crop {
        start: crate::model::Crop,
        alca: Option<usize>,
        origem: Point,
    },
    Draw {
        points: Vec<Point>,
        ink: crate::model::Ink,
        width: f64,
    },
    Erase {
        before: Board,
        last: Point,
    },
    Rotate {
        before: Board,
        id: Id,
        start: f64,
    },
    Radius { before: Board, id: Id, frame: Frame, start: Point },
    Vector {
        inicio: Point,
        before: Board,
        id: Id,
        fixed: Point,
        from: bool,
        curve: bool,
    },
    TextBox(Point),
    TextWidth {
        before: Board,
        id: Id,
        left: bool,
    },
    Pan(Point),
    Move {
        before: Board,
        start: Point,
    },
    Duplicate {
        before: Board,
        start: Point,
        source: BTreeSet<Id>,
        pending: Option<Fragment>,
        origins: Vec<Point>,
    },
    Marquee {
        start: Point,
        base: BTreeSet<Id>,
    },
    Resize {
        before: Board,
        start: Point,
        anchor: Point,
    },
    Adjust {
        before: Board,
        id: Id,
        pin: bool,
        grab: Point,
    },
    Connect(Id),
    Relink {
        id: Id,
        from_end: bool,
    },
}

// Interpolação reversível. O último quadro fixa a medida e encerra o redesenho.
#[derive(Default)]
struct Slide {
    // Duração opcional para transições mais lentas no cabeçalho.
    duration_ms: Option<u64>,
    open: bool,
    from: f32,
    start: Option<Instant>,
}
impl Slide {
    fn amount(&self) -> f32 {
        let end = self.open as u8 as f32;
        let Some(at) = self.start else { return end };
        let t = (at.elapsed().as_secs_f32() * 1000. / self.duration_ms.unwrap_or(180) as f32).min(1.);
        // Ease-in-out senoidal com velocidade zero nas extremidades.
        self.from + (end - self.from) * (1. - (std::f32::consts::PI * t).cos()) * 0.5
    }
    fn flip(&mut self) {
        self.from = self.amount();
        self.open = !self.open;
        self.start = Some(Instant::now());
    }
    fn tick(&mut self) {
        if self.start.is_some_and(|t| t.elapsed().as_millis() >= u128::from(self.duration_ms.unwrap_or(180))) {
            self.start = None;
        }
    }
}
mod exportacao_png;
#[derive(Clone, Copy)]
enum Medida { Fonte, Estilo, Vetor, Caneta(usize), Painel }
struct AjusteNumero { barra:Option<BoxF>, campo: Medida, x:f64, passos:i32, mudou:bool, antes:Board, inicial:f64 }
pub struct App {
    numero: Option<AjusteNumero>,
    clique_pino: Option<(Id,Point,bool)>,
    text_slide: Slide,
    pin_slide: Slide,
    pin_target: Option<Id>,
    pin_sample: (u32, f64),
    png: exportacao_png::Panel,
    offscreen: bool,
    paper: std::cell::RefCell<HashMap<(u8, u32), ID2D1Bitmap1>>,
    tip: Tip,
    exemplo: Option<demos::Reproducao>,
    ajuda: Option<ajuda::Guia>,
    typeset: typeset::Typeset,
    writing: Option<writing::Writing>,
    missing: Option<String>,
    pub open_url: Option<String>,
    pub graphics: Graphics,
    ui_scale: f64,
    menu_scale: Option<f64>,
    menu_scroll: f32,
    ponteiro: ponteiro::Painel,
    abertura: abertura::Abertura,
    transicoes: [(f32,Slide);16],
    carga: Slide,
    carga_y: f32,
    associated: bool,
    pub camera: Camera,
    editor: Editor,
    selected: BTreeSet<Id>,
    pens: [(crate::model::Ink, f64); 2],
    tool: Tool,
    cropper: Option<crop::Session>,
    focus: bool,

    presence: discord::Presence,
    settings: Settings,
    menu: bool,
    pin_origin: Point,
    pin_context_id: Option<Id>,
    popup: u8,
    picker: Option<picker::Picker>,
    cord_menu: bool,
    destino_corda: Option<Id>,
    elemento_pinos: Option<Id>,
    origem_corda: Option<Id>,
    pinos_area: Vec<Id>,
    direita: Option<Point>,
    ropes: HashMap<Id, crate::rope::Rope>,
    anchor_cache: std::cell::RefCell<HashMap<Id, Point>>,
    hover: std::cell::RefCell<hover::Hover>,
    clock: Instant,
    acc: f64,
    active: bool,
    rope_brushes:
        std::cell::RefCell<HashMap<u32, windows::Win32::Graphics::Direct2D::ID2D1BitmapBrush1>>,
    wheel_cache: std::cell::OnceCell<Option<ID2D1Bitmap1>>,
    tints: std::cell::RefCell<HashMap<u32, ID2D1Bitmap1>>,
    theme: Theme,
    edge_time: Option<Instant>,
    edge_shift: bool,
    tween: Option<Zoom>,
    assets: Assets,
    detail: detail::Levels,
    bitmaps: HashMap<Id, ID2D1Bitmap1>,
    pin: ID2D1Bitmap1,
    cordas_extras: Vec<Id>,
    selection: Option<Selection>,
    gesture: Option<Gesture>,
    pub cursor: Point,
    storage: Option<Storage>,
    library: Library,
    pub path: PathBuf,
    message: Option<String>,
    aviso: Option<(Instant,usize)>,
    displayed_status: String,
    backup_cloud: bool,
    save_fade: Slide,
    last_save: Option<Instant>,
}

// Testa se o ponto atinge a região.
fn hit(p: Point, x: f64, y: f64, w: f64, h: f64) -> bool {
    p.x >= x && p.x <= x + w && p.y >= y && p.y <= y + h
}
// Calcula a distância ao segmento para detectar cliques.
fn segment_distance(p: Point, a: Point, b: Point) -> f64 {
    let d = b - a;
    let length = d.x * d.x + d.y * d.y;
    if length == 0.0 {
        return (p - a).length();
    }
    let v = p - a;
    let t = ((v.x * d.x + v.y * d.y) / length).clamp(0.0, 1.0);
    (p - (a + d * t)).length()
}
impl App {
    // Abre os recursos locais e propaga falhas de inicialização.
    pub fn open(graphics: Graphics, path: PathBuf, folder: PathBuf) -> Result<Self> {
        let mut app = Self::renderer(graphics, folder, false)?;
        if path.as_os_str().is_empty() {
            app.refresh();
        } else {
            app.request_open(path);
        }
        Ok(app)
    }
    // Constrói apenas o estado gráfico, sem abrir banco ou biblioteca.
    fn renderer(graphics: Graphics, folder: PathBuf, offscreen: bool) -> Result<Self> {
        let pin = graphics
            .decode_bitmap(include_bytes!("../../../recursos/nexo_pino.png"))?
            .0;
        let settings = if offscreen {
            Settings::default()
        } else {
            read_settings(&folder)
        };
        let paper = Default::default();
        let app = Self {
            png: Default::default(),
            offscreen,
            paper,
            tip: Tip::default(),
            exemplo:None,
            ajuda:None,
            typeset: typeset::Typeset::new()?,
            clique_pino: None, numero: None, writing: None,
            missing: None,
            open_url: None,
            graphics,
            ui_scale: 1.,
            menu_scale: None,
            menu_scroll: 0.,
            ponteiro: Default::default(),
            abertura: Default::default(),
            transicoes: Default::default(),
            carga: Default::default(), carga_y:0.,
            associated: false,
            camera: Camera::default(),
            editor: Editor::default(),
            selected: BTreeSet::new(),
            pens: [
                (
                    crate::model::Ink {
                        rgb: 0xf5f5f5,
                        alpha: 1.,
                    },
                    4.,
                ),
                (
                    crate::model::Ink {
                        rgb: 0xffdf44,
                        alpha: 0.42,
                    },
                    26.,
                ),
            ],
            tool: Tool::Select,
            focus: false,
            cropper: None,

            presence: Default::default(),
            settings,
            menu: false,
            pin_origin: Point::default(),
            pin_context_id: None,
            popup: 0,
            text_slide: Slide::default(),
            pin_slide: Slide::default(),
            pin_target: None,
            pin_sample: (0, 0.),
            picker: None,
            cord_menu: false,
            destino_corda: None,
            elemento_pinos: None,
            origem_corda: None,
            pinos_area: Vec::new(),
            direita: None,
            ropes: HashMap::new(),
            anchor_cache: Default::default(),
            hover: Default::default(),
            clock: Instant::now(),
            acc: 0.,
            active: false,
            rope_brushes: Default::default(),
            wheel_cache:Default::default(),
            tints: Default::default(),
            theme: Theme::new()?,
            edge_time: None,
            edge_shift: false,
            tween: None,
            assets: Assets::new(),
            detail: Default::default(),
            bitmaps: HashMap::new(),
            pin,
            cordas_extras: Vec::new(),
            selection: None,
            gesture: None,
            cursor: Point::default(),
            storage: None,
            library: Library::new(folder),
            path: PathBuf::new(),
            message: None,
            aviso: None,
            displayed_status: String::new(),
            backup_cloud: false,
            save_fade: Slide::default(),
            last_save: None,
        };

        Ok(app)
    }
    // A escala da interface não entra no quadro salvo nem na exportação.
    fn ui_limit(&self) -> u32 {
        let g = &self.graphics;
        let room = (g.width as f64 / 800.).min(g.height as f64 / 460.);
        ((room / crate::window::monitor_scale() * 10.).floor() as u32 * 10).clamp(100, 150)
    }

    pub fn apply_ui_zoom(&mut self) {
        let percent = self.settings.ui_percent.clamp(80, self.ui_limit());
        let scale = percent as f64 / 100.;
        self.cursor = self.cursor * (self.ui_scale / scale);
        self.ui_scale = scale;
        self.graphics.set_ui_dpi(crate::window::ui_dpi(percent));
        // Uma janela ampliada pode dispensar a rolagem anterior.
        if self.menu {self.rolar_menu(0.);}
    }

    fn logical_camera(&self) -> Camera {
        Camera { zoom: self.camera.zoom / self.ui_scale, ..self.camera }
    }

    // Obtém o tamanho lógico da vista.
    pub fn view(&self) -> Point {
        self.graphics.logical_size()
    }
    // Projeta a posição do quadro na tela.
    fn screen(&self, p: Point) -> Point {
        self.logical_camera().screen(p, self.view())
    }
    // Converte o ponto da tela para coordenadas do quadro.
    fn world(&self, p: Point) -> Point {
        self.logical_camera().world(p, self.view())
    }
    // Obtém o quadro em uso.
    fn board(&self) -> &Board {
        &self.editor.board
    }
    // Obtém a versão consistente para persistência.
    fn state(&self) -> State {
        State {
            board: match &self.gesture {
                Some(
                    Gesture::Erase { before, .. }
                    | Gesture::Vector { before, .. }
                    | Gesture::Adjust { before, .. }
                    | Gesture::Duplicate { before, .. }
                    | Gesture::Move { before, .. }
                    | Gesture::Rotate { before, .. }
                | Gesture::Radius { before, .. }
                    | Gesture::Resize { before, .. }
                    | Gesture::TextWidth { before, .. },
                ) => before.clone(),
                _ => self.board().clone(),
            },
            camera: self.camera,
        }
    }
    // Envia o estado à fila de salvamento.
    fn persist(&mut self, assets: Assets) {
        // Colagens e Alt+arraste acrescentam itens no fim até o gesto terminar.
        if self.gesture.is_none() && !self.board().images.is_sorted_by_key(|i|i.camada) {
            self.editor.board.images.sort_by_key(|i|i.camada);
        }
        self.editor.board.follow_corners();
        self.displayed_status.clear();
        if self.storage.is_some() {
            if self.last_save.is_none() {
                self.backup_cloud = false;
            }
            self.last_save = Some(Instant::now());
            if !self.save_fade.open {
                self.save_fade.flip();
            }
        }
        if let Some(store) = &self.storage
            && let Err(e) = store.save(self.state(), assets)
        {
            self.error(e);
        }
    }
    // Persiste a câmera depois de sincronizar as ligações.
    pub fn save_view(&mut self) {
        self.sync_ropes();
        self.persist(Assets::new());
    }
    // Solicita a consolidação do salvamento pendente.
    pub fn flush(&mut self) -> Result<()> {
        self.save_view();
        if let Some(store) = &self.storage {
            store.request_checkpoint()?;
        }
        Ok(())
    }
    // Registra uma alteração efetiva no histórico.
    fn commit(&mut self, before: Board, assets: Assets) {
        self.editor.board.follow_corners();
        if self.editor.commit(before) {
            self.typeset.prune(&self.editor.board);
            self.sync_ropes();
            self.message = None;
            self.persist(assets);
        }
    }
    // Guarda o diagnóstico para exibição na interface.
    pub fn error(&mut self, e: impl std::fmt::Display) {
        self.avisar(format!("{e}"),16);
    }
    // Traduz o estado do salvamento para a interface.
    fn status_text(&self) -> String {
        let Some(store) = &self.storage else {
            return String::new();
        };
        let status = store.status();
        if let Some(error) = status.error {
            return format!("Erro ao salvar: {error}");
        }
        if status.pending > 0 {
            return "Salvando…".into();
        }
        "Salvo localmente".into()
    }
    // Indica se outra apresentação é necessária.
    pub fn moving(&self) -> bool {
        self.abertura.ativa() || self.animando_aviso() || self.carga.start.is_some() || self.edge_velocity().is_some() || self.busy() || self.lighter_playing() || self.library.confirmed.is_some_and(|at| {
            let ms = at.elapsed().as_millis();
            ms < 280 || (1520..1800).contains(&ms)
        }) || self.save_fade.start.is_some()
            || self.text_slide.start.is_some()
            || self.pin_slide.start.is_some()
            || ((self.menu || self.config_inicio()) && self.transicoes.iter().any(|(_,s)|s.start.is_some()))
            || self.active
            || self.tween.is_some()
            || self.hover.borrow().animating
    }
    // Indica se existe gesto ativo.
    pub fn tracing(&self) -> bool {
        matches!(
            self.gesture,
            Some(Gesture::Draw { .. } | Gesture::Erase { .. })
        )
    }
    // Indica se o ponteiro está capturado por um gesto.
    fn medida_em(&self,p:Point)->Option<(Medida,f64)> {
        if self.home() || self.modal() || self.busy() || self.menu || self.picker.is_some() || self.dragging() || self.focus || self.cropping() {return None}
        let faixa=|b:BoxF,l:f32,w:f32|inside(p,rect(b.left+l,b.top,w,b.bottom-b.top));
        let (campo,inicial)=if let Some(e)=&self.writing {
            if e.font_search.is_some() || !inside(p,self.buttons()[2]) {return None}
            (Medida::Fonte,e.doc.selected_style().size as f64)
        } else if self.popup!=0 {
            let b=self.pins_box();
            if !inside(p,rect(b.left+84.,b.top,42.,44.)){return None}
            let pin=self.first_pin()?;
            (Medida::Painel,pin.size)
        } else if matches!(self.tool,Tool::Pen|Tool::Marker) && faixa(self.pen_box(),96.,30.) {
            let k=usize::from(self.tool==Tool::Marker);
            (Medida::Caneta(k),self.pens[k].1)
        } else if let Some((b,f))=self.vector_bar() && faixa(b,136.,36.) {
            (Medida::Vetor,f.width as f64)
        } else if let Some((b,_,s,..))=self.bar() && s>0. && faixa(b,84.,40.) {
            (Medida::Estilo,s)
        } else {return None};
        Some((campo,inicial))
    }
    // A captura mantém o cursor horizontal mesmo fora do campo.
    pub fn cursor_numero(&self,p:Point)->bool {
        self.numero.is_some() || self.medida_em(p).is_some()
    }
    pub fn iniciar_numero(&mut self,p:Point)->bool {
        let Some((campo,inicial))=self.medida_em(p) else{return false};
        // Só recalcula a posição da barra ao soltar o valor.
        let barra=match campo {
            Medida::Estilo=>self.bar().map(|b|b.0),
            Medida::Painel=>Some(self.pins_box()),
            _=>None
        };
        self.numero=Some(AjusteNumero{barra,campo,x:p.x,passos:0,mudou:false,antes:self.board().clone(),inicial});
        true
    }
    // A origem fixa evita deriva quando a barra muda de lugar durante o gesto.
    fn ajustar_numero(&mut self,p:Point){
        let alvo = self.pino_individual();
        let a=self.numero.as_mut().unwrap();
        let n=((p.x-a.x)/5.) as i32;
        if n==a.passos{return}
        a.passos=n;
        a.mudou=true;
        let valor=a.inicial+n as f64;
        let tamanho=(a.inicial+4.*n as f64).clamp(4.,256.);
        match a.campo {
            Medida::Fonte=>self.mark(|mut s|{s.size=valor.clamp(1.,2048.) as u16;s}),
            Medida::Caneta(k)=>self.pens[k].1=valor.clamp(1.,128.),
            Medida::Painel if self.popup==2=>self.settings.pin.size=tamanho,
            Medida::Vetor=>for i in &mut self.editor.board.images {
                if self.selected.contains(&i.id) && !i.locked && let Some(f)=&mut i.shape {f.width=valor.clamp(1.,64.) as f32}
            },
            Medida::Estilo if matches!(self.selection,Some(Selection::Cord(_)))=>{
                if let Some(Selection::Cord(id))=self.selection {for c in &mut self.editor.board.cords {if c.id==id || self.cordas_extras.contains(&c.id){c.width=valor.clamp(1.,80.)}}}
            }
            campo=>for i in &mut self.editor.board.images {
                if i.locked || !self.selected.contains(&i.id){continue}
                if matches!(campo,Medida::Estilo) && !matches!(self.selection,Some(Selection::Image(id)) if id==i.id){continue}
                let solto=i.loose();
                let unico = if matches!(campo, Medida::Estilo) { Some(i.id) } else { alvo };
                for (id, pin) in i.pinos_mut() {
                    if unico.is_none_or(|n| n == id) { pin.size = tamanho; }
                }
                if solto {let s=Point::new(tamanho,tamanho);i.position=i.position+(i.size-s)/2.;i.size=s;}
            }
        }
    }
    pub fn dragging(&self) -> bool {
        if self.ponteiro.arraste!=0 {return true}
        if self.numero.is_some(){return true}
        self.gesture.is_some()
    }
    // Permite recalcular o encaixe ao mudar Shift com o mouse parado.
    pub(super) fn encaixando(&self)->bool {
        self.edge_shift && matches!(self.gesture,Some(Gesture::Adjust{pin:true,..}))
    }
    pub fn shift_snap(&self) -> bool {
        matches!(
            self.gesture,
            Some(Gesture::Adjust{pin:true,..} | Gesture::Rotate { .. } | Gesture::Vector { .. } | Gesture::Duplicate { .. })
        )
    }
    // Rampa quadrática em pixels de interface por segundo, independente do zoom.
    fn edge_velocity(&self) -> Option<Point> {
        if !matches!(self.gesture,Some(Gesture::Vector {curve:false,..}|Gesture::Connect(_)|Gesture::Relink{..})) {return None}
        let p=self.cursor;
        let v=self.view();
        if p.x<0. || p.y<0. || p.x>=v.x || p.y>=v.y {return None}
        let axis=|d:f64| ((44.-d).max(0.)/44.).powi(2);
        let dir=Point::new(axis(v.x-p.x)-axis(p.x),axis(v.y-p.y)-axis(p.y));
        (dir.length()>0.).then_some(dir*560.)
    }
    fn pan_edge(&mut self) {
        if let Some(speed)=self.edge_velocity() {
            let now=Instant::now();
            let dt=self.edge_time.replace(now).map_or(0.,|t|now.duration_since(t).as_secs_f64().min(0.035));
            self.camera.center = self.camera.center + speed * (dt/self.logical_camera().zoom);
            self.drag(self.cursor,self.edge_shift);
            self.sync_ropes();
        } else if self.edge_time.take().is_some() {self.save_view()}
    }
    // Atualiza câmera, física e desenho no instante atual.
    pub fn frame(&mut self) {
        let ocupado=self.busy();
        if ocupado!=self.carga.open {
            self.carga.flip();
            if ocupado {self.carga_y=if self.library.image_loading {self.view().y as f32/2.} else if self.home(){112.}else{73.};}
        }
        if !self.settings.animacoes {
            self.carga.start=None;
            self.pin_slide.start=None;
            self.text_slide.start=None;
            self.save_fade.start=None;
            for (_,s) in &mut self.transicoes { s.start=None; }
        }
        self.carga.tick();
        if ocupado {
            self.library.loading_since.get_or_insert_with(Instant::now);
        } else {
            self.library.loading_since = None;
        }
        self.atualizar_abertura();
        self.update_lighter();
        self.update_discord();
        self.save_fade.tick();
        self.text_slide.tick();
        self.pin_slide.tick();
        if !self.menu && !self.config_inicio() {self.graphics.revelar(1.);}
        for (_,s) in &mut self.transicoes {s.tick();}
        if let Some(z) = &self.tween {
            let t = if self.settings.animacoes {(z.time.elapsed().as_secs_f64() / 0.13).min(1.)}else{1.};
            let goal = z.to + (z.from - z.to) * (1. - t).powi(3);
            if let Some((from, to)) = z.centers {
                self.camera.center = to + (from - to) * (1. - t).powi(3);
                self.camera.zoom = goal.clamp(0.01, 4.);
            } else {
                self.camera
                    .zoom_at(goal / self.camera.zoom, z.at * self.ui_scale, self.view() * self.ui_scale);
            }
            if t >= 1. {
                self.tween = None;
                self.save_view();
            } else {
                self.sync_ropes();
            }
        }
        self.pan_edge();
        self.animate();
        self.update_hover();
        self.atualizar_exemplo();
        self.detail.begin();
        self.draw_preview();
        if !self.offscreen && !self.busy() && !self.home() && self.tween.is_none() && !self.dragging() {self.detail.request(&self.assets);}
    }
    // Detecta se o resultado exige atualização visual.
    pub fn status_changed(&mut self) -> bool {
        if self.concluir_aviso() || self.proxima_cena() {return true}
        if self.library.confirmed.is_some_and(|at| at.elapsed().as_millis() >= 1800) {
            self.library.confirmed = None;
            return true;
        }
        if self.detail.poll(&self.graphics) {return true}
        if self.poll_png() {
            return true;
        }
        if self.tip.ready() {
            return true;
        }
        if self.poll_library() {
            return true;
        }
        // Agrupa gravações próximas sem reiniciar a animação a cada tecla.
        if let Some(at) = self.last_save
            && at.elapsed().as_millis() >= if self.backup_cloud { 1800 } else { 550 }
            && self
                .storage
                .as_ref()
                .is_none_or(|db| db.status().pending == 0)
        {
            self.last_save = None;
            if self.save_fade.open {
                self.save_fade.flip();
            }
            return true;
        }
        if self.displayed_status == "Salvo localmente"
            && self.storage.as_ref().is_some_and(|db| {
                let s = db.status();
                s.pending == 0 && s.error.is_none() && s.backup.is_none()
            })
        {
            return false;
        }
        // Consumir apenas uma vez o aviso enviado pelo gravador assíncrono.
        if let Some(db) = &self.storage
            && let Some(name) = db.take_backup()
        {
            // A nuvem sinaliza a cópia local. Alertas de perda de conteúdo continuam explícitos.
            self.backup_cloud = true;
            self.last_save = Some(Instant::now());
            if !self.save_fade.open {
                self.save_fade.flip();
            }
            if name.ends_with("cópia salva ao lado") {
                self.avisar(name,11);
            }
            return true;
        }
        let next = self.status_text();
        if next == self.displayed_status {
            return false;
        }
        self.displayed_status = next;
        true
    }
    // Projeta posição e tamanho do elemento na tela.
    fn image_bounds(&self, image: &Image) -> (Point, Point) {
        (self.screen(image.position), image.size * (self.camera.zoom / self.ui_scale))
    }
    // Usa a mesma geometria no desenho, no clique e na máscara.
    fn screen_frame(&self, i: &Image) -> Frame {
        let f = i.moldura_selecao();
        Frame { center: self.screen(f.center), half: f.half * self.logical_camera().zoom, ..f }
    }
    // Identifica o pino atingido pelo ponteiro.
    fn pin_at(&self, p: Point) -> Option<Id> {self.pin_near(p,0.)}
    fn hover_pin(&self)->Option<Id> {
        if self.gesture.is_some() || !self.settings.fade || self.offscreen || self.menu || self.modal() || self.popup!=0 || self.cursor.x<0. {return None}
        self.pin_near(self.cursor,9.)
    }
    fn pin_near(&self,p:Point,extra:f64)->Option<Id> {
        self.board().ancoras().rev().find_map(|(id, _, pin, ponta)| {
            let anchor = self.screen(ponta);
            let scale = pin.size * (self.camera.zoom / self.ui_scale) / Pin::WIDTH;
            let head = anchor + (Pin::HEAD - Pin::TIP) * scale;
            let neck = anchor + pin.neck_offset() * (self.camera.zoom / self.ui_scale);
            ((p - anchor).length() <= 6.+extra
                || (p - head).length() <= (221. * scale).max(5.)+extra
                || segment_distance(p, anchor, neck) <= (132. * scale).max(5.)+extra
                || (p - (anchor + (Point::new(890., 445.) - Pin::TIP) * scale)).length()
                    <= 294. * scale+extra)
                .then_some(id)
        })
    }
    // Localiza as duas extremidades da conexão.
    fn endpoints(&self, id: Id) -> Option<(Point, Point)> {
        let cord = self.board().cords.iter().find(|c| c.id == id)?;
        Some((
            self.screen(self.board().no_pino(cord.from)?),
            self.screen(self.board().no_pino(cord.to)?),
        ))
    }

    // Posiciona a barra lateral conforme a altura disponível.
    fn step_tool(&self) -> f32 {
        ((self.view().y as f32 - 86.) / 12.).clamp(28., 42.)
    }
    // A última ferramenta também cabe em janelas menores ou com DPI alto.
    fn sidebar(&self) -> f32 {
        ((self.view().y as f32 - (self.step_tool() * 12. + 14.)) / 2.).max(65.)
    }
    // O painel conserva a escala de abertura para manter os botões sob o cursor.
    fn menu_factor(&self) -> f64 {
        if self.config_inicio() {return 1.}
        (self.menu_scale.unwrap_or(self.ui_scale) / self.ui_scale).min((self.view().x / 404.).max(0.1))
    }
    // Retoma da posição atual mesmo em inversões rápidas.
    fn posicao_opcao(&self,linha:usize,destino:f32)->f32 {
        let (inicio,s)=&self.transicoes[linha];
        if s.start.is_none() {return destino}
        inicio+(destino-inicio)*s.amount()
    }
    fn animar_opcao(&mut self,linha:usize,antes:f32) {
        if !self.settings.animacoes {return;}
        let inicio=self.posicao_opcao(linha,antes);
        let mut s=Slide::default();
        s.flip();
        self.transicoes[linha]=(inicio,s);
    }
    fn modo_grade(&self)->usize {
        if !self.settings.grid {0} else if self.settings.linhas {2} else {1}
    }
    // Desenho, dicas e clique usam a mesma área em qualquer escala.
    fn amostra_quadro(&self,k:usize)->BoxF {
        rect(174.+k as f32*34.,self.settings_rect().top+116.-self.menu_scroll,32.,32.)
    }
    // Ordem visual compartilhada pela pintura, dicas e áreas de clique.
    const OPCOES:[usize;15]=[3,4,9,13,14,15,16,5,6,7,10,2,11,17,18];
    // A biblioteca reaproveita as opções gerais, sem os controles específicos do quadro.
    fn config_inicio(&self) -> bool {
        self.home() && self.library.configurando
    }
    fn itens_secao(&self, k: usize) -> &'static [usize] {
        match k {
            0 if self.config_inicio() => &[2,4,5,17],
            0 => &[2,3,4,5,6,7,17],
            1 => &[9,10,11,18],
            _ => &[13,14,15],
        }
    }
    fn linha_menu(&self, n: usize) -> Option<usize> {
        let mut linha = 1;
        for (k, titulo) in [1,8,12].into_iter().enumerate() {
            if n == titulo { return Some(linha) }
            linha += 1;
            if self.settings.categorias[k] {
                let ids = self.itens_secao(k);
                if let Some(i) = ids.iter().position(|&id| id == n) { return Some(linha+i) }
                linha += ids.len();
            }
        }
        (n == 16 && !self.config_inicio()).then_some(linha)
    }
    fn altura_base(&self) -> f32 { if self.config_inicio() {192.} else {228.} }
    fn altura_menu(&self) -> f64 {
        if self.ponteiro.aberto {return 264.}
        let linhas: usize = (0..3).filter(|&k| self.settings.categorias[k])
            .map(|k| self.itens_secao(k).len()).sum();
        self.altura_base() as f64 + 36. * linhas as f64
    }
    fn fim_opcoes(&self, r: BoxF) -> f32 {
        r.bottom - if self.config_inicio() { 42. } else { 78. }
    }
    // As coordenadas internas são as da barra do editor. Na tela inicial,
    // apenas a origem horizontal se desloca para acompanhar o cabeçalho.
    fn deslocamento_config(&self) -> f32 {
        if self.config_inicio() { self.painel_inicio().left - 80. } else { 0. }
    }
    fn local_config(&self, p: Point) -> Point {
        (p - Point::new(self.deslocamento_config() as f64, 0.)) / self.menu_factor()
    }
    fn opcao_em(&self,p:Point)->Option<usize> {
        let r=self.settings_rect();
        if !inside(p,r) || p.y<r.top as f64+6. {return None}
        if p.y >= self.fim_opcoes(r) as f64 {return (!self.config_inicio() && p.y < (r.bottom-42.) as f64).then_some(6)}
        let linha=((p.y-r.top as f64-6.+self.menu_scroll as f64)/36.) as usize;
        Self::OPCOES.iter().position(|&n|self.linha_menu(n)==Some(linha))
    }
    // Revela as linhas sem deformar os controles.
    fn alturas_secoes(&self)->[f32;3] {
        std::array::from_fn(|k| 36.*self.itens_secao(k).len() as f32*self.posicao_opcao(12+k,self.settings.categorias[k] as u8 as f32))
    }
    fn settings_rect(&self) -> BoxF {
        let mut r=self.painel_altura(self.altura_menu() as f32);
        if self.ponteiro.aberto {
            if self.config_inicio(){r.left=r.right-268.;}else{r.right=r.left+268.;}
        }
        r
    }
    fn painel_altura(&self,altura:f32)->BoxF {
        if self.config_inicio() {
            return rect(80., 86., 316., altura.min((self.view().y as f32 - 94.).max(48.)));
        }
        let height = (self.view().y / self.menu_factor()) as f32;
        // Mantém o rodapé na altura do botão e rola apenas o conteúdo.
        // Conserva a âncora de abertura durante cliques consecutivos no zoom.
        let passo=((height-86.)/12.).clamp(28.,42.);
        let lateral=((height-12.*passo-14.)/2.).max(65.);
        let bottom=(lateral+30.+11.5*passo).min(height-8.);
        let h=altura.min((bottom-8.).max(48.));
        rect(80., bottom-h, 316., h)
    }
    pub(crate) fn roda_configuracoes(&mut self,p:Point,delta:f32)->bool {
        if !(self.menu || self.config_inicio()) || self.picker.is_some() || !inside(self.local_config(p),self.settings_rect()) {return false}
        self.rolar_menu(delta);
        true
    }
    fn rolar_menu(&mut self, delta:f32) {
        let r=self.settings_rect();
        let max=(self.altura_menu() as f32-(r.bottom-r.top)).max(0.);
        self.menu_scroll=(self.menu_scroll-delta*0.6).clamp(0.,max);
    }
    // Biblioteca e quadro compartilham a persistência e os atalhos dos controles.
    fn clique_config(&mut self, p: Point) -> bool {
        let inicio = self.config_inicio();
        let centro_tema=p;
        if self.ponteiro.aberto {return self.clique_ponteiro(p)}
        let p = self.local_config(p);
        let r = self.settings_rect();
        if inside(p, r) {
            if inside(p,Self::botao_feedback(r,self.menu_scroll)) {
                self.pedir_feedback();
                return true;
            }
            if p.y < self.fim_opcoes(r) as f64 {
            for (k,n) in [1,8,12].into_iter().enumerate(){
                let y=r.top+6.+36.*self.linha_menu(n).unwrap() as f32-self.menu_scroll;
                if inside(p,rect(r.left,y,316.,36.)){
                    let anterior=self.settings.categorias[k] as u8 as f32;
                    self.settings.categorias[k]^=true;
                    self.animar_opcao(12+k,anterior);
                    self.rolar_menu(0.);
                    write_settings(&self.library.folder,&self.settings);
                    return true;
                }
            }
            for k in 0..=self.settings.grid as usize {
                if inicio || !self.settings.categorias[0] {break}
                let b=self.amostra_quadro(k);
                if inside(p,b) {
                    let s=self.menu_factor() as f32;
                    self.open_picker(rect((r.right-32.)*s,b.top*s,32.*s,32.*s),self.cor_quadro(k),picker::Target::Quadro(k));
                    return true;
                }
            }
            }
            if let Some(i)=self.opcao_em(p) {
                if (i==7 || i==9) && p.x < 272. || i==9 && !self.settings.fade || i==4 && !self.settings.discord { return true; }
                match i as usize {
                    0 => {
                        if !(254.0..380.0).contains(&p.x) {return true}
                        let modo=((p.x-254.)/42.) as usize;
                        if modo!=self.modo_grade() {self.animar_opcao(0,self.modo_grade() as f32);}
                        self.settings.grid=modo!=0;
                        self.settings.linhas=modo==2;
                    }
                    13 if self.settings.cursor_personalizado && (290.0..332.0).contains(&p.x) => {
                        self.ponteiro.aberto=true;
                        self.menu_scroll=0.;
                        return true;
                    }
                    13 => {self.settings.cursor_personalizado ^= true; self.rolar_menu(0.);},
                    11 => {if self.settings.animacoes {let _=self.graphics.capturar_tema(centro_tema,||self.draw());} self.animar_opcao(11,self.settings.claro as u8 as f32); self.settings.claro ^= true},
                    1 => {self.animar_opcao(1,self.settings.grain as u8 as f32); self.settings.grain ^= true},
                    2 if inicio => {
                        self.settings.fechar_direita ^= true;
                        self.library.configurando = false;
                    }
                    2 => {self.animar_opcao(2,self.settings.physics as u8 as f32); self.settings.physics ^= true},
                    3 if (290.0..332.0).contains(&p.x) => {
                        // O botão + publica novamente sem mudar a privacidade do título.
                        if !self.settings.discord { self.animar_opcao(3,0.); }
                        self.settings.discord=true;
                        self.reenviar_atividade();
                    }
                    3 => {self.animar_opcao(3,self.settings.discord as u8 as f32); self.settings.discord ^= true},
                    4 => {self.animar_opcao(4,self.settings.discord_title as u8 as f32); self.settings.discord_title ^= true},
                    8 => {self.animar_opcao(8,self.settings.fade as u8 as f32); self.settings.fade ^= true},
                    9 => {
                        let a=self.settings.intensity.min(100);
                        self.settings.intensity=if p.x<302. {a.saturating_sub(5)} else if p.x<350. {75} else {(a+5).min(100)};
                    }
                    10 => {self.animar_opcao(10,self.settings.tips as u8 as f32); self.settings.tips ^= true;self.tip.motion(false)},
                    14 => {self.settings.animacoes ^= true; self.exemplo=None;},
                    12 if self.settings.tips && self.settings.animacoes => {self.animar_opcao(15,self.settings.dicas_animadas as u8 as f32);self.settings.dicas_animadas^=true},
                    7 => {
                        let current = (self.ui_scale * 100.).round() as u32;
                        let next = if p.x < 302. {
                            (current - 10).max(80)
                        } else if p.x < 350. {
                            100
                        } else {
                            (current + 10).min(self.ui_limit())
                        };
                        if next != current {
                            self.settings.ui_percent = next;
                            self.apply_ui_zoom();
                            if !inicio { self.menu_scale.get_or_insert(current as f64 / 100.); }
                            self.rolar_menu(0.);
                            write_settings(&self.library.folder, &self.settings);
                        }
                        return true;
                    }
                    6 => {
                        self.show_png();
                        return true;
                    }
                    5 => {
                        if let Err(e)=self.pedir_associacao(){ self.error(e); }
                        return true;
                    }
                    _ => return true,
                }
            }
        } else {
            self.menu = false;
            self.library.configurando = false;
            return true;
        }
        if !inicio { self.sync_ropes(); }
        write_settings(&self.library.folder, &self.settings);
        return true;
    }
    // Encaminha o clique aos controles e informa se foi consumido.
    fn controls(&mut self, p: Point) -> bool {
        if self.focus {
            return false;
        }
        let v = self.view();
        let top = self.sidebar();
        if inside(p, rect(16., top, 54., self.step_tool() * 12. + 14.))
            && !(self.menu && inside(p / self.menu_factor(), self.settings_rect())) {
            self.popup = 0;
            self.cord_menu = false;
            self.origem_corda=None; self.pinos_area.clear();
            self.destino_corda=None;
            self.elemento_pinos=None;
            let slot = ((p.y - top as f64 - 6.) / self.step_tool() as f64).floor() as usize;

            if slot >= 11 {
                self.menu = !self.menu;
                self.menu_scale = None;
                self.menu_scroll = 0.;
                self.ponteiro.aberto=false;
                if self.menu {
                    match crate::window::associated() {
                        Ok(on) => self.associated = on,
                        Err(err) => self.error(err),
                    }
                }
            } else {
                self.cord_menu = slot == 3;
                self.tool = [
                    Tool::Select,
                    Tool::Hand,
                    Tool::Pin,
                    Tool::Cord,
                    Tool::Text,
                    Tool::Note,
                    Tool::Line,
                    Tool::Arrow,
                    Tool::Pen,
                    Tool::Marker,
                    Tool::Eraser,
                ][slot];
                self.menu = false;
            }
            return true;
        }
        if self.cord_menu {
            self.cord_menu = false;
            let r = rect(80., top + 108., 195., 92.);
            if inside(p, r) {
                self.settings.rope = p.y < r.top as f64 + 46.;
                write_settings(&self.library.folder, &self.settings);
                return true;
            }
        }
        if self.menu { return self.clique_config(p); }
        if inside(p, rect(v.x as f32 - 224., v.y as f32 - 62., 205., 44.)) {
            let d = v.x - p.x;
            if d > 174. {
                self.recentre()
            } else if d > 124. {
                self.zoom(1. / 1.2, v / 2.)
            } else if d < 66. {
                self.zoom(1.2, v / 2.)
            } else {
                self.zoom(1. / self.camera.zoom, v / 2.)
            }
            return true;
        }
        false
    }
    // Referencial da seleção individual. Uma seleção múltipla conserva os eixos da tela.
    fn single_frame(&self) -> Option<(Id, Frame)> {
        if let Some(f) = groups::frame(self.board(), &self.selected) {
            return Some((
                *self.selected.first()?,
                Frame {
                    center: self.screen(f.center),
                    half: f.half * (self.camera.zoom / self.ui_scale),
                    ..f
                },
            ));
        }
        if self.selected.len() != 1 {
            return None;
        }
        let i = self.board().image(*self.selected.first()?)?;
        i.rotatable().then(|| (i.id, self.screen_frame(i)))
    }
    // O afastamento mantém a alça separada do pino superior, inclusive sob zoom.
    fn rotation_handle(&self) -> Option<(Id, Point, Point)> {
        if self.protected() {
            return None;
        }
        let (id, f) = self.single_frame()?;
        let top = f.center + f.turn(Point::new(0., -f.half.y));
        let gap = self
            .board()
            .image(id)?
            .pinos()
            .map(|(_, p)| p.size * self.logical_camera().zoom * 0.78 + 12.)
            .fold(34., f64::max);
        Some((id, top, top + f.turn(Point::new(0., -gap))))
    }
    // Caixa original para desenhar a moldura e localizar as alças no referencial local.
    fn selection_rect(&self) -> Option<BoxF> {
        if let Some((_, f)) = self.single_frame() {
            Some(area(f.center - f.half, f.center + f.half))
        } else {
            self.bounds()
        }
    }
    // Desfaz o giro apenas para a captura das alças locais.
    pub fn cursor_canto(&self, p: Point) -> Option<i32> {
        if self.home() || self.modal() || self.editing() || self.tool!=Tool::Select
            || self.selected.is_empty() || self.frozen_size() || self.selected_line().is_some() {return None}
        let r=self.selection_rect()?;
        let local=self.selection_point(p);
        // As alças laterais alteram apenas a largura do texto.
        if self.selected.len()==1 && self.selected.first().and_then(|id|self.board().image(*id))
            .and_then(|i|i.text.as_ref()).is_some_and(|t|t.auto_size!=0)
            && [r.left,r.right].iter().any(|x|(Point::new(*x as f64,(r.top+r.bottom) as f64/2.)-local).length()<=8.) {
            let angulo=self.single_frame().map_or(0., |(_,f)| f.sin.atan2(f.cos));
            return Some(((angulo/std::f64::consts::FRAC_PI_4).round() as i32).rem_euclid(4))
        }
        let n=corners(r).iter().position(|q| (*q-local).length()<=8.)?;
        // A direção acompanha a rotação da moldura.
        let d=corners(r)[n]-corners(r)[(n+2)%4];
        let angulo=self.single_frame().map_or(0., |(_,f)| f.sin.atan2(f.cos));
        Some(((angulo/std::f64::consts::FRAC_PI_4).round() as i32 + if d.x*d.y>0. {1}else{3}).rem_euclid(4))
    }
    fn selection_point(&self, p: Point) -> Point {
        self.single_frame().map_or(p, |(_, f)| f.unproject(p))
    }
    // Afasta as barras inferiores da alça caso o elemento esteja invertido.
    fn controls_bounds(&self, i: &Image) -> (Point, Point) {
        let (a, mut s) = self.screen_frame(i).bounds();
        if let Some((id, _, h)) = self.rotation_handle()
            && i.id == id
        {
            s.y = s.y.max(h.y - a.y + 5.);
        }
        (a, s)
    }
    // Calcula o retângulo da seleção.
    fn bounds(&self) -> Option<BoxF> {
        let mut l = Point::new(f64::MAX, f64::MAX);
        let mut r = Point::new(f64::MIN, f64::MIN);
        let mut any = false;
        for i in &self.board().images {
            if self.selected.contains(&i.id) {
                let (p, s) = self.screen_frame(i).bounds();
                l.x = l.x.min(p.x);
                l.y = l.y.min(p.y);
                r.x = r.x.max(p.x + s.x);
                r.y = r.y.max(p.y + s.y);
                any = true;
            }
        }
        any.then(|| area(l, r))
    }
    // Substitui a seleção pelo elemento indicado.
    fn select_only(&mut self, id: Id) {
        self.selected.clear();
        self.selected.insert(id);
        self.selection = Some(Selection::Image(id));
    }
    // Trata o teclado principal e o numérico sem interromper a digitação de V.
    pub fn atalho_selecao(&mut self, tecla:u32, ctrl:bool)->bool {
        if self.home() || self.modal() || self.busy() || self.naming() {return false}
        match (ctrl,tecla) {
            (false,86) if !self.editing() => {
                self.cancel_gesture();
                self.tool_key(86);
                true
            }
            (true,50|98) if !self.dragging() => {
                if self.editing() && let Some(e)=&self.writing {
                    self.select_only(e.id);
                }
                self.navigation(50);
                true
            }
            _=>false
        }
    }
    // Seleciona a ferramenta pelo atalho.
    pub fn tool_key(&mut self, key: u32) {
        self.elemento_pinos=None;
        self.destino_corda=None;
        self.origem_corda=None; self.pinos_area.clear();
        self.popup = 0;

        self.tool = match key {
            66 => Tool::Pen,
            1066 => Tool::Marker,
            69 => Tool::Eraser,
            76 => Tool::Line,
            65 => Tool::Arrow,
            84 => Tool::Text,
            78 => Tool::Note,
            86 => Tool::Select,
            72 => Tool::Hand,
            80 => Tool::Pin,
            67 => Tool::Cord,
            _ => return,
        };
        self.menu = false;
        self.cord_menu = !self.focus && self.tool == Tool::Cord;
    }
    // Captura o ponto inicial do deslocamento.
    pub fn iniciar_direita(&mut self,p:Point)->bool {
        if self.home() || self.modal() || self.busy() || self.dragging() || self.picker.is_some()
            || self.selecting() || self.cropping() {return false;}
        self.direita=Some(p);
        true
    }
    pub fn soltar_direita(&mut self,p:Point)->bool {
        let Some(inicio)=self.direita else {return false;};
        self.move_cursor(p,false);
        self.direita=None;
        if matches!(self.gesture,Some(Gesture::Pan(_))) {self.finish_gesture(p);}
        else {self.context_at(inicio);}
        true
    }
    pub fn start_pan(&mut self, p: Point) {
        self.tween = None;
        self.cancel_gesture();
        self.gesture = Some(Gesture::Pan(p));
    }
    // Uma foto individual também pode ser colada em aplicativos externos.
    pub fn foto_selecionada(&self)->Option<(crate::storage::Asset,Option<crate::model::Crop>)>{
        if self.selected.len()!=1 {return None}
        let foto=self.board().image(*self.selected.iter().next()?)?;
        Some((self.assets.get(&foto.asset)?.clone(),foto.crop))
    }
    // Serializa os elementos selecionados para cópia.
    pub fn selection_bytes(&self) -> Result<Vec<u8>> {
        Fragment::capture(self.board(), &self.selected, &self.assets)?.encode()
    }
    // Cria a cópia deslocada sem usar o clipboard do sistema.
    fn local_copy(&self, delta: Point) -> Result<Fragment> {
        let mut copy = Fragment::capture(self.board(), &self.selected, &self.assets)?.prepare(
            self.board().next_id, &self.assets, delta,
        )?;
        // Só a duplicação local pode apontar para vizinhos fora da seleção.
        let ids: HashMap<_,_> = self.board().images.iter().filter(|i| self.selected.contains(&i.id))
            .zip(&copy.board.images).flat_map(|(a,b)|a.ids_pinos().zip(b.ids_pinos())).collect();
        for (cords, asleep) in [(&self.board().cords,false),(&self.board().dormant,true)] {
            for c in cords {
                if ids.contains_key(&c.from) == ids.contains_key(&c.to) { continue }
                let mut link = c.clone();
                link.id = copy.board.allocate();
                link.from = *ids.get(&c.from).unwrap_or(&c.from);
                link.to = *ids.get(&c.to).unwrap_or(&c.to);
                if asleep {copy.board.dormant.push(link)} else {copy.board.cords.push(link)}
            }
        }
        Ok(copy)
    }
    // Define o conjunto selecionado após a cópia.
    fn select_group(&mut self, ids: BTreeSet<Id>) {
        self.selected = ids;
        self.selection = self.selected.first().copied().map(Selection::Image);
        self.menu = false;
        self.cord_menu = false;
        self.popup = 0;
        self.tool = Tool::Select;
    }
    // Insere a cópia preparada e seleciona seus elementos.
    fn insert_fragment(&mut self, fragment: Fragment) {
        let before = self.board().clone();
        let (ids, new) = fragment.append(&mut self.editor.board);
        self.assets.extend(new.clone());
        self.select_group(ids);
        self.commit(before, new);
        self.check_fonts();
    }
    // Duplica a seleção sem alterar a área de transferência.
    pub fn duplicate(&mut self) {
        if self.selected.is_empty() || self.dragging() {
            return;
        }
        match self.local_copy(Point::new(24., 24.) / (self.camera.zoom / self.ui_scale)) {
            Ok(fragment) => self.insert_fragment(fragment),
            Err(e) => self.error(e),
        }
    }

    // Inicia o gesto apropriado ao alvo e à ferramenta.
    pub fn start_left(&mut self, p: Point, shift: bool, alt: bool) -> bool {
        self.cancel_gesture();
        self.verificar_saida_do_elemento(p);
        self.cursor = p;
        self.message = None;
        self.tween = None;
        if self.cropping() {
            return self.crop_press(p);
        }
        if self.popup != 0 {
            if !inside(p,self.pins_box()) && inside(p,rect(16.,self.sidebar(),54.,self.step_tool()*12.+14.)) {
                self.popup=0;
            } else {self.click_pins(p);return false}
        }
        // Evita acionar opções que ainda estão se movendo.
        if self.menu && self.transicoes[12..15].iter().any(|(_,s)|s.start.is_some())
            && inside(p/self.menu_factor(),self.painel_altura((self.altura_base()+self.alturas_secoes().iter().sum::<f32>()).max(self.altura_menu() as f32))) {return true}
        if self.controls(p) {
            return self.ponteiro.arraste != 0;
        }
        if self.pen_control(p) {
            return false;
        }
        if matches!(self.tool, Tool::Pen | Tool::Marker | Tool::Eraser) {
            self.begin_pen(p);
            return true;
        }
        if matches!(self.tool, Tool::Line | Tool::Arrow) {
            if self.vector_color_click(p) || self.vector_click(p) { return false; }
            // As alças visíveis têm prioridade, sem encerrar a criação em série.
            if !alt && self.start_endpoint(p) {return true}
            self.start_vector(p);
            return true;
        }
        if matches!(self.tool,Tool::Note|Tool::Text) {
            self.gesture = Some(Gesture::TextBox(p));
            return true;
        }
        if self.tool == Tool::Hand {
            self.start_pan(p);
            return true;
        }
        if self.tool == Tool::Select
            && !alt
            && self.popup == 0
            && let Some((id, _, handle)) = self.rotation_handle()
            && (p - handle).length() <= 9.
        {
            let d = p - self.single_frame().unwrap().1.center;
            self.gesture = Some(Gesture::Rotate {
                before: self.board().clone(),
                id,
                start: d.y.atan2(d.x),
            });
            return true;
        }
        if !alt && self.popup == 0 && let Some((id, frame, knob)) = self.radius_handle()
            && (p - knob).length() <= 7. {
            self.gesture = Some(Gesture::Radius { before: self.board().clone(), id, frame, start: p });
            return true;
        }
        let local = self.selection_point(p);
        if self.unlock_box().is_some_and(|r| inside(p, r)) {
            self.organize(76, false);
            return false;
        }
        if self.clique_coletivo(p) || self.vector_click(p)
            || self.note_click(p)
            || self.style_click(p)
        {
            return false;
        }
        if !alt && !self.protected() && self.tool == Tool::Select && self.start_endpoint(p) {
            return true;
        }
        if alt && self.tool == Tool::Select {
            let target = self.pin_at(p).and_then(|id| self.board().dono_pino(id)).map(|i| i.id).or_else(|| {
                self.board().images.iter().rev().find_map(|i| {
                    let (a, s) = self.image_bounds(i);
                    self.vector_hit(i, p, a, s).then_some(i.id)
                })
            });
            if let Some(id) = target {
                self.pick_unit(id, false);
                match self.local_copy(Point::default()) {
                    Ok(copy) => {
                        let origins = copy.board.images.iter().map(|i| i.position).collect();
                        self.gesture = Some(Gesture::Duplicate {
                            before: self.board().clone(),
                            start: self.world(p),
                            source: self.selected.clone(),
                            pending: Some(copy),
                            origins,
                        });
                        return true;
                    }
                    Err(e) => {
                        self.error(e);
                        return false;
                    }
                }
            }
        }
        if self.tool == Tool::Select
            && self.selected.len() == 1
            && self.pin_at(p).is_none()
            && let Some(id) = self.selected.first().copied()
            && self
                .board()
                .image(id)
                .and_then(|i| i.text.as_ref())
                .is_some_and(|t| t.auto_size != 0)
            && !self.frozen_size()
            && let Some(r) = self.selection_rect()
        {
            let mid = (r.top + r.bottom) as f64 / 2.;
            if let Some(left) = [true, false].into_iter().find(|left| {
                (local - Point::new(if *left { r.left as f64 } else { r.right as f64 }, mid))
                    .length()
                    <= 8.
            }) {
                self.gesture = Some(Gesture::TextWidth {
                    before: self.board().clone(),
                    id,
                    left,
                });
                return true;
            }
        }
        if self.tool == Tool::Select
            && self.pin_at(p).is_none()
            && (groups::frame(self.board(), &self.selected).is_some() || self.cord_at(p).is_none())
            && !self.frozen_size()
            && let Some(r) = self.selection_rect()
            && self.selected_line().is_none()
            && let Some(n) = corners(r).iter().position(|q| (*q - local).length() <= 8.)
        {
            self.gesture = Some(Gesture::Resize {
                before: self.board().clone(),
                start: self.world(corners(r)[n]),
                anchor: self.world(corners(r)[(n + 2) % 4]),
            });
            return true;
        }
        if self.tool==Tool::Cord {
            self.destino_corda=None;
            let Some(alvo)=self.alvo_corda(p) else {
                // Uma caixa começada no fundo prepara as origens sem criar pinos.
                self.origem_corda=None; self.pinos_area.clear();
                if !shift {
                    self.selected.clear();
                    self.selection = None;
                }
                self.gesture = Some(Gesture::Marquee { start: p, base: self.selected.clone() });
                return true;
            };
            let id=self.origem_corda.unwrap_or(alvo);
            if self.selected.len() < 2 {
                if let Some(dono) = self.board().dono_pino(id) {
                    self.select_only(dono.id);
                }
            }
            self.gesture=Some(Gesture::Connect(id));
            return true;
        }
        if self.tool == Tool::Select && !shift
            && let Some(Selection::Cord(id)) = self.selection
            && let Some((a, b)) = self.endpoints(id)
        {
            if let Some(c) = self.board().cords.iter().find(|c| c.id == id)
                && !c.rope
                && (p - (a + b) / 2. - c.bend * (self.camera.zoom / self.ui_scale)).length() <= 9.
            {
                self.gesture = Some(Gesture::Adjust {
                    before: self.board().clone(),
                    id,
                    pin: false,
                    grab: Point::default(),
                });
                return true;
            }
            let on_end = self.pin_at(p).and_then(|pin| {
                self.board()
                    .cords
                    .iter()
                    .find(|c| c.id == id && (pin == c.from || pin == c.to))
                    .map(|c| pin == c.from)
            });
            if on_end.is_some() || (p - a).length() <= 9.0 || (p - b).length() <= 9.0 {
                self.gesture = Some(Gesture::Relink {
                    id,
                    from_end: on_end.unwrap_or((p - a).length() <= (p - b).length()),
                });
                return true;
            }
        }
        if let Some(id) = self.pin_at(p) {
            let Some(i) = self.board().dono_pino(id) else { return false };
            let dono = i.id;
            if self.tool == Tool::Select && i.loose() {
                self.pick_unit(id, shift);
                if !self.selected.contains(&id) || self.protected() {
                    return false;
                }
                if !shift {self.clique_pino=Some((id,p,false));}
                self.gesture = Some(Gesture::Move {
                    before: self.board().clone(),
                    start: self.world(p),
                });
                return true;
            }

            let combinar=shift && self.tool==Tool::Select;
            if !combinar {self.select_only(dono)}
            if matches!(self.tool, Tool::Pin | Tool::Select) {
                if self.board().image(dono).is_some_and(|i| i.locked) {
                    return false;
                }
                self.gesture = Some(Gesture::Adjust {
                    before: self.board().clone(),
                    id,
                    pin: true,
                    grab: self.world(p) - self.board().pin_position(id).unwrap(),
                });
                self.clique_pino=Some((id,p,combinar));
            } else {
                self.gesture = Some(Gesture::Connect(id));
            }
            return true;
        }
        if self.tool != Tool::Pin && let Some(id) = self.cord_at(p) {
            // A última corda ancora a barra. Shift alterna sem iniciar o arraste da curva.
            if shift && let Some(Selection::Cord(atual))=self.selection {
                if id==atual {
                    self.selection=self.cordas_extras.pop().map(Selection::Cord);
                } else if let Some(k)=self.cordas_extras.iter().position(|&i| i==id) {
                    self.cordas_extras.remove(k);
                } else {
                    self.cordas_extras.push(atual);
                    self.selection=Some(Selection::Cord(id));
                }
            } else {
                self.cordas_extras.clear();
                self.selection=Some(Selection::Cord(id));
            }
            self.selected.clear();
            return false;
        }
        if let Some(i) = self
            .board()
            .images
            .iter()
            .rev()
            .find(|i| {
                let (a, s) = self.image_bounds(i);
                self.vector_hit(i, p, a, s)
            })
            .cloned()
        {
            if self.tool == Tool::Pin {
                if i.locked || i.shape.is_some_and(|s| s.kind == crate::model::Kind::Line) {
                    return false;
                }
                let before = self.board().clone();
                if i.pin.is_some() {
                    // Clicar no corpo com P não arrasta nem desloca um pino anterior.
                    let pin = Pin { offset: i.pin_uv(self.world(p)), auto: false, ..self.settings.pin.clone().para_elemento(i.size) };
                    self.editor.board.adicionar_pino(i.id, pin);
                } else {
                    self.switch_pin(i.id);
                }
                self.elemento_pinos = Some(i.id);
                self.select_only(i.id);
                self.commit(before, Assets::new());
                return false;
            }
            self.pick_unit(i.id, shift);
            if !self.selected.contains(&i.id) || self.protected() {
                return false;
            }
            self.gesture = Some(Gesture::Move {
                before: self.board().clone(),
                start: self.world(p),
            });
            return true;
        }
        if self.tool == Tool::Pin {
            let before = self.board().clone();
            let center=self.world(p);
            let id = self.editor.board.add_pin(center);
            let i=self.editor.board.image_mut(id).unwrap();
            i.pin=Some(Pin {offset: Point::new(0.5,0.5), auto:false, ..self.settings.pin.clone()});
            i.size=Point::new(self.settings.pin.size,self.settings.pin.size);
            i.position=center-i.size/2.;
            self.select_only(id);
            self.commit(before, Assets::new());
            return false;
        }
        if !shift {
            self.selected.clear();
            self.selection = None;
        }
        self.gesture = Some(Gesture::Marquee {
            start: p,
            base: self.selected.clone(),
        });
        true
    }
    // P permite vários cliques no mesmo elemento. Um pino solto não inicia essa sequência.
    fn verificar_saida_do_elemento(&mut self, p: Point) {
        let Some(id) = self.elemento_pinos else { return };
        if self.tool != Tool::Pin {
            self.elemento_pinos = None;
        } else if self.gesture.is_none() && !self.board().dentro_do_elemento_fixado(id, self.world(p)) {
            self.elemento_pinos = None;
            self.tool = Tool::Select;
        }
    }
    // Atualiza o ponteiro e encaminha gestos ativos.
    pub fn move_cursor(&mut self, p: Point, free_resize: bool) {
        if self.ponteiro.arraste!=0 { self.cursor=p; self.mover_ponteiro(self.local_config(p));return; }
        // Evita disparar menus de contexto ao navegar com o botão direito.
        if let Some(origem)=self.direita && self.gesture.is_none() && (p-origem).length()>=4. {
            self.tween=None;
            self.gesture=Some(Gesture::Pan(origem));
        }
        self.verificar_saida_do_elemento(p);
        if let Some(id)=self.destino_corda {
            if self.tool!=Tool::Cord || self.gesture.is_some() {
                self.destino_corda=None;
            } else if self.pin_at(p)!=Some(id) {
                self.destino_corda=None;
                self.tool=Tool::Select;
            }
        }
        // Libera a escala temporária ao sair da linha de zoom.
        if self.menu && self.menu_scale.is_some() && self.opcao_em(p/self.menu_factor())!=Some(7) {
            self.menu_scale=None;
            self.rolar_menu(0.);
        }
        if self.numero.is_some(){self.cursor=p;self.ajustar_numero(p);return}
        self.edge_shift=free_resize;
        // Só os títulos das configurações dispensam o temporizador. A barra usa
        // alvos sem rótulo para disparar as próprias demonstrações animadas.
        self.tip.motion(self.settings.tips && !self.dragging() && (self.cloud_open()
            || self.hint_at(p).is_some_and(|(_, texto)| {
                !texto.is_empty() || !(self.menu || self.config_inicio())
            })));
        if let Some(q) = &mut self.picker {
            if q.drag==4 {q.hex_drag(&self.theme,p)} else {q.motion(p);}
            self.cursor = p;
            return;
        }
        if self.selecting() {
            self.cursor = p;
            self.extend_text(p);
            return;
        }
        if matches!(self.gesture, Some(Gesture::Crop { .. })) {
            self.cursor = p;
            self.crop_drag(p, free_resize);
            return;
        }
        self.drag(p, free_resize);
        if matches!(self.gesture, Some(Gesture::Resize { .. }))
            && groups::frame(self.board(), &self.selected).is_none()
        {
            let ids: Vec<_> = self.selected.iter().copied().collect();
            for id in ids {
                self.fit_text(id);
                // Após a recomposição do texto, fixa o canto oposto mesmo se a altura mudou.
                if self.selected.len() == 1
                    && let Some(Gesture::Resize {
                        before,
                        start,
                        anchor,
                    }) = &self.gesture
                {
                    let old = before.image(id).unwrap();
                    if old.angle() != 0. || old.text.is_some() {
                        let f = old.frame();
                        let d = *start - *anchor;
                        let i = self.editor.board.image_mut(id).unwrap();
                        let half = i.size / 2.;
                        i.position = f.project(*anchor)
                            + f.turn(Point::new(half.x.copysign(d.x), half.y.copysign(d.y)))
                            - half;
                    }
                }
            }
        }
        // O retângulo de seleção não desloca âncoras nem modifica as cordas.
        if self.gesture.is_some() && !matches!(self.gesture, Some(Gesture::Marquee { .. })) {
            self.editor.board.follow_corners();
            self.sync_ropes();
        }
    }
    // Aplica a posição atual ao gesto em curso.
    fn drag(&mut self, p: Point, free_resize: bool) {
        self.cursor = p;
        // Shift com clique preserva a seleção múltipla. O arraste ativa o encaixe.
        if let Some((id,inicio,combinar))=self.clique_pino {
            if (p-inicio).length()<3. {return}
            self.clique_pino=None;
            if combinar && let Some(i) = self.board().dono_pino(id) { self.select_only(i.id); }
        }
        let shift = free_resize;
        // Texto puro escala uniformemente. A nota conserva a caixa de dimensões livres.
        let note = self
            .selected
            .first()
            .filter(|_| self.selected.len() == 1)
            .and_then(|id| self.board().image(*id))
            .and_then(|i| i.text.as_ref())
            .map(|r| r.note);
        let free_resize = !shift && note.is_some_and(|n| n != 0);
        let world = self.world(p);
        if let Some(Gesture::Radius { before, id, frame, start }) = &self.gesture {
            let delta = frame.undo(p - *start);
            let initial = before.image(*id).unwrap().corner_radius;
            let size = frame.half.x.min(frame.half.y) * 2.;
            let radius = (initial + (delta.x + delta.y) / (2. * size)).clamp(0., 0.5);
            self.editor.board.image_mut(*id).unwrap().corner_radius = radius;
            return;
        }
        if self.drag_group(world, shift) {
            return;
        }
        if let Some(Gesture::Draw { points, .. }) = &mut self.gesture {
            if (*points.last().unwrap() - world).length() * (self.camera.zoom / self.ui_scale) >= 0.6 {
                points.push(world);
            }
            return;
        }
        if let Some(Gesture::Erase { last, .. }) = &mut self.gesture {
            let from = *last;
            *last = world;
            self.erase(from, world);
            return;
        }
        if let Some(Gesture::Rotate { before, id, start }) = &self.gesture {
            let original = before.image(*id).unwrap();
            let d = world - original.frame().center;
            if d.length() * (self.camera.zoom / self.ui_scale) >= 2. {
                let delta = (d.y.atan2(d.x) - start).to_degrees();
                let mut angle = original.angle() + delta;
                if shift {
                    angle = (angle / 15.).round() * 15.;
                }
                self.editor.board.image_mut(*id).unwrap().rotation =
                    if !shift && delta.abs() < 1e-10 {
                        original.angle()
                    } else {
                        (angle + 180.).rem_euclid(360.) - 180.
                    };
            }
            return;
        }
        if let Some(Gesture::Adjust { id, pin, grab, .. }) = self.gesture {
            if pin {
                let world = world - grab;
                if let Some(dono) = self.board().dono_pino(id).map(|i| i.id)
                    && let Some(i) = self.editor.board.image_mut(dono) {
                    let mut uv = i.pin_uv(world);
                    // Shift restringe a posição aos três níveis de cada eixo local.
                    if !i.loose(){
                        self.popup=if shift {1}else{0};
                        self.pin_context_id=Some(id);
                        if shift {uv=Point::new((uv.x*2.).round()/2.,(uv.y*2.).round()/2.)}
                    }
                    if i.loose() {
                        i.position = world - i.size / 2.;
                    } else if let Some((_,pin)) = i.pinos_mut().find(|(n,_)| *n == id) {
                        pin.auto = false;
                        pin.offset = uv;
                    }
                }
            } else if let Some((a, b)) = self.endpoints(id) {
                let bend = (p - (a + b) / 2.) / (self.camera.zoom / self.ui_scale);
                if let Some(c) = self.editor.board.cords.iter_mut().find(|c| c.id == id) {
                    c.bend = bend;
                }
            }
            return;
        }
        let logical_camera = self.logical_camera();
        match self.gesture.as_mut() {
            Some(Gesture::Vector {
                id, fixed, from, curve, ..
            }) => {
                if *curve {
                    let i = self.editor.board.image_mut(*id).unwrap();
                    let mid = i.position + i.size / 2.;
                    i.shape.as_mut().unwrap().bend = Some(world - mid);
                } else {
                    let snap = self.editor.board.nearest_edge(world, 12. * self.ui_scale / self.camera.zoom);
                    let i = self.editor.board.image_mut(*id).unwrap();
                    i.stretch(*fixed, snap.map_or(world, |s| s.0), *from, shift && snap.is_none());
                    let k = usize::from(!*from);
                    let shape = i.shape.as_mut().unwrap();
                    shape.links[k] = snap.map(|(_,id,n,_)| (id,n));
                    shape.edge_uv[k] = snap.map(|s| s.3);
                }
            }
            Some(Gesture::TextWidth { before, id, left }) => {
                let old = before.image(*id).unwrap();
                let i = self.editor.board.image_mut(*id).unwrap();
                let frame = old.frame();
                let world = frame.unproject(world);
                let right = old.position.x + old.size.x;
                if *left {
                    i.position.x = world.x.min(right - 18.);
                    i.size.x = right - i.position.x;
                } else {
                    i.size.x = (world.x - old.position.x).max(18.);
                }
                Arc::make_mut(i.text.as_mut().unwrap()).auto_size = 2;
                let id = *id;
                let left = *left;
                self.fit_text(id);
                let i = self.editor.board.image_mut(id).unwrap();
                let dx = if left {
                    frame.half.x - i.size.x / 2.
                } else {
                    i.size.x / 2. - frame.half.x
                };
                i.position = frame.center
                    + frame.turn(Point::new(dx, i.size.y / 2. - frame.half.y))
                    - i.size / 2.;
            }
            Some(Gesture::Pan(last)) => {
                self.camera.pan((p - *last) * self.ui_scale);
                *last = p;
            }
            Some(Gesture::Duplicate {
                before,
                start,
                pending,
                origins,
                ..
            }) => {
                let mut delta = world - *start;
                if pending.is_some() && delta.length() * (self.camera.zoom / self.ui_scale) < 3. {
                    return;
                }
                if let Some(fragment) = pending.take() {
                    let (ids, new) = fragment.append(&mut self.editor.board);
                    debug_assert!(new.is_empty());
                    self.selected = ids;
                    self.selection = self.selected.first().copied().map(Selection::Image);
                }
                // A proporção da caixa de texto ou nota não controla o eixo da cópia.
                if shift {
                    if delta.x.abs() >= delta.y.abs() {
                        delta.y = 0.;
                    } else {
                        delta.x = 0.;
                    }
                }
                for (i, &origin) in self.editor.board.images[before.images.len()..]
                    .iter_mut()
                    .zip(origins.iter())
                {
                    i.position = origin + delta;
                }
            }
            Some(Gesture::Move { before, start }) => {
                for (i, b) in self.editor.board.images.iter_mut().zip(&before.images) {
                    if self.selected.contains(&i.id) {
                        let delta = world - *start;
                        i.position = b.position + delta;
                        // Solta apenas vínculos externos à seleção, mantendo a curva original.
                        if let Some(mut shape) = b.shape {
                            if delta.length() > 1e-8 {
                                for k in 0..2 {
                                    if shape.links[k].is_some_and(|(id, _)| !self.selected.contains(&id)) {
                                        shape.links[k] = None;
                                        shape.edge_uv[k] = None;
                                    }
                                }
                            }
                            i.shape = Some(shape);
                            i.size = b.size;
                        }
                    }
                }
            }
            Some(Gesture::Resize {
                before,
                start,
                anchor,
            }) => {
                let d = *start - *anchor;
                // Os cantos inicial e oposto já estão no referencial sem giro.
                let local = if self.selected.len() == 1 {
                    before
                        .image(*self.selected.first().unwrap())
                        .map_or(world, |i| i.frame().unproject(world))
                } else {
                    world
                };
                let span = local - *anchor;
                let mut x = span.x / d.x;
                let mut y = span.y / d.y;
                if !free_resize {
                    x = (span.x * d.x + span.y * d.y) / (d.x * d.x + d.y * d.y);
                    y = x;
                }
                if free_resize {
                    x = x.max(2. / d.x.abs());
                    y = y.max(2. / d.y.abs());
                } else {
                    x = x.max(2. / d.x.abs().min(d.y.abs()));
                    y = x;
                }
                if x.is_finite() && y.is_finite() {
                    // A média geométrica mantém os pinos circulares na escala livre.
                    let escala=(x*y).sqrt();
                    if self.selected.len()>1 {
                        let pontas = before.pontas(&self.selected);
                        for (c,base) in self.editor.board.cords.iter_mut().zip(&before.cords) {
                            if pontas.contains(&c.from) && pontas.contains(&c.to) {
                                c.width=(base.width*escala).clamp(1.,80.);
                                c.bend=Point::new(base.bend.x*x,base.bend.y*y);
                            }
                        }
                    }
                    for (i, b) in self.editor.board.images.iter_mut().zip(&before.images) {
                        if self.selected.contains(&i.id) {
                            let v = b.position - *anchor;
                            i.position = *anchor + Point::new(x * v.x, y * v.y);
                            i.size = Point::new(x * b.size.x, y * b.size.y);
                            if let Some(f) = &mut i.shape {
                                f.bend = b.shape.unwrap().bend.map(|p| Point::new(p.x*x, p.y*y));
                            }
                            if let Some(source) = &b.text {
                                // Notas permitem proporções livres. A média geométrica acompanha os dois eixos sem distorcer as letras.
                                let scale = if source.note == 0 { x } else { (x * y).sqrt() };
                                let mut scaled = (**source).clone();
                                for run in &mut scaled.runs {
                                    run.style.size =
                                        (run.style.size as f64 * scale).round().clamp(1., 2048.)
                                            as u16;
                                }
                                i.text = Some(Arc::new(scaled));
                            }
                            if let Some(t) = &mut i.text
                                && t.auto_size != 0
                            {
                                Arc::make_mut(t).auto_size = 2;
                            }
                            if self.selected.len()>1 {
                                groups::escala_pino(i,b,escala);
                            } else if i.loose()
                                && let Some(pin) = &mut i.pin
                            {
                                pin.size = i.size.x.min(i.size.y).clamp(4., 256.);
                                let square = Point::new(pin.size, pin.size);
                                i.position = i.position + (i.size - square) / 2.;
                                i.size = square;
                            }
                        }
                    }
                }
            }
            Some(Gesture::Marquee { start, base }) => {
                let r = area(*start, p);
                let view = self.graphics.logical_size();
                self.selected = base.clone();
                if (p - *start).length() > 3. {
                    for i in &self.editor.board.images {
                        let f = i.moldura_selecao();
                        let frame = Frame { center: logical_camera.screen(f.center, view),
                            half: f.half * logical_camera.zoom, ..f };
                        if !i.locked
                            && frame.intersects(
                                Point::new(r.left as _, r.top as _),
                                Point::new(r.right as _, r.bottom as _),
                            )
                        {
                            self.selected.insert(i.id);
                        }
                    }
                }
                // A seleção por área inclui grupos inteiros, exceto os protegidos.
                let groups: BTreeSet<_> = self
                    .editor
                    .board
                    .images
                    .iter()
                    .filter(|i| i.group != 0 && self.selected.contains(&i.id))
                    .map(|i| i.group)
                    .collect();
                let locked: BTreeSet<_> = self
                    .editor
                    .board
                    .images
                    .iter()
                    .filter(|i| i.group != 0 && i.locked)
                    .map(|i| i.group)
                    .collect();
                for i in &self.editor.board.images {
                    if !base.contains(&i.id) && (i.locked || locked.contains(&i.group)) {
                        self.selected.remove(&i.id);
                    } else if groups.contains(&i.group) {
                        self.selected.insert(i.id);
                    }
                }
                if self.tool == Tool::Cord {
                    for i in &self.editor.board.images {
                        if i.shape.is_some() || i.locked {
                            self.selected.remove(&i.id);
                        }
                    }
                }
                self.selection = self.selected.first().copied().map(Selection::Image);
            }
            _ => {}
        }
    }
    // Ignora pequenos desvios do clique e evita caixas estreitas em zoom alto.
    fn arraste_texto(&self, inicio: Point, fim: Point) -> bool {
        let minimo=16_f64.max(48. * self.logical_camera().zoom);
        (fim.x-inicio.x).abs() >= minimo && (self.tool!=Tool::Note || (fim.y-inicio.y).abs()>=minimo)
    }
    // Confirma o gesto como ação do quadro.
    pub fn finish_gesture(&mut self, p: Point) {
        if self.ponteiro.arraste!=0 { self.salvar_ponteiro();return; }
        if let Some((id,_,combinar))=self.clique_pino.take(){
            self.gesture=None;
            if combinar {
                if let Some(i) = self.board().dono_pino(id) { self.pick_unit(i.id,true); }
            } else {
                // Só abre ao soltar, sem confundir um arraste com um clique.
                self.open_pins(p,false);
                self.pin_context_id=Some(id);
            }
            return
        }
        if let Some(a)=self.numero.take(){
            match a.campo {
                Medida::Fonte=>if !a.mudou {self.format_action(2)},
                Medida::Caneta(_)=>{},
                Medida::Painel if self.popup==2=>write_settings(&self.library.folder,&self.settings),
                _=>if a.mudou {self.commit(a.antes,Assets::new())}
            }
            return
        }
        if self.edge_time.take().is_some() {self.save_view()}
        if let Some(e) = &mut self.writing {
            e.selecting = false;
        }
        if let Some(q) = &mut self.picker {
            q.drag = 0;
        }
        self.cursor = p;
        // Em pixels lógicos, independentemente do zoom e do encaixe nas bordas.
        if let Some(Gesture::Vector { inicio, before, id, .. }) = &self.gesture
            && before.image(*id).is_none()
            && ((p - *inicio).length() < 16. || self.selected_line().is_some_and(|(_, a, b)| (b-a).length() < 16.))
        {
            self.cancel_gesture();
            return;
        }
        // Uma seta nova encerra a ferramenta. Editar pontas e traçar linhas não altera o modo.
        if self.tool==Tool::Arrow && let Some(Gesture::Vector{before,id,..})=&self.gesture && before.image(*id).is_none() {
            self.tool=Tool::Select;
        }
        match self.gesture.take() {
            Some(Gesture::Draw { points, ink, width }) => self.finish_pen(&points, ink, width),
            Some(Gesture::Erase { before, .. }) => self.commit(before, Assets::new()),
            Some(Gesture::TextBox(start)) => {
                let drag = self.arraste_texto(start, p);
                let pos = if drag {
                    Point::new(start.x.min(p.x), start.y.min(p.y))
                } else {
                    start
                };
                if self.tool==Tool::Note {
                    let delta=(p-start)/self.logical_camera().zoom;
                    if drag {self.nota_com_tamanho(pos,Point::new(delta.x.abs(),delta.y.abs()));}
                    else {self.create_note(pos);}
                    return;
                }
                self.create_text(pos, "", true);
                if drag {
                    let id = self.writing.as_ref().unwrap().id;
                    let i = self.editor.board.image_mut(id).unwrap();
                    i.size.x = ((p.x - start.x).abs() / (self.camera.zoom / self.ui_scale)).max(18.);
                    Arc::make_mut(i.text.as_mut().unwrap()).auto_size = 2;
                    self.fit_text(id);
                    self.persist(Assets::new());
                }
            }
            Some(Gesture::Adjust {pin:true,before,..}) => { self.popup=0;
                self.tool = Tool::Select;
                self.commit(before, Assets::new())
            }
            Some(Gesture::Pan(_)) => self.save_view(),
            Some(Gesture::Rotate { before, .. } | Gesture::Radius { before, .. }) =>
                self.commit(before, Assets::new()),
            // Não recompor a caixa de texto após aplicar a escala uniforme.
            Some(Gesture::Resize { before, .. })
                if groups::frame(&before, &self.selected).is_some() =>
            {
                self.commit(before, Assets::new())
            }
            Some(
                Gesture::Vector { before, .. }
                | Gesture::Adjust { before, .. }
                | Gesture::Duplicate { before, .. }
                | Gesture::Move { before, .. }
                | Gesture::Resize { before, .. }
                | Gesture::TextWidth { before, .. },
            ) => {
                if groups::frame(self.board(), &self.selected).is_none() {
                    // Somente caixas de texto automáticas precisam de recomposição.
                    let ids: Vec<_> = self.board().images.iter()
                        .filter(|i| i.text.as_ref().is_some_and(|t| t.auto_size != 0) && self.selected.contains(&i.id))
                        .map(|i| i.id).collect();
                    for id in ids {
                        self.fit_text(id);
                    }
                }
                self.commit(before, Assets::new())
            }
            Some(Gesture::Marquee { start, .. }) if self.tool == Tool::Cord => {
                // Uma caixa sobre pinos seleciona as âncoras, inclusive as do mesmo elemento.
                let caixa=area(start,p);
                self.pinos_area=self.board().ancoras().filter_map(|(id,i,pin,ponta)| {
                    if i.locked {return None}
                    let centro=self.screen(ponta+pin.neck_offset());
                    (inside(centro,caixa)||inside(self.screen(ponta),caixa)).then_some(id)
                }).collect();
                if !self.pinos_area.is_empty() {
                    self.selected=self.pinos_area.iter().filter_map(|id|self.board().dono_pino(*id).map(|i|i.id)).collect();
                    self.selection=self.selected.first().copied().map(Selection::Image);
                }
                self.origem_corda=self.pinos_area.first().or(self.selected.first()).copied();
            }
            Some(Gesture::Connect(id)) => self.concluir_corda(id,p),
            Some(Gesture::Relink { id, from_end }) => {
                if let Some(target) = self.destino_com_pino(p) {
                    let before = self.board().clone();
                    if self.editor.board.religar_selecao(id, from_end, &self.cordas_extras, target) {
                        self.commit(before, Assets::new());
                    }
                }
            }
            Some(Gesture::Crop { .. } | Gesture::Marquee { .. }) | None => {}
        }
    }
    // Restaura o estado anterior ao gesto interrompido.
    pub fn cancel_gesture(&mut self) {
        if self.ponteiro.arraste!=0 { self.salvar_ponteiro();return; }
        self.direita=None;
        self.clique_pino=None;
        if let Some(a)=self.numero.take(){
            match a.campo {
                Medida::Caneta(k)=>self.pens[k].1=a.inicial,
                Medida::Painel if self.popup==2=>self.settings.pin.size=a.inicial,
                Medida::Fonte=>{},
                _=>self.editor.board=a.antes
            }
        }
        if matches!(self.gesture,Some(Gesture::Adjust{pin:true,..})){self.popup=0}
        if self.edge_time.take().is_some() {self.save_view()}
        if let Some(e) = &mut self.writing {
            e.selecting = false;
        }
        if let Some(q) = &mut self.picker {
            q.drag = 0;
        }
        if matches!(self.gesture,Some(Gesture::Adjust{pin:true,..})) {self.tool=Tool::Select}
        match self.gesture.take() {
            Some(Gesture::Crop { start, .. }) => {
                if let Some(s) = &mut self.cropper {
                    s.area = start;
                }
            }
            Some(Gesture::Erase { before, .. }) => {
                self.editor.board = before;
                self.sync_ropes();
            }
            Some(Gesture::Vector { before, id, .. }) => {
                self.editor.board = before;
                if self.board().image(id).is_none() {
                    self.selected.clear();
                    self.selection = None;
                }
                self.sync_ropes();
            }
            Some(Gesture::Duplicate { before, source, .. }) => {
                self.editor.board = before;
                self.select_group(source);
                self.sync_ropes();
            }
            Some(
                Gesture::Adjust { before, .. }
                | Gesture::Move { before, .. }
                | Gesture::Rotate { before, .. }
                | Gesture::Resize { before, .. }
                | Gesture::TextWidth { before, .. },
            ) => {
                self.editor.board = before;
                self.sync_ropes()
            }
            Some(Gesture::Pan(_)) => self.save_view(),
            _ => {}
        }
    }
    // Retira o destaque quando o cursor sai da janela.
    pub fn leave_cursor(&mut self) {
        if !self.ajuda_aberta(){ self.exemplo=None; }
        self.tip.motion(false);
        if self.gesture.is_none() {
            self.cursor = Point::new(-100000.0, -100000.0);
            self.verificar_saida_do_elemento(self.cursor);
        }
    }
    // Inicia o zoom animado no ponto escolhido.
    pub fn zoom(&mut self, delta: f64, p: Point) {
        if self.gesture.is_none() {
            let current = self.tween.as_ref().map_or(self.camera.zoom, |z| z.to);
            self.tween = Some(Zoom {
                centers: None,
                from: self.camera.zoom,
                to: (current * delta).clamp(0.01, 4.),
                at: p,
                time: Instant::now(),
            });
        }
    }
    // Adiciona imagens decodificadas em uma ação.
    pub fn import(&mut self, images: Vec<(Vec<u8>, crate::media::Pixels)>, p: Point) {
        self.cancel_gesture();
        let before = self.board().clone();
        let mut new = Assets::new();
        let view = self.view();
        let p = if hit(p, 0.0, 0.0, view.x, view.y) {
            p
        } else {
            view / 2.0
        };
        let mut position = self.world(p);
        let mut errors = Vec::new();
        for (bytes, pix) in images {
            let original = pix.original;
            match self.graphics.upload(&pix) {
                Ok(bitmap) => {
                    let factor = (640.0 / original.x.max(original.y)).min(1.0);
                    let size = original * factor;
                    let id = self.editor.board.add_image(position, size);
                    let asset = Arc::new(bytes);
                    self.assets.insert(id, asset.clone());
                    new.insert(id, asset);
                    self.bitmaps.insert(id, bitmap);
                    self.select_only(id);
                    position = position + Point::new(24.0, 24.0);
                }
                Err(e) => errors.push(format!("{e:#}")),
            }
        }
        // Só volta à seleção quando uma imagem entrou no quadro.
        if !new.is_empty() { self.tool_key(86); }
        self.commit(before, new);
        if !errors.is_empty() {
            self.error("Algumas imagens não puderam ser abertas.");
        }
    }
    // Restaura o estado anterior da edição.
    pub fn undo(&mut self) {
        self.popup = 0;
        self.cancel_gesture();
        if self.editor.undo() {
            self.selection = None;
            self.selected.clear();
            self.check_fonts();
            self.save_view();
        }
    }
    // Reaplica a última ação desfeita.
    pub fn redo(&mut self) {
        self.popup = 0;
        self.cancel_gesture();
        if self.editor.redo() {
            self.selection = None;
            self.selected.clear();
            self.check_fonts();
            self.save_view();
        }
    }
    // Delete no painel de um pino remove só esse pino. Recortar continua
    // atuando sobre os elementos que foram copiados, inclusive seus pinos.
    pub fn excluir_com_foco(&mut self) {
        if let Some(id) = self.pino_individual()
            && let Some(i) = self.board().dono_pino(id)
            && !i.loose()
        {
            if self.protected() { return; }
            let antes = self.board().clone();
            self.popup = 0;
            self.pin_context_id = None;
            if self.editor.board.remover_pino(id) { self.commit(antes, Assets::new()); }
            return;
        }
        self.delete();
    }
    // Exclui a seleção como uma ação reversível.
    pub fn delete(&mut self) {
        if self.protected() {
            return;
        }
        self.popup=0;
        self.finish_edit();
        self.cancel_gesture();
        let before = self.board().clone();
        match self.selection.take() {
            Some(Selection::Image(_)) => {
                for id in std::mem::take(&mut self.selected) {
                    self.editor.board.delete_image(id);
                }
            }
            Some(Selection::Cord(id)) => {
                self.editor.board.delete_cord(id);
                for outro in self.cordas_extras.drain(..) {self.editor.board.delete_cord(outro);}
            }
            None => {}
        }
        self.commit(before, Assets::new());
        self.check_fonts();
    }
    // Cancela a interação e volta à seleção.
    pub fn escape(&mut self) {
        self.elemento_pinos=None;
        self.origem_corda=None; self.pinos_area.clear();
        self.destino_corda=None;
        self.finish_edit();
        self.tool = Tool::Select;
        self.popup = 0;
        self.menu = false;
        self.cord_menu = false;
        self.cancel_gesture();
        self.selection = None;
        self.selected.clear();
    }
    // Centro e escala interpolam juntos sem alterar a ferramenta ativa.
    pub fn navigation(&mut self, k: u32) {
        if self.home() || (self.editing() && k!=50) || self.dragging() {
            return;
        }
        if k == 9 {
            self.focus = !self.focus;
            self.menu = false;
            self.cord_menu = false;
            return;
        }
        let mut target = self.camera;
        match k {
            // Preserva a escala se o conteúdo inteiro já couber.
            48 => {
                if let Some(goal) = fit_board(self.board(), None, None, self.view(), self.focus) {
                    target.center = goal.center;
                    target.zoom = target.zoom.min(goal.zoom * self.ui_scale);
                } else {
                    target.recenter();
                }
            }
            49 => target.zoom = 1.,
            50 | 51 => {
                let ids = if k == 50 { Some(&self.selected) } else { None };
                let Some(goal) =
                    fit_board(self.board(), ids, self.selection, self.view(), self.focus)
                else {
                    return;
                };
                target = goal;
                target.zoom = (target.zoom * self.ui_scale).clamp(0.01, 4.);
            }
            _ => return,
        }
        self.tween = Some(Zoom {
            from: self.camera.zoom,
            to: target.zoom,
            at: self.view() / 2.,
            centers: Some((self.camera.center, target.center)),
            time: Instant::now(),
        });
    }
    pub fn recentre(&mut self) {
        self.navigation(48);
    }
}

// Escolhe um nome de arquivo livre.
pub fn path_for_new(folder: &Path) -> PathBuf {
    for number in 1.. {
        let name = if number == 1 {
            "Quadro.nexo".into()
        } else {
            format!("Quadro {number}.nexo")
        };
        let path = folder.join(name);
        if !path.exists() {
            return path;
        }
    }
    unreachable!()
}
#[path = "aplicacao_biblioteca.rs"]
mod library;
#[path = "../quadro/quadro_renderizacao.rs"]
mod render;
use library::*;
#[path = "../conexoes/nexo_conexoes.rs"]
mod connections;
#[path = "../conexoes/corda_textura.rs"]
mod fibers;
#[path = "../texto/texto_formatacao.rs"]
mod format_bar;
#[path = "../conexoes/corda_transparencia.rs"]
mod hover;
#[path = "../interface/interface_cores.rs"]
mod picker;
#[path = "../texto/texto_renderizacao.rs"]
mod typeset;
#[cfg(test)]
#[path = "../../../testes/testes_janela.rs"]
mod window_tests;
#[path = "../texto/texto_edicao.rs"]
mod writing;

#[path = "../texto/texto_notas.rs"]
mod notes;

#[path = "../quadro/quadro_linhas.rs"]
mod lines;
#[path = "../quadro/quadro_grupos.rs"]
mod groups;

// Inclui a arte inteira do pino e as curvas internas, reservando margem para as barras.
fn fit_board(
    b: &Board,
    ids: Option<&BTreeSet<Id>>,
    selection: Option<Selection>,
    view: Point,
    focus: bool,
) -> Option<Camera> {
    let (lo, hi) = content_bounds(b, ids, selection)?;
    let margin = if focus { 32. } else { 92. };
    let span = hi - lo;
    let z = ((view.x - 2. * margin) / span.x.max(0.001))
        .min((view.y - 2. * margin) / span.y.max(0.001));
    Some(Camera {
        center: (lo + hi) / 2.,
        zoom: z.clamp(0.01, 4.),
    })
}
// Limites em unidades de mundo compartilhados pela câmera e pelo PNG.
fn content_bounds(
    b: &Board,
    ids: Option<&BTreeSet<Id>>,
    selection: Option<Selection>,
) -> Option<(Point, Point)> {
    let mut lo = Point::new(f64::INFINITY, f64::INFINITY);
    let mut hi = Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
    let mut include = |p: Point| {
        lo.x = lo.x.min(p.x);
        lo.y = lo.y.min(p.y);
        hi.x = hi.x.max(p.x);
        hi.y = hi.y.max(p.y);
    };
    for i in &b.images {
        if ids.is_some_and(|set| !set.contains(&i.id)) {
            continue;
        }
        let (p, s) = i.frame().bounds();
        if let Some(shape) = i.shape && let Some(bend) = shape.bend {
            let (a,b) = shape.ends(i.position, i.size);
            let d = shape.width as f64;
            let margin = if shape.heads > 0 { 4. * d + 5. } else { d/2. };
            let pad = Point::new(margin,margin);
            for point in connections::curve(a,b,bend) {
                include(point-pad);
                include(point+pad);
            }
        }
        // Inclui as asas das pontas na área útil, mesmo em setas grossas.
        if let Some(f) = i.shape
            && f.heads > 0
        {
            let (a, b) = f.ends(i.position, i.size);
            let len = (b - a).length();
            if len > 0. {
                let u = (b - a) / len;
                let h = (f.width as f64 * 4. + 5.).min(len * 0.42);
                let wing = Point::new(u.y, -u.x) * (h * 0.42);
                for back in [b - u * h, a + u * h].into_iter().take(f.heads as usize) {
                    include(back + wing);
                    include(back - wing);
                }
            }
        }
        let pad = i.shape.map_or(0., |f| f.width as f64 / 2.);
        include(p - Point::new(pad, pad));
        include(p + s + Point::new(pad, pad));
        for (id, pin) in i.pinos() {
            let scale = pin.size / Pin::WIDTH;
            let origin = b.ancora_pino(i, id, pin) - Pin::TIP * scale;
            include(origin);
            include(origin + Point::new(Pin::WIDTH, Pin::HEIGHT) * scale);
        }
    }
    let pontas = ids.map(|s| b.pontas(s));
    for c in &b.cords {
        if pontas.as_ref().is_some_and(|set| !(set.contains(&c.from) && set.contains(&c.to)))
            && selection != Some(Selection::Cord(c.id))
        {
            continue;
        }
        let a = b.no_pino(c.from)?;
        let end = b.no_pino(c.to)?;
        let points = if c.rope {
            crate::rope::rest(a, end, 20)
        } else {
            connections::curve(a, end, c.bend)
        };
        let pad = Point::new(c.width, c.width) / 2.;
        for q in points {
            include(q - pad);
            include(q + pad);
        }
    }
    if !lo.x.is_finite() {
        return None;
    }
    Some((lo, hi))
}
#[test]
// Os cantos e a cabeça do pino devem permanecer na área útil após o giro.
fn enquadrar06() {
    let mut b = Board::default();
    let v = Point::new(920., 580.);
    assert!(fit_board(&b, None, None, v, false).is_none());
    let id = b.add_image(Point::new(-550., 210.), Point::new(320., 180.));
    b.toggle_pin(id);
    let i = b.image_mut(id).unwrap();
    i.rotation = 37.;
    i.pin.as_mut().unwrap().size = 220.;
    let f = i.frame();
    let c = fit_board(&b, None, None, v, false).unwrap();
    let pin = b.pin_position(id).unwrap() - Pin::TIP * (220. / Pin::WIDTH);
    for q in [
        pin,
        pin + Point::new(220., 206.),
        f.center + f.turn(f.half),
        f.center - f.turn(f.half),
    ] {
        let p = c.screen(q, v);
        assert!(hit(p, 91., 91., 738., 398.));
    }
    assert!(fit_board(&b, Some(&BTreeSet::new()), None, v, false).is_none());
}
// Grupos planos usam identificadores do próprio quadro e não criam elementos ou pinos.
impl App {
    fn protected(&self) -> bool {
        // Consulta a seleção apenas para elementos bloqueados, sem uma busca por ID a cada item.
        !self.selected.is_empty() && self.board().images.iter()
            .any(|i| i.locked && self.selected.contains(&i.id))
    }
    // Um grupo parcial ou bloqueado não admite transformações coletivas.
    fn frozen_size(&self) -> bool {
        self.protected()
            || self.selected.len() > 1
                && groups::frame(self.board(), &self.selected).is_none()
                && self.board().images.iter()
                    .any(|i| i.group != 0 && self.selected.contains(&i.id))
    }
    // Clique comum seleciona a unidade. O gesto interno usa a seleção explícita.
    fn pick_unit(&mut self, id: Id, shift: bool) {
        // Shift alterna a unidade inteira e nunca inicia um arraste dos demais ao removê-la.
        if shift && self.selected.contains(&id) {
            let grupo=self.editor.board.image(id).unwrap().group;
            for i in &self.editor.board.images {
                if i.id==id || (grupo!=0 && i.group==grupo) {self.selected.remove(&i.id);}
            }
            self.selection=self.selected.first().copied().map(Selection::Image);
            return;
        }
        if !shift && !self.selected.contains(&id) {
            self.selected.clear();
        }
        self.selected.insert(id);
        let group = self.editor.board.image(id).unwrap().group;
        if group != 0 {
            self.selected.extend(
                self.editor
                    .board
                    .images
                    .iter()
                    .filter(|i| i.group == group)
                    .map(|i| i.id),
            );
        }
        self.selection = Some(Selection::Image(id));
    }
    // A grade visual e o teclado usam exatamente a mesma escala mundial.
    fn passo_grade(&self)->f64 {
        let z=self.logical_camera().zoom;
        let mut passo=28.;
        while passo*z<16. {passo*=2.;}
        while passo*z>42. {passo*=0.5;}
        passo*if self.settings.linhas {1.75} else {1.}
    }
    pub fn navegar_seta(&mut self,key:u32,shift:bool) {
        if self.home() || self.modal() || self.busy() || self.editing() || self.dragging()
            || self.menu || self.picker.is_some() || self.cropping() || self.popup!=0 {return;}
        let dir=match key {37=>Point::new(-1.,0.),38=>Point::new(0.,-1.),
            39=>Point::new(1.,0.),40=>Point::new(0.,1.),_=>return};
        self.tween=None;
        if self.selected.is_empty() {
            self.camera.center=self.camera.center+dir*(if shift {192.} else {48.}/self.logical_camera().zoom);
            self.save_view();
            return;
        }
        if self.protected() {return;}
        // Encaixa a borda inicial e desloca o conjunto sem alterar suas distâncias.
        let Some(b)=self.bounds() else {return;};
        let p=self.world(Point::new(b.left as _,b.top as _));
        let passo=self.passo_grade();
        let coord=if dir.x==0. {p.y}else{p.x};
        let sinal=dir.x+dir.y;
        let proximo=(coord*sinal/passo+1e-5).floor()+1.;
        let delta=dir*(proximo*passo-coord*sinal);
        let antes=self.board().clone();
        self.gesture=Some(Gesture::Move{before:antes,start:self.world(self.cursor)-delta});
        self.drag(self.cursor,false);
        self.finish_gesture(self.cursor);
    }
    // A ordenação estável conserva os empates e mantém pinos e cordas no passe superior.
    pub fn layer_step(&mut self, up: bool) {
        if self.home() || self.editing() || self.dragging() || self.selected.is_empty()
            || self.protected() || self.picker.is_some() || self.cropping() {return;}
        let before=self.board().clone();
        let images=&mut self.editor.board.images;
        let mut mudou=false;
        for i in images.iter_mut().filter(|i|self.selected.contains(&i.id)) {
            let nova=if up {(i.camada+1).min(5)} else {(i.camada-1).max(1)};
            mudou|=nova!=i.camada;
            i.camada=nova;
        }
        if mudou {
            images.sort_by_key(|i|(i.camada,self.selected.contains(&i.id)==up));
            self.commit(before,Assets::new());
        }
    }
    // Cada comando produz um único registro no histórico.
    pub fn organize(&mut self, key: u32, shift: bool) {
        if self.home() || self.editing() || self.dragging() || self.selected.is_empty() {
            return;
        }
        let before = self.board().clone();
        if key == 76 {
            let lock = !self.protected();
            for i in &mut self.editor.board.images {
                if self.selected.contains(&i.id) {
                    i.locked = lock;
                }
            }
        } else {
            if self.protected() {
                return;
            }
            if shift {
                let groups: BTreeSet<_> = before
                    .images
                    .iter()
                    .filter(|i| self.selected.contains(&i.id) && i.group != 0)
                    .map(|i| i.group)
                    .collect();
                if before
                    .images
                    .iter()
                    .any(|i| i.locked && groups.contains(&i.group))
                {
                    return;
                }
                for i in &mut self.editor.board.images {
                    if groups.contains(&i.group) {
                        (i.group, i.group_angle) = i.inner.pop().unwrap_or_default();
                        self.selected.insert(i.id);
                    }
                }
            } else {
                if self.selected.len() < 2 {
                    return;
                }
                // Guardar apenas subgrupos inteiros. Reagrupar o mesmo conjunto é neutro.
                let intact: BTreeSet<_> = before
                    .images
                    .iter()
                    .filter(|i| i.group != 0 && self.selected.contains(&i.id))
                    .map(|i| i.group)
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .filter(|g| {
                        before
                            .images
                            .iter()
                            .filter(|i| i.group == *g)
                            .all(|i| self.selected.contains(&i.id))
                    })
                    .collect();
                if intact.len() == 1
                    && before
                        .images
                        .iter()
                        .filter(|i| self.selected.contains(&i.id))
                        .all(|i| intact.contains(&i.group))
                {
                    return;
                }
                let g = self.editor.board.allocate();
                for i in &mut self.editor.board.images {
                    if self.selected.contains(&i.id) {
                        if intact.contains(&i.group) {
                            i.inner.push((i.group, i.group_angle));
                        } else {
                            i.inner.clear();
                        }
                        i.group_angle = 0.;
                        i.group = g;
                    }
                }
                self.editor.board.clean_groups();
            }
        }
        self.popup = 0;
        self.commit(before, Assets::new());
    }
    // Cadeado adjacente ao painel de Nexo, ou centralizado na seleção coletiva.
    fn unlock_box(&self) -> Option<BoxF> {
        if self.gesture.is_some() || !self.protected() {
            return None;
        }
        let r = self.bounds()?;
        let v = self.view();
        let x = if let Some((b, ..)) = self.bar() {
            if b.right + 48. < v.x as f32 {
                b.right + 5.
            } else {
                b.left - 45.
            }
        } else {
            (r.left + r.right) / 2. - 20.
        };
        Some(rect(
            x.clamp(4., (v.x as f32 - 44.).max(4.)),
            (r.bottom + 14.).clamp(70., (v.y as f32 - 106.).max(70.)),
            40.,
            40.,
        ))
    }
}

#[test]
fn zoom_interface_limite() -> Result<()> {
    // Repete o clique no mesmo pixel depois que o menu mudou de tamanho.
    crate::media::spawn(|| {
        let dir = tempfile::tempdir_in("target")?;
        let g = Graphics::new(Default::default(), 1920, 1080)?;
        let mut app = App::renderer(g, dir.path().to_owned(), true)?;
        app.menu = true;
        app.settings.categorias=[true;3];
        app.settings.ui_percent = 140;
        app.apply_ui_zoom();
        app.graphics.icon(12.,12.,7,0xffffff);
        let cached = app.graphics.chalk_cache.borrow().len();
        let plus = Point::new(365., app.settings_rect().top as f64 + 204.);
        let pixel = plus * app.ui_scale;
        assert!(app.controls(plus));
        assert_eq!(app.settings.ui_percent, 150);
        assert!(app.controls(pixel / app.ui_scale));
        assert_eq!(app.settings.ui_percent, 150);
        assert_eq!(read_settings(dir.path()).ui_percent, 150);
        let y = app.settings_rect().top as f64 + 204.;
        assert!(app.controls(Point::new(365., y) * app.menu_factor()));
        assert_eq!(app.settings.ui_percent, 150);
        assert!(app.controls(Point::new(326., y) * app.menu_factor()));
        assert_eq!(app.settings.ui_percent, 100);
        let minus = Point::new(287., y) * 1.4;
        for expected in [90, 80, 80] {
            assert!(app.controls(minus / app.ui_scale));
            assert_eq!(app.settings.ui_percent, expected);
            app.graphics.icon(12.,12.,7,0xffffff);
            assert_eq!(app.graphics.chalk_cache.borrow().len(),cached);
        }
        Ok(())
    }).recv()?
}
