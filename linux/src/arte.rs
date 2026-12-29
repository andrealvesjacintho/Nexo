//! Pintura vetorial nativa. Biblioteca, quadro aberto e PNG usam as mesmas coordenadas.
use super::*;
use gtk::{
    cairo::{self, Context as C},
    gdk_pixbuf::{Colorspace, Pixbuf, PixbufLoader},
    pango,
};
use std::f64::consts::{PI, TAU};

pub fn imagem(dados: &[u8], lado: i32) -> Result<Pixbuf> {
    let l = PixbufLoader::new();
    l.connect_size_prepared(move |l, w, h| {
        if w.max(h) > lado {
            let fator = lado as f64 / w.max(h) as f64;
            l.set_size(
                ((w as f64 * fator).round() as i32).max(1),
                ((h as f64 * fator).round() as i32).max(1),
            );
        }
    });
    let res = l.write(dados);
    let fim = l.close();
    res?;
    fim?;
    l.pixbuf().context("Imagem não reconhecida")
}
pub fn dimensoes(bytes: &[u8]) -> Result<(i32, i32)> {
    let i = imagem(bytes, 4096)?;
    Ok((i.width(), i.height()))
}
// Os PNGs de ícone são máscaras. O vermelho do pino conserva as luzes e sombras originais.
pub fn tingir(f: &Pixbuf, cor: u32, pino: bool) -> Pixbuf {
    let dados = f.read_pixel_bytes();
    let stride = f.rowstride() as usize;
    let canais = f.n_channels() as usize;
    let mut pixels = Vec::with_capacity((f.width() * f.height() * 4) as usize);
    for y in 0..f.height() as usize {
        for x in 0..f.width() as usize {
            let i = y * stride + x * canais;
            let r = dados[i];
            let g = dados[i + 1];
            let b = dados[i + 2];
            let a = if canais == 4 {
                dados[i + 3]
            } else {
                255 - ((r as u32 * 54 + g as u32 * 183 + b as u32 * 19) / 256) as u8
            };
            if pino && (r < g.saturating_add(18) || cor == model::pin_red()) {
                pixels.extend([r, g, b, a]);
            } else {
                for k in [16, 8, 0] {
                    let c = ((cor >> k) & 255) as f64;
                    pixels.push(if pino {
                        (g as f64 + c * (r - g) as f64 / 224.).min(255.) as u8
                    } else {
                        c as u8
                    });
                }
                pixels.push(a);
            }
        }
    }
    Pixbuf::from_mut_slice(
        pixels,
        Colorspace::Rgb,
        true,
        8,
        f.width(),
        f.height(),
        f.width() * 4,
    )
}
#[derive(Default)]
pub struct Cache {
    fotos: RefCell<HashMap<(Id, i32), Pixbuf>>,
    pinos: RefCell<HashMap<u32, Pixbuf>>,
}
impl Cache {
    pub fn foto(&self, id: Id, midia: &Assets, lado: i32) -> Option<Pixbuf> {
        let alvo = (lado.clamp(32, 16384) as u32).next_power_of_two() as i32;
        let mut fotos = self.fotos.borrow_mut();
        if let Some(v) = fotos.get(&(id, alvo)) {
            return Some(v.clone());
        }
        let foto = imagem(midia.get(&id)?, alvo).ok()?;
        let limite = 240_000_000;
        if fotos.values().map(|p| p.byte_length()).sum::<usize>() + foto.byte_length() > limite {
            fotos.clear();
        }
        fotos.insert((id, alvo), foto.clone());
        Some(foto)
    }
    fn pino(&self, cor: u32) -> Option<Pixbuf> {
        let mut itens = self.pinos.borrow_mut();
        if let Some(v) = itens.get(&cor) {
            return Some(v.clone());
        }
        let base = imagem(include_bytes!("../../recursos/nexo_pino.png"), 384).ok()?;
        let res = tingir(&base, cor, true);
        if itens.len() > 48 {
            itens.clear()
        }
        itens.insert(cor, res.clone());
        Some(res)
    }
}

