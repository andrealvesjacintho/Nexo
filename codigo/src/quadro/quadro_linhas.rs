//! Ferramentas vetoriais independentes de cordas. O quadro guarda a caixa e o estilo.
use super::*;
use crate::model::{Ink, Kind, Shape};
use windows::Win32::Graphics::Direct2D::{Common::*, *};
use windows_numerics::Vector2;
// A ponta deve apontar a partir do corte real, mesmo se a curva voltar sobre si.
fn encontro(path: &[Point], mut distancia: f64) -> Point {
    for par in path.windows(2) {
        let delta = par[1] - par[0];
        let trecho = delta.length();
        if trecho > 0. && distancia <= trecho {
            return par[0] + delta * (distancia / trecho);
        }
        distancia -= trecho;
    }
    path[path.len()-1]
}

// Converte coordenadas do quadro para Direct2D.
fn vec2(p: Point) -> Vector2 {
    Vector2 {
        X: p.x as _,
        Y: p.y as _,
    }
}
// Constrói e fecha o contorno antes de aplicar os dois canais de cor.
fn polygon(
    g: &Graphics,
    points: &[Point],
    fill: D2D1_COLOR_F,
    stroke: D2D1_COLOR_F,
    width: f32,
) -> windows::core::Result<()> {
    unsafe {
        let path = g.context.GetFactory()?.CreatePathGeometry()?;
        let sink = path.Open()?;
        sink.BeginFigure(vec2(points[0]), D2D1_FIGURE_BEGIN_FILLED);
        for &p in &points[1..] {
            sink.AddLine(vec2(p));
        }
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
        g.brush.SetColor(&fill);
        g.context.FillGeometry(&path, &g.brush, None);
        if width > 0. {
            g.brush.SetColor(&stroke);
            g.context.DrawGeometry(&path, &g.brush, width, None);
        }
    }
    Ok(())
}
// Ponta preenchida, com ombros suaves e encaixe central para a haste.
// O mesmo perfil é usado na ferramenta, na amostra e no quadro.
pub(super) fn flecha(g: &Graphics, ponta: Point, eixo: Point, tamanho: f64, cor: D2D1_COLOR_F) {
    let lateral = Point::new(eixo.y, -eixo.x);
    let ponto = |x: f64, y: f64| ponta - eixo * (x*tamanho) + lateral * (y*tamanho);
    let perfil = [
        ponto(0.,0.), ponto(0.025,0.047), ponto(0.92,0.345),
        ponto(0.975,0.345), ponto(1.,0.31), ponto(0.99,0.265),
        ponto(0.80,0.), ponto(0.99,-0.265), ponto(1.,-0.31),
        ponto(0.975,-0.345), ponto(0.92,-0.345), ponto(0.025,-0.047),
    ];
    let _ = polygon(g, &perfil, cor, cor, 0.);
}