pub fn cor(c: &C, rgb: u32, alfa: f64) {
    let f = |n: u32| ((rgb >> n) & 255) as f64 / 255.;
    c.set_source_rgba(f(16), f(8), f(0), alfa.clamp(0., 1.))
}
pub fn caixa(c: &C, a: Point, s: Point, r: f64) {
    let r = r.clamp(0., s.x.min(s.y).max(0.) / 2.);
    if r == 0. {
        c.rectangle(a.x, a.y, s.x, s.y);
        return;
    }
    c.new_sub_path();
    for (x, y, k) in [
        (s.x - r, r, -1.),
        (s.x - r, s.y - r, 0.),
        (r, s.y - r, 1.),
        (r, r, 2.),
    ] {
        c.arc(a.x + x, a.y + y, r, k * PI / 2., (k + 1.) * PI / 2.);
    }
    c.close_path();
}
pub fn ponto(c: &C, x: Point, r: f64, fundo: u32, borda: u32, w: f64) {
    c.new_sub_path();
    c.arc(x.x, x.y, r, 0., TAU);
    cor(c, fundo, 1.);
    if w > 0. {
        let _ = c.fill_preserve();
        cor(c, borda, 1.);
        c.set_line_width(w);
        let _ = c.stroke();
    } else {
        let _ = c.fill();
    }
}
pub fn poligono(c: &C, pts: &[Point], rgb: u32, alpha: f64, w: f64) {
    if pts.is_empty() {
        return;
    }
    c.move_to(pts[0].x, pts[0].y);
    for v in &pts[1..] {
        c.line_to(v.x, v.y)
    }
    cor(c, rgb, alpha);
    c.set_line_width(w);
    c.set_line_cap(cairo::LineCap::Round);
    c.set_line_join(cairo::LineJoin::Round);
    let _ = c.stroke();
}
pub fn bitmap(c: &C, f: &Pixbuf, a: Point, s: Point, alpha: f64) {
    let _ = c.save();
    c.translate(a.x, a.y);
    c.scale(s.x / f.width() as f64, s.y / f.height() as f64);
    c.set_source_pixbuf(f, 0., 0.);
    c.source().set_filter(cairo::Filter::Bilinear);
    c.rectangle(0., 0., f.width() as f64, f.height() as f64);
    c.clip();
    let _ = c.paint_with_alpha(alpha);
    let _ = c.restore();
}
pub fn curva(a: Point, b: Point, d: Point) -> Vec<Point> {
    let n = if d.length() < 0.01 { 1 } else { 96 };
    (0..=n)
        .map(|i| {
            let k = i as f64 / n as f64;
            a + (b - a) * k + d * (4. * k * (1. - k))
        })
        .collect()
}
pub fn trajeto(i: &Image, f: Shape) -> Vec<Point> {
    let (a, b) = f.ends(i.position, i.size);
    curva(a, b, f.bend.unwrap_or_default())
}
pub fn trilha(i: &Image, d: &Drawing) -> Vec<Point> {
    let f = i.frame();
    d.points.iter().map(|t| f.edge_point(t.position)).collect()
}
pub fn fio(b: &Board, l: &Cord) -> Option<Vec<Point>> {
    let (a, z) = (b.no_pino(l.from)?, b.no_pino(l.to)?);
    Some(if l.rope {
        rope::rest(a, z, 48)
    } else {
        curva(a, z, l.bend)
    })
}
pub fn limites(b: &Board, ids: Option<&BTreeSet<Id>>) -> Option<(Point, Point)> {
    let mut a = p(f64::INFINITY, f64::INFINITY);
    let mut z = a * (-1.);
    let mut incluir = |q: Point, m: f64| {
        a.x = a.x.min(q.x - m);
        a.y = a.y.min(q.y - m);
        z.x = z.x.max(q.x + m);
        z.y = z.y.max(q.y + m);
    };
    for i in b
        .images
        .iter()
        .filter(|i| ids.is_none_or(|s| s.contains(&i.id)))
    {
        if let Some(f) = i.shape {
            let v = trajeto(i, f);
            for &q in &v {
                incluir(q, f.width as f64 / 2.);
            }
            if f.heads > 0 {
                incluir(*v.last()?, f.width as f64 * 3.)
            }
            if f.heads == 2 {
                incluir(v[0], f.width as f64 * 3.)
            }
        } else if !i.loose() {
            let (x, y) = i.frame().bounds();
            incluir(x, 0.);
            incluir(y, 0.);
        }
        for (id,pin) in i.pinos() {
            let q = b.ancora_pino(i,id,pin);
            let pos = q - Pin::TIP * (pin.size / Pin::WIDTH);
            incluir(pos, 0.);
            incluir(pos + p(pin.size, pin.size * Pin::HEIGHT / Pin::WIDTH), 0.);
        }
    }
    let pontas = ids.map(|s| b.pontas(s));
    for l in &b.cords {
        if pontas.as_ref().is_some_and(|s| !s.contains(&l.from) || !s.contains(&l.to)) {
            continue;
        }
        if let Some(v) = fio(b, l) {
            for q in v {
                incluir(q, l.width / 2.)
            }
        }
    }
    (a.x.is_finite() && z.y.is_finite()).then_some((a, z))
}
fn ponta(c: &C, q: Point, base: Point, d: f64, cor_fio: u32, alfa: f64) {
    let u = (q - base) / (q - base).length().max(0.001);
    let n = p(-u.y, u.x);
    c.move_to(q.x, q.y);
    for x in [
        q - u * d + n * (0.38 * d),
        q - u * (d * 0.75),
        q - u * d - n * (0.38 * d),
    ] {
        c.line_to(x.x, x.y)
    }
    c.close_path();
    cor(c, cor_fio, alfa);
    let _ = c.fill();
}
pub fn vetor(c: &C, v: &[Point], f: Shape) {
    let a = v[0];
    let b = *v.last().unwrap();
    let w = f.width as f64;
    let d = (w * 5.).min((b - a).length() * 0.4);
    let mut ponta_b = b;
    let mut ponto_a = a;
    let mut caminho = v.to_vec();
    if f.heads > 0 {
        let k = v
            .iter()
            .rev()
            .find(|&&x| (x - b).length() >= d * 0.71)
            .copied()
            .unwrap_or(a);
        let recuo = (k - b) * (d * 0.7 / (k - b).length().max(0.01));
        while caminho.len() > 1 && (*caminho.last().unwrap() - b).length() < d * 0.7 {
            caminho.pop();
        }
        caminho.push(b + recuo);
        ponta_b = k;
    }
    if f.heads == 2 {
        let k = v
            .iter()
            .find(|&&x| (x - a).length() >= d * 0.71)
            .copied()
            .unwrap_or(b);
        let recuo = (k - a) * (d * 0.7 / (k - a).length().max(0.01));
        while caminho.len() > 1 && (caminho[0] - a).length() < d * 0.7 {
            caminho.remove(0);
        }
        caminho.insert(0, a + recuo);
        ponto_a = k;
    }
    let _ = c.save();
    if f.dashed {
        c.set_dash(&[w * 3., w * 2.5], 0.);
    }
    let rgb = f.stroke.rgb;
    let alpha = f.stroke.alpha as f64;
    poligono(c, &caminho, rgb, alpha, w);
    let _ = c.restore();
    if f.heads > 0 {
        ponta(c, b, ponta_b, d, rgb, alpha)
    }
    if f.heads == 2 {
        ponta(c, a, ponto_a, d, rgb, alpha)
    }
}

// O modelo indexa em UTF-16. O Pango recebe UTF-8 e não altera as referências de fonte do arquivo.
fn fonte(f: &str) -> &str {
    match f {
        "Segoe UI" | "Segoe UI Variable" | "Arial" => "sans-serif",
        "Segoe Print" => "cursive",
        _ => f,
    }
}
pub struct Linha {
    layout: pango::Layout,
    y: f64,
    base: usize,
    conteudo: String,
    tarefa: Option<(bool,Ink)>,
}
pub struct Bloco {
    linhas: Vec<Linha>,
    origem: Point,
    tam: Point,
    altura: f64,
}
fn marca(estilo: &rich::Style, s: &str, escala: f64) -> String {
    let familia = glib::markup_escape_text(fonte(&estilo.family));
    let tamanho = (estilo.size as f64 * escala * 1024.).round().max(64.) as i32;
    format!(
        "<span font_family=\"{familia}\" size=\"{tamanho}\" weight=\"{}\" style=\"{}\" underline=\"{}\" strikethrough=\"{}\" foreground=\"#{:06x}\" alpha=\"{}\">{}</span>",
        if estilo.bold { "bold" } else { "normal" },
        if estilo.italic { "italic" } else { "normal" },
        if estilo.underline || estilo.link.is_some() {
            "single"
        } else {
            "none"
        },
        estilo.strike,
        if estilo.link.is_some() {
            0x5099ed
        } else {
            estilo.ink.rgb
        },
        (estilo.ink.alpha * 65534.) as u32 + 1,
        glib::markup_escape_text(s)
    )
}
fn medidas(i: &Image, t: &RichText) -> (Point, Point) {
    if i.polaroid() {
        return (
            p(i.size.x * 0.04, i.size.y * 0.8),
            p(i.size.x * 0.92, i.altura_texto()),
        );
    }
    let m = match t.note {
        3 => p(40. * (i.size.x.min(i.size.y) / 220.), 10.),
        1 | 2 => p(12., 10.),
        _ => p(3., 2.),
    };
    (
        m,
        p((i.size.x - m.x - 5.).max(1.), (i.size.y - m.y - 3.).max(1.)),
    )
}
impl Bloco {
    fn gerar(c: &C, i: &Image, t: &RichText, fator: f64) -> Self {
        let (origem, tam) = medidas(i, t);
        let mut linhas = vec![];
        let mut y = 0.;
        let mut base = 0;
        let mut idx = 0;
        let mut fim = t.runs[0].len as usize;
        for (j, linha) in t.text.split('\n').enumerate() {
            let layout = pangocairo::functions::create_layout(c);
            pangocairo::functions::context_set_resolution(&layout.context(), 72.);
            let mut s = String::new();
            let mut at = base;
            let mut tarefa=None;
            let mut resto = linha;
            while !resto.is_empty() {
                while at >= fim && idx + 1 < t.runs.len() {
                    idx += 1;
                    fim += t.runs[idx].len as usize
                }
                if at==base && (linha.starts_with("☐ ") || linha.starts_with("☑ ")) {
                    tarefa=Some((linha.starts_with('☑'),t.runs[idx].style.ink));
                }
                let mut bytes = 0;
                for ch in resto.chars() {
                    bytes += ch.len_utf8();
                    at += ch.len_utf16();
                    if at >= fim {
                        break;
                    }
                }
                // A reserva ocupa os mesmos três bytes UTF-8 da caixa original.
                if tarefa.is_some() && resto.len()==linha.len() {
                    s.push_str(&marca(&t.runs[idx].style, &format!("\u{2003}{}", &resto[3..bytes]), fator));
                } else {
                    s.push_str(&marca(&t.runs[idx].style, &resto[..bytes], fator));
                }
                resto = &resto[bytes..];
            }
            if linha.is_empty() {
                s = marca(&t.runs[idx].style, " ", fator)
            }
            layout.set_markup(&s);
            layout.set_width((tam.x * 1024.) as i32);
            layout.set_wrap(pango::WrapMode::WordChar);
            let a = t
                .alinhamentos
                .get(j)
                .copied()
                .unwrap_or(if t.justified { 3 } else { t.align });
            layout.set_alignment(match a {
                1 => pango::Alignment::Center,
                2 => pango::Alignment::Right,
                _ => pango::Alignment::Left,
            });
            layout.set_justify(a == 3);
            let h = layout.size().1 as f64 / 1024.;
            linhas.push(Linha {
                layout,
                y,
                base,
                conteudo: linha.into(),
                tarefa,
            });
            y += h;
            base = at + 1;
        }
        Self {
            linhas,
            origem,
            tam,
            altura: y,
        }
    }
    fn novo(c: &C, i: &Image, t: &RichText) -> Self {
        let mut b = Self::gerar(c, i, t, 1.);
        if i.polaroid() {
            let mut escala = 1.;
            for _ in 0..4 {
                if b.altura <= b.tam.y * 0.86 {
                    break;
                }
                escala *= (b.tam.y * 0.8 / b.altura).sqrt();
                b = Self::gerar(c, i, t, escala);
            }
            b.origem.y += (b.tam.y - b.altura).max(0.) * 0.5;
        }
        b
    }
    fn deslocar(&self, valor: f64) -> f64 {
        valor.clamp(0., (self.altura - self.tam.y).max(0.))
    }
    fn desenhar(&self, c: &C, valor: f64, pauta: bool) {
        let _ = c.save();
        let inicio = self.deslocar(valor);
        c.translate(self.origem.x, self.origem.y);
        c.rectangle(0., 0., self.tam.x, self.tam.y);
        c.clip();
        let extra = self.altura > self.tam.y + 1.;
        if extra {
            c.push_group()
        }
        let mut passo = 27.;
        let mut y = 0.;
        for linha in &self.linhas {
            let topo = linha.y - inicio;
            let h = linha.layout.size().1 as f64 / 1024.;
            if topo + h <= 0. {
                continue;
            }
            if topo > self.tam.y {
                break;
            }
            if pauta {
                let mut it = linha.layout.iter();
                loop {
                    y = topo + it.baseline() as f64 / 1024. + 1.5;
                    passo = h / linha.layout.line_count().max(1) as f64;
                    poligono(c, &[p(0., y), p(self.tam.x, y)], 0x70a6eb, 0.58, 0.9);
                    if !it.next_line() {
                        break;
                    }
                }
            }
            // Preserva a geometria Pango para seleção e sobrepõe a caixa vetorial.
            if let Some((feito,ink))=linha.tarefa {
                let m=linha.layout.index_to_pos(0);
                let (x,y,w,h)=(m.x() as f64/1024.,topo+m.y() as f64/1024.,m.width() as f64/1024.,m.height() as f64/1024.);
                let d=(w*0.87).min(h*0.68);
                let a=p(x+(w-d)/2.,y+(h-d)/2.);
                let _=c.save();
                cor(c,ink.rgb,ink.alpha as f64);
                caixa(c,a,p(d,d),d*0.24);
                if feito {
                    let _=c.fill();
                    cor(c,super::quadros::contraste_capa(ink.rgb),ink.alpha as f64);
                    c.move_to(a.x+d*0.19,a.y+d*0.51);
                    c.line_to(a.x+d*0.42,a.y+d*0.73);
                    c.line_to(a.x+d*0.82,a.y+d*0.28);
                }
                c.set_line_width(d*0.11);
                let _=c.stroke();
                let _=c.restore();
            }
            c.move_to(0., topo);
            pangocairo::functions::show_layout(c, &linha.layout);
        }
        if pauta {
            while y < self.tam.y {
                y += passo.max(3.);
                poligono(c, &[p(0., y), p(self.tam.x, y)], 0x70a6eb, 0.58, 0.9);
            }
        }
        if extra {
            let _ = c.pop_group_to_source();
            let fade = cairo::LinearGradient::new(0., 0., 0., self.tam.y);
            let k = (24. / self.tam.y).min(0.38);
            for (y, a) in [
                (0., if inicio > 0. { 0. } else { 1. }),
                (k, 1.),
                (1. - k, 1.),
                (
                    1.,
                    if inicio + self.tam.y + 1. < self.altura {
                        0.
                    } else {
                        1.
                    },
                ),
            ] {
                fade.add_color_stop_rgba(y, 0., 0., 0., a)
            }
            let _ = c.mask(&fade);
        }
        let _ = c.restore();
    }
}
pub fn rolagem_maxima(i: &Image) -> Option<f64> {
    let c = C::new(&cairo::ImageSurface::create(cairo::Format::ARgb32, 1, 1).ok()?).ok()?;
    Some(Bloco::novo(&c, i, i.text.as_ref()?).deslocar(f64::INFINITY))
}
pub fn indice(i: &Image, q: Point, rolagem: f64) -> Option<usize> {
    let t = i.text.as_ref()?;
    let c = C::new(&cairo::ImageSurface::create(cairo::Format::ARgb32, 1, 1).ok()?).ok()?;
    let b = Bloco::novo(&c, i, t);
    let r = i.frame().unproject(q) - i.position - b.origem + p(0., b.deslocar(rolagem));
    let l = b.linhas.iter().rev().find(|l| l.y <= r.y)?;
    let (ok, j, _) = l
        .layout
        .xy_to_index((r.x * 1024.) as i32, ((r.y - l.y) * 1024.) as i32);
    if !ok {
        return None;
    }
    Some(l.base + l.conteudo.get(..j as usize)?.encode_utf16().count())
}
fn letras(c: &C, i: &Image, t: &RichText, z: f64, scroll: f64, detalhe: bool) {
    let estilo = &t.runs[0].style;
    if !detalhe && !i.polaroid() && i.size.x.max(i.size.y)*z<=88. {
        if t.text.is_empty() {
            return;
        }
        let (m,s)=medidas(i,t);
        if s.x<=0. {return}
        let em=estilo.size as f64;
        let passo=(em*1.36).max(1.5/z);
        let mut y=m.y+passo*0.5;
        for (n,linha) in t.text.split('\n').enumerate() {
            let mut w=linha.chars().take(8192).count() as f64*em*0.53;
            let a=t.alinhamentos.get(n).copied().unwrap_or(t.align);
            loop {
                if y>=m.y+s.y {return}
                let trecho=w.min(s.x);
                let x=m.x+(s.x-trecho)*if a==1 {0.5} else if a==2 {1.} else {0.};
                if trecho>0. {poligono(c,&[p(x,y),p(x+trecho,y)],estilo.ink.rgb,
                    0.58*estilo.ink.alpha as f64,(em*0.36).clamp(0.6/z,1.8/z));}
                y+=passo;
                w-=trecho;
                if w<=0. {break}
            }
        }
    } else {
        Bloco::novo(c, i, t).desenhar(c, scroll, t.note == 3);
    }
}
fn suporte(c: &C, i: &Image, t: &RichText, z: f64) {
    let s = i.size;
    let escala = s.x.min(s.y) / 220.;
    let margem = 14. * escala;
    if t.note == 3 && margem * z >= 2. {
        // O recorte mostra a cor real do quadro ou da imagem que estiver atrás.
        let raio = margem * 0.19;
        let angulo = crate::rich::ABERTURA_PAPEL;
        let boca = raio * angulo.sin();
        let (_, de, _, ate) = c.clip_extents().unwrap_or((0., 0., s.x, s.y));
        c.new_path();
        c.move_to(0., 0.);
        for y in crate::rich::furos_papel(margem, s.y, de, ate) {
            c.line_to(0., y - boca * 1.65);
            c.arc(margem * 0.5, y, raio, angulo - PI, PI - angulo);
            c.line_to(0., y + boca * 1.65);
        }
        c.line_to(0., s.y);
        c.line_to(s.x, s.y);
        c.line_to(s.x, 0.);
        c.close_path();
    } else {
        caixa(c, p(0., 0.), s, if t.note == 1 { s.x.min(s.y)/44. } else { 0. });
    }
    cor(c, t.background.rgb, t.background.alpha as f64);
    let _ = c.fill();
    if t.note == 3 {
        poligono(
            c,
            &[p(34. * escala, 0.), p(34. * escala, s.y)],
            0xef7478,
            0.66,
            0.8,
        );
    }
}
pub fn foto(c: &C, i: &Image, f: &Pixbuf, r: f64) {
    let s = i.size;
    let (a, tam) = if i.polaroid() {
        (p(s.x * 0.04, s.y * 0.04), p(s.x * 0.92, s.y * 0.76))
    } else {
        (p(0., 0.), s)
    };
    let crop = i.crop.unwrap_or_default();
    let span = crop.b - crop.a;
    let inteiro = p(tam.x / span.x, tam.y / span.y);
    let _ = c.save();
    caixa(c, a, tam, r * s.x.min(s.y));
    c.clip();
    bitmap(c, f, a - Crop::scale(crop.a, inteiro), inteiro, 1.);
    let _ = c.restore();
    if i.polaroid() {
        caixa(c, a, tam, 0.);
        cor(c, 0, 0.25);
        c.set_line_width((s.x.min(s.y) * 0.003).clamp(0.4, 3.));
        let _ = c.stroke();
    }
}
pub fn elemento(
    c: &C,
    i: &Image,
    recursos: &Assets,
    cache: &Cache,
    z: f64,
    scroll: f64,
    detalhe: bool,
) {
    if i.loose() || i.opacity == 0. {
        return;
    }
    let _ = c.save();
    if i.opacity < 1. {
        c.push_group()
    }
    if let Some(f) = i.shape {
        vetor(c, &trajeto(i, f), f)
    } else if let Some(d) = &i.drawing {
        let v = trilha(i, d);
        let w = d.width * i.size.x.min(i.size.y);
        if v.len() == 1 {
            ponto(c, v[0], w / 2., d.ink.rgb, 0, 0.)
        } else {
            poligono(c, &v, d.ink.rgb, d.ink.alpha as f64, w)
        }
    } else {
        let f = i.frame();
        c.translate(f.center.x, f.center.y);
        c.rotate(i.angle().to_radians());
        c.translate(-f.half.x, -f.half.y);
        if let Some(t) = &i.text {
            suporte(c, i, t, z);
        }
        if i.asset != 0 {
            let tamanho = i.full_photo().half;
            if let Some(f) = cache.foto(
                i.asset,
                recursos,
                (tamanho.x.max(tamanho.y) * z * 2.).ceil() as i32,
            ) {
                foto(c, i, &f, i.raio_visivel())
            }
        }
        if let Some(t) = &i.text {
            letras(c, i, t, z, scroll, detalhe);
        }
    }
    if i.opacity < 1. {
        let _ = c.pop_group_to_source();
        let _ = c.paint_with_alpha(i.opacity as f64);
    }
    let _ = c.restore();
}