impl App {
    // Inicia criação reversível. O gesto conserva a versão anterior até soltar.
    pub(super) fn start_vector(&mut self, p: Point) {
        let world = self.world(p);
        let snap = self.board().nearest_edge(world, 12. / self.logical_camera().zoom);
        let fixed = snap.map_or(world, |s| s.0);
        let before = self.board().clone();
        let id = self.editor.board.add_image(fixed, Point::new(2., 2.));
        let i = self.editor.board.image_mut(id).unwrap();
        i.asset = 0;
        i.shape = Some(Shape::new(Kind::Line, self.tool == Tool::Arrow));
        let shape = i.shape.as_mut().unwrap();
        shape.stroke = self.settings.vector_colors[usize::from(self.tool == Tool::Arrow)];
        shape.links[0] = snap.map(|(_,id,n,_)| (id,n));
        shape.edge_uv[0] = snap.map(|s| s.3);
        self.select_only(id);
        self.gesture = Some(Gesture::Vector {
            inicio: p,
            before,
            id,
            fixed,
            from: false,
            curve: false,
        });
    }
    // A cor de criação fica ao lado da ferramenta que está ativa.
    pub(super) fn vector_color_box(&self) -> Option<(BoxF, usize)> {
        if self.focus || self.menu || !matches!(self.tool, Tool::Line | Tool::Arrow) {
            return None;
        }
        let k = usize::from(self.tool == Tool::Arrow);
        let row = 6. + k as f32;
        Some((rect(80., self.sidebar() + 2. + self.step_tool() * row, 44., 40.), k))
    }
    pub(super) fn draw_vector_color(&self) {
        if let Some((b, k)) = self.vector_color_box() {
            let g = &self.graphics;
            g.panel(b, self.settings.grain);
            let ink = self.vector_tool_preview(k).unwrap_or(self.settings.vector_colors[k]);
            g.dot(b.left + 22., b.top + 20., 10., 0x858585);
            g.dot(b.left + 22., b.top + 20., 9., ink.rgb);
        }
    }
    pub(super) fn vector_color_click(&mut self, p: Point) -> bool {
        if let Some((b, k)) = self.vector_color_box() && inside(p, b) {
            self.open_picker(b, self.settings.vector_colors[k], picker::Target::VectorTool(k));
            return true;
        }
        false
    }
    // Obtém as duas alças de uma linha selecionada, em tela.
    pub(super) fn selected_line(&self) -> Option<(Id, Point, Point)> {
        let Selection::Image(id) = self.selection? else {
            return None;
        };
        if self.selected.len() != 1 {
            return None;
        }
        let i = self.board().image(id)?;
        let f = i.shape?;
        if i.locked || f.kind != Kind::Line {
            return None;
        }
        let (p, s) = self.image_bounds(i);
        let (a, b) = f.ends(p, s);
        Some((id, a, b))
    }
    pub(super) fn line_middle(&self, id: Id, a: Point, b: Point) -> Point {
        let bend = self.board().image(id).and_then(|i| i.shape?.bend).unwrap_or_default();
        (a+b)/2. + bend * self.logical_camera().zoom
    }
    // Arrasta somente uma ponta preservando o sentido da seta.
    pub(super) fn start_endpoint(&mut self, p: Point) -> bool {
        let Some((id, a, b)) = self.selected_line() else {
            return false;
        };
        let from = (p - a).length() <= (p - b).length();
        let end = (p - if from { a } else { b }).length() <= 8.;
        let middle = self.line_middle(id, a, b);
        if (!end && (p - middle).length() > 8.) || self.pin_at(p).is_some() {
            return false;
        }
        self.gesture = Some(Gesture::Vector {
            inicio: p,
            before: self.board().clone(),
            id,
            fixed: self.world(if from { b } else { a }),
            from,
            curve: !end,
        });
        true
    }
    // A caixa vazia de uma diagonal ou de um polígono não intercepta itens ao fundo.
    pub(super) fn vector_hit(&self, i: &Image, q: Point, p: Point, s: Point) -> bool {
        if let Some(d) = &i.drawing {
            return d.touches(i, self.world(q), 5. / (self.camera.zoom / self.ui_scale));
        }
        let Some(f) = i.shape else {
            let frame = Frame::new(p, s, i.angle());
            if i.corner_radius <= 0. {
                return frame.inset(q) >= -1e-8;
            }
            let d = frame.undo(q - frame.center);
            let radius = i.corner_radius.clamp(0., 0.5) * s.x.min(s.y);
            let x = (d.x.abs() - frame.half.x + radius).max(0.);
            let y = (d.y.abs() - frame.half.y + radius).max(0.);
            return x.hypot(y) <= radius;

        };
        let tol = 4. + f.width as f64 * (self.camera.zoom / self.ui_scale) / 2.;
        let (a, b) = f.ends(p, s);
        if let Some(bend) = f.bend {
            return connections::curve(a,b,bend * self.logical_camera().zoom).windows(2)
                .any(|pair| segment_distance(q,pair[0],pair[1]) <= tol);
        }
        segment_distance(q, a, b) <= tol
    }
    // Desenha a figura na ordem do quadro, antes dos pinos e das conexões.
    pub(super) fn draw_vector(&self, f: Shape, p: Point, s: Point, opacity: f32, z: f64) {
        let g = &self.graphics;

        let tint = |ink: Ink| {
            let mut c = rgb(ink.rgb);
            c.a = ink.alpha * opacity;
            c
        };

        let edge = tint(f.stroke);
        let w = (f.width * z as f32).max(0.8);
        {
            let (a, b) = f.ends(p, s);
            let len = (b - a).length();
            if len < 0.001 {
                return;
            }
            // A tangente da curva orienta cada ponta. O tracejado mantém a fase entre segmentos.
            let line = [a,b];
            let points = f.bend.map(|d| connections::curve(a,b,d*z));
            let path = points.as_deref().unwrap_or(&line);
            let total: f64 = path.windows(2).map(|p| (p[1]-p[0]).length()).sum();
            let head = (w as f64 * 4. + 5. * z).min(total * 0.42);
            let cap = |tip: Point, neighbor: Point| {
                let mut d = tip - neighbor;
                // No retorno exato, usa a direção entre os extremos.
                if d.length() < 1e-8 { d = if tip == b { b - a } else { a - b }; }
                let dir = d / d.length().max(1e-9);
                flecha(g, tip, dir, head, edge);
            };

            let first = if f.heads == 2 {head * 0.76} else {0.};
            let last = total - if f.heads > 0 {head * 0.76} else {0.};
            if f.heads > 0 { cap(b, encontro(path, last)); }
            if f.heads == 2 { cap(a, encontro(path, first)); }
            if path.len() == 2 && !f.dashed {
                let dir = (b - a) / len;
                g.line(a + dir * first, a + dir * last, edge, w);
                return;
            }
            let _ = (|| -> windows::core::Result<()> {
                let mut offset = 0.;
                let mut visible = Vec::with_capacity(path.len());
                for pair in path.windows(2) {
                    let d = pair[1] - pair[0];
                    let length = d.length();
                    let lo = (first - offset).max(0.);
                    let hi = (last - offset).min(length);
                    offset += length;
                    if hi > lo {
                        if visible.is_empty() {
                            visible.push(vec2(pair[0] + d * (lo / length)));
                        }
                        visible.push(vec2(pair[0] + d * (hi / length)));
                    }
                }
                if let Some((start, rest)) = visible.split_first() {
                    unsafe {
                        let factory = g.context.GetFactory()?;
                        let geometry = factory.CreatePathGeometry()?;
                        let sink = geometry.Open()?;
                        sink.BeginFigure(*start, D2D1_FIGURE_BEGIN_HOLLOW);
                        sink.AddLines(rest);
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                        sink.Close()?;
                        let dashed = [3.6, 2.4];
                        let props = D2D1_STROKE_STYLE_PROPERTIES {
                            lineJoin: D2D1_LINE_JOIN_ROUND,
                            miterLimit: 2.,
                            dashStyle: if f.dashed { D2D1_DASH_STYLE_CUSTOM } else { D2D1_DASH_STYLE_SOLID },
                            ..Default::default()
                        };
                        let style = factory.CreateStrokeStyle(&props, f.dashed.then_some(&dashed[..]))?;
                        g.brush.SetColor(&edge);
                        g.context.DrawGeometry(&geometry, &g.brush, w, &style);
                    }
                }
                Ok(())
            })();
        }
    }
    // Painel complementar à barra do Nexo, com reposicionamento no rodapé.
    pub(super) fn vector_bar(&self) -> Option<(BoxF, Shape)> {
        if self.gesture.is_some() || self.popup != 0 || self.protected()
            || self.selected.len()>1 && self.board().images.iter().any(|i|self.selected.contains(&i.id) && i.shape.is_none()) {
            return None;
        }
        let Selection::Image(id) = self.selection? else {
            return None;
        };
        let i = self.board().image(id)?;
        let f = i.shape?;
        // A barra fica diretamente sob o vetor, inclusive após rotação.
        let (mut a, mut s) = self.controls_bounds(i);
        if self.selected.len()>1 {
            let b=self.bounds()?;
            a=Point::new(b.left as _,b.top as _);
            s=Point::new((b.right-b.left) as _,(b.bottom-b.top) as _);
        } else if let Some(bend) = f.bend {
            let (start, end) = f.ends(a,s);
            for q in connections::curve(start,end,bend * self.logical_camera().zoom) {
                let bottom = (a.y+s.y).max(q.y);
                a.y = a.y.min(q.y);
                s.y = bottom-a.y;
            }
        }
        let v = self.view();
        // O controle único mantém o mesmo centro ao alternar as pontas.
        let width = 302.;
        let x = (a.x + s.x / 2. - width / 2.).clamp(8., (v.x - width - 8.).max(8.));
        let y = if a.y + s.y + 60. < v.y {
            a.y + s.y + 14.
        } else {
            a.y - 52.
        };
        Some((
            rect(x as _, y.clamp(70., (v.y - 46.).max(70.)) as _, width as _, 38.),
            f,
        ))
    }
    // Mantém cores e espessura independentes e indica o tipo de ponta atual.
    pub(super) fn draw_vector_bar(&self) {
        let Some((r, f)) = self.vector_bar() else {
            return;
        };
        let g = &self.graphics;
        g.panel(r, self.settings.grain);
        for dx in [101., 207., r.right-r.left-55.] {
            g.divider(r.left + dx, r.top, 38.);
        }
        // A amostra representa o tracejado e as pontas configuradas.
        let y = r.top + 19.;
        let todos=|| self.board().images.iter().filter(|i|self.selected.contains(&i.id)).filter_map(|i|i.shape);
        let curved = todos().any(|v| v.bend.is_some_and(|d| d.length() >= 0.01));
        g.chalk_alpha(r.right - 75., y, 5, 0xffffff, if curved { 1. } else { 0.25 });
        let p = |x: f32| Point::new((r.left + x) as _, y as _);
        let esquerda = f.heads == 2 || (f.heads == 1 && f.reverse_x);
        let direita = f.heads == 2 || (f.heads == 1 && !f.reverse_x);
        let branco = rgb(g.ui(0xffffff));
        if esquerda { flecha(g,p(15.),Point::new(-1.,0.),12.,branco); }
        if direita { flecha(g,p(85.),Point::new(1.,0.),12.,branco); }
        // Começa e termina dentro do encaixe, inclusive no modo tracejado.
        let inicio = if esquerda {24.} else {15.};
        let fim = if direita {76.} else {85.};
        if f.dashed {
            let passo = (fim-inicio)/9.;
            for k in 0..5 {
                let x = inicio + 2.*k as f32*passo;
                g.line(p(x),p(x+passo),branco,1.6);
            }
        } else {
            g.line(p(inicio),p(fim),branco,1.6);
        }
        // Eixo e intervalos idênticos para os dois sinais e o número.
        for x in [119., 189.] {
            g.line(p(x - 8.), p(x + 8.), rgb(g.ui(0xffffff)), 1.5);
        }
        g.line(
            p(189.) - Point::new(0., 8.),
            p(189.) + Point::new(0., 8.),
            rgb(g.ui(0xffffff)),
            1.5,
        );
        self.theme.text(
            g,
            &if todos().any(|v|v.width!=f.width) {"≠".to_owned()} else {f.width.to_string()},
            rect(r.left + 136., r.top, 36., 38.),
            6,
            0xffffff,
        );

        if todos().any(|v|v.stroke!=f.stroke) && let Some(roda)=self.color_disc() {
            g.bitmap(roda,rect(r.right-36.,r.top+10.,18.,18.),1.);
        } else {g.dot(r.right - 27., r.top + 19., 8., f.stroke.rgb);}
    }
    // Uma alteração da barra equivale a uma ação de histórico.
    pub(super) fn change_vector(&mut self, op: impl Fn(&mut Shape)) {
        let before=self.board().clone();
        for i in &mut self.editor.board.images {
            if self.selected.contains(&i.id) && !i.locked && let Some(f)=&mut i.shape {op(f);}
        }
        self.commit(before,Assets::new());
    }
    // Encaminha cores ao seletor HEX comum, que também controla a opacidade.
    pub(super) fn vector_click(&mut self, p: Point) -> bool {
        let Some((r, f)) = self.vector_bar() else {
            return false;
        };
        if !inside(p, r) {
            return false;
        }
        let x = p.x - r.left as f64;
        if x < 101. && f.kind == Kind::Line {
            self.change_vector(|f| {
                if (30.0..71.0).contains(&x) {
                    f.dashed = !f.dashed;
                    return;
                }
                // O formato armazena a ponta única no destino. Para apontar
                // na direção oposta, inverte também os vínculos de cada ponta.
                let origem = (x < 30.) != f.reverse_x;
                let mut a = f.heads == 2;
                let mut b = f.heads > 0;
                if origem { a = !a; } else { b = !b; }
                if a && !b {
                    f.reverse_x = !f.reverse_x;
                    f.reverse_y = !f.reverse_y;
                    f.links.swap(0,1);
                    f.edge_uv.swap(0,1);
                }
                f.heads = a as u8 + b as u8;
            });
        } else if x >= (r.right-r.left-55.) as f64 {
            self.open_picker(r, f.stroke, picker::Target::Vector);
        } else if x < 207. {
            if !(136.0..172.).contains(&x) {
                self.change_vector(|f| {
                    f.width = (f.width + if x < 136. { -1. } else { 1. }).clamp(1., 64.)
                });
            }
        } else if x >= (r.right-r.left-95.) as f64 {
            self.change_vector(|f| f.bend = None);

        }
        true
    }
}