pub fn barbante(c: &C, v: &[Point], l: &Cord, alfa: f64, z: f64) {
    poligono(c, v, l.color, alfa, l.width);
    if !l.rope || z * l.width < 2. {
        return;
    }
    let _ = c.save();
    c.set_dash(&[l.width * 0.7, l.width * 0.93], 0.);
    poligono(c, v, 0xffffff, 0.35 * alfa, l.width * 0.62);
    c.set_dash(&[l.width * 0.38, l.width * 1.25], l.width * 0.55);
    poligono(c, v, 0x211719, 0.31 * alfa, l.width * 0.86);
    let _ = c.restore();
}
// A grade e o encaixe das setas usam o mesmo passo em unidades do quadro.
pub fn passo_grade(z: f64, linhas: bool) -> f64 {
    let mut passo = 28.;
    while passo * z < 16. {
        passo *= 2.;
    }
    while passo * z > 42. {
        passo *= 0.5;
    }
    passo * if linhas { 1.75 } else { 1. }
}
fn grade(c: &C, camera: Camera, v: Point, cfg: &Preferencias) {
    if cfg.grade == 0 {
        return;
    }
    let passo = passo_grade(camera.zoom, cfg.grade == 2) * camera.zoom;
    let origem = camera.screen(Point::default(), v);
    let mut x = origem.x.rem_euclid(passo);
    let y0 = origem.y.rem_euclid(passo);
    cor(c, cfg.linhas, 0.65);
    while x < v.x {
        if cfg.grade == 1 {
            let mut y = y0;
            while y < v.y {
                c.rectangle(x - 0.8, y - 0.8, 1.6, 1.6);
                y += passo;
            }
        } else {
            c.rectangle(x, 0., 0.8, v.y)
        }
        x += passo;
    }
    if cfg.grade == 2 {
        let mut y = y0;
        while y < v.y {
            c.rectangle(0., y, v.x, 0.8);
            y += passo;
        }
    }
    let _ = c.fill();
}
pub fn pintar(
    c: &C,
    b: &Board,
    recursos: &Assets,
    cache: &Cache,
    cam: Camera,
    v: Point,
    fundo: Ink,
    ativo: Option<(&Sessao, &Preferencias)>,
    detalhe: bool,
) {
    let _ = c.save();
    c.rectangle(0., 0., v.x, v.y);
    c.clip();
    cor(c, fundo.rgb, 1.);
    let _ = c.paint();
    let mut sobre = None;
    let mut op = 1.;
    if let Some((s, cfg)) = ativo {
        grade(c, cam, v, cfg);
        if cfg.fade && s.gesto.is_none() && s.ferramenta == 0 {
            sobre = crate::gestos::alvo(b, s.mundo(s.cursor), cam.zoom);
            op = 1. - cfg.intensidade;
        }
    }
    let z = cam.zoom;
    let a = cam.world(p(0., 0.), v);
    let fim = cam.world(v, v);
    c.scale(z, z);
    c.translate(-a.x, -a.y);
    for i in &b.images {
        if i.shape.is_none() && !i.frame().intersects(a, fim) {
            continue;
        }
        let rolar = ativo
            .and_then(|(s, _)| s.deslocamento.get(&i.id))
            .copied()
            .unwrap_or(0.);
        elemento(c, i, recursos, cache, z, rolar, detalhe);
    }
    for l in &b.cords {
        let pontos = ativo
            .and_then(|(s, _)| s.simulacao.get(&l.id))
            .filter(|r| r.visible)
            .map(|r| {
                (0..r.points.len())
                    .map(|i| r.sample(i, 1.))
                    .collect::<Vec<_>>()
            })
            .or_else(|| fio(b, l));
        if let Some(pts) = pontos {
            let alfa = l.opacity as f64;
            if let Some(i) = sobre.and_then(|id| b.image(id)) {
                // A transparência pertence apenas ao trecho que passa em cima do elemento.
                let _ = c.save();
                let f = i.frame();
                c.set_fill_rule(cairo::FillRule::EvenOdd);
                c.rectangle(a.x - 1., a.y - 1., fim.x - a.x + 2., fim.y - a.y + 2.);
                let contorno = |c: &C| {
                    for k in [0, 1, 3, 2] {
                        let q = f.corner(k);
                        if k == 0 {
                            c.move_to(q.x, q.y)
                        } else {
                            c.line_to(q.x, q.y)
                        }
                    }
                    c.close_path();
                };
                contorno(c);
                c.clip();
                barbante(c, &pts, l, alfa, z);
                let _ = c.restore();
                let _ = c.save();
                contorno(c);
                c.clip();
                barbante(c, &pts, l, alfa * op, z);
                let _ = c.restore();
            } else {
                barbante(c, &pts, l, alfa, z)
            }
        }
    }
    for i in &b.images {
        for (id, pin) in i.pinos() {
            let ancora = b.ancora_pino(i,id,pin);
            let s = pin.size;
            if ancora.x + s < a.x
                || ancora.y + s < a.y
                || ancora.x - s > fim.x
                || ancora.y - s > fim.y
            {
                continue;
            }
            let opacidade = if sobre == Some(i.id) { op } else { 1. };
            if let Some(f) = cache.pino(pin.color) {
                bitmap(
                    c,
                    &f,
                    ancora - Pin::TIP * (s / Pin::WIDTH),
                    p(s, s * Pin::HEIGHT / Pin::WIDTH),
                    opacidade * pin.opacity as f64,
                );
            }
        }
    }
    if let Some((s, pref)) = ativo {
        s.alcas(c, pref)
    }
    let _ = c.restore();
}
pub fn adaptar(b: &Board, v: Point) -> Camera {
    if let Some((a, z)) = limites(b, None) {
        Camera {
            center: (a + z) / 2.,
            zoom: ((v.x - 16.).max(1.) / (z.x - a.x).max(1.))
                .min((v.y - 16.).max(1.) / (z.y - a.y).max(1.))
                .clamp(1e-8, 4.),
        }
    } else {
        Camera::default()
    }
}
