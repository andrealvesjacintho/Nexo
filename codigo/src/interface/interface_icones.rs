//! Ícones em quadrado de 24 DIP com transformação uniforme.
use super::*;
use windows_numerics::Matrix3x2;

enum Command {
    Move(i8, i8),
    Line(i8, i8),
    Curve(i8, i8, i8, i8, i8, i8),
    Close,
}
use Command::{Close as Z, Curve as C, Line as L, Move as M};
const PATHS: [&[Command]; 1] = [
    // Cadeado fechado.
    &[
        M(-8, -2),
        L(8, -2),
        L(8, 9),
        L(-8, 9),
        Z,
        M(-5, -2),
        L(-5, -5),
        C(-5, -12, 5, -12, 5, -5),
        L(5, -2),
        M(0, 2),
        L(0, 5),
    ],
];
// Prepara os caminhos vetoriais dos ícones.
fn shapes(g: &Graphics) -> windows::core::Result<(ID2D1StrokeStyle, Vec<ID2D1PathGeometry>)> {
    let vec = |x: i8, y: i8| Vector2 {
        X: x as f32,
        Y: y as f32,
    };
    unsafe {
        let factory = g.context.GetFactory()?;
        let style = factory.CreateStrokeStyle(
            &D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                miterLimit: 2.,
                ..Default::default()
            },
            None,
        )?;
        let mut paths = Vec::with_capacity(PATHS.len());
        for cmds in PATHS {
            let path = factory.CreatePathGeometry()?;
            let sink = path.Open()?;
            let mut open = false;
            for cmd in cmds {
                match *cmd {
                    M(x, y) => {
                        if open {
                            sink.EndFigure(D2D1_FIGURE_END_OPEN);
                        }
                        sink.BeginFigure(vec(x, y), D2D1_FIGURE_BEGIN_HOLLOW);
                        open = true;
                    }
                    L(x, y) => sink.AddLine(vec(x, y)),
                    C(a, b, c, d, x, y) => sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                        point1: vec(a, b),
                        point2: vec(c, d),
                        point3: vec(x, y),
                    }),
                    Z => {
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        open = false;
                    }
                }
            }
            if open {
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
            }
            sink.Close()?;
            paths.push(path);
        }
        Ok((style, paths))
    }
}
// Calcula o limite do ícone.
fn icon_box(x: f32, y: f32, dpi: f32) -> (Matrix3x2, f32) {
    let physical = (1.8 * dpi).round().max(1.);
    let phase = (physical % 2.) * 0.5;
    let align = |v: f32| ((v * dpi - phase).round() + phase) / dpi;
    let uniform = (24. * dpi).round() / (24. * dpi);
    (
        Matrix3x2 {
            M11: uniform,
            M22: uniform,
            M12: 0.,
            M21: 0.,
            M31: align(x),
            M32: align(y),
        },
        physical / (dpi * uniform),
    )
}
// PNGs fornecidos para a Etapa 6. O WIC reduz com Fant antes da pintura do alfa.
static ART: [&[u8]; 73] = [
    include_bytes!("../../../recursos/icones/selecionar.png"),
    include_bytes!("../../../recursos/icones/mover.png"),
    include_bytes!("../../../recursos/icones/nexo.png"),
    include_bytes!("../../../recursos/icones/corda.png"),
    include_bytes!("../../../recursos/icones/voltar.png"),
    include_bytes!("../../../recursos/icones/crtlz.png"),
    include_bytes!("../../../recursos/icones/crtly.png"),
    include_bytes!("../../../recursos/icones/mais.png"),
    include_bytes!("../../../recursos/icones/menos.png"),
    include_bytes!("../../../recursos/icones/centralizar.png"),
    include_bytes!("../../../recursos/icones/menu_pontos.png"),
    include_bytes!("../../../recursos/icones/nuvem.png"),
    include_bytes!("../../../recursos/icones/nota.png"),
    include_bytes!("../../../recursos/icones/texto.png"),
    include_bytes!("../../../recursos/icones/linha.png"),
    include_bytes!("../../../recursos/icones/seta.png"),
    include_bytes!("../../../recursos/icones/x.png"),
    include_bytes!("../../../recursos/icones/confirmar.png"),
    include_bytes!("../../../recursos/logo/nexo.png"),
    include_bytes!("../../../recursos/icones/adicionar.png"),
    include_bytes!("../../../recursos/icones/nova_nova_caneta.png"),
    include_bytes!("../../../recursos/icones/exportar.png"),
    include_bytes!("../../../recursos/icones/importar.png"),
    include_bytes!("../../../recursos/icones/nova_borracha.png"),
    include_bytes!("../../../recursos/icones/selecao_off.png"),
    include_bytes!("../../../recursos/icones/selecao_on_3.png"),
    include_bytes!("../../../recursos/icones/marca_texto.png"),
    include_bytes!("../../../recursos/icones/transferir.png"),
    include_bytes!("../../../recursos/icones/isqueiro.png"),
    include_bytes!("../../../recursos/icones/caneta.png"),
    include_bytes!("../../../recursos/icones/preencher.png"),
    include_bytes!("../../../recursos/icones/seta_baixo.png"),
    include_bytes!("../../../recursos/icones/cortar.png"),
    include_bytes!("../../../recursos/releases/bug.png"),
    include_bytes!("../../../recursos/icones/ajuda.png"),
    include_bytes!("../../../recursos/icones/ajuda_alt.png"),
    include_bytes!("../../../recursos/icones/info.png"),
    include_bytes!("../../../recursos/icones/reconectar.png"),
    include_bytes!("../../../recursos/icones/anfitriao.png"),
    include_bytes!("../../../recursos/icones/board_compartilhado.png"),
    include_bytes!("../../../recursos/icones/conexao_1.png"),
    include_bytes!("../../../recursos/icones/conexao_2.png"),
    include_bytes!("../../../recursos/icones/convidar.png"),
    include_bytes!("../../../recursos/icones/convite.png"),
    include_bytes!("../../../recursos/icones/editor.png"),
    include_bytes!("../../../recursos/icones/encerrar_sessao.png"),
    include_bytes!("../../../recursos/icones/espectador.png"),
    include_bytes!("../../../recursos/icones/expulsar.png"),
    include_bytes!("../../../recursos/icones/juntar-se.png"),
    include_bytes!("../../../recursos/icones/link.png"),
    include_bytes!("../../../recursos/icones/mouse1.png"),
    include_bytes!("../../../recursos/icones/mouse2.png"),
    include_bytes!("../../../recursos/icones/mouse3.png"),
    include_bytes!("../../../recursos/icones/mouse4.png"),
    include_bytes!("../../../recursos/icones/mouse5.png"),
    include_bytes!("../../../recursos/icones/proibido.png"),
    include_bytes!("../../../recursos/icones/relogio.png"),
    include_bytes!("../../../recursos/icones/sair.png"),
    include_bytes!("../../../recursos/icones/tranca_off.png"),
    include_bytes!("../../../recursos/icones/tranca.png"),
    include_bytes!("../../../recursos/icones/mouse.png"),
    include_bytes!("../../../recursos/icones/mouse7.png"),
    include_bytes!("../../../recursos/icones/mouse8.png"),
    include_bytes!("../../../recursos/icones/mouse9.png"),
    include_bytes!("../../../recursos/icones/mouse10.png"),
    include_bytes!("../../../recursos/icones/mouse11.png"),
    include_bytes!("../../../recursos/icones/mouse12.png"),
    include_bytes!("../../../recursos/icones/escrevendo.png"),
    include_bytes!("../../../recursos/icones/mover_cursor.png"),
    include_bytes!("../../../recursos/icones/resize2.png"),
    include_bytes!("../../../recursos/icones/resize3.png"),
    include_bytes!("../../../recursos/icones/resize1.png"),
    include_bytes!("../../../recursos/icones/resize4.png"),
];
impl Graphics {
    // Três máscaras com a mesma origem. A margem extra preserva o contorno na borda do PNG.
    pub fn pointer_layers(&self, x: f32, y: f32, art: usize, scale: f32, colors: [u32; 3]) {
        let mut cache = self.chalk_cache.borrow_mut();
        let base = 100 + art * 3;
        let side = 28. * scale;
        let bounds = rect(
            x - side * 74. / 128.,
            y - side * 74. / 128.,
            side * 148. / 128.,
            side * 148. / 128.,
        );
        // As máscaras dependem só do PNG. Durante o arraste, muda apenas a tinta.
        static MASKS: [std::sync::OnceLock<Option<[crate::media::Pixels; 3]>>; 18] =
            [const { std::sync::OnceLock::new() }; 18];
        let Some(masks) = MASKS[if art >= 60 {art-55} else {art-50}].get_or_init(|| {
            let mask = crate::media::decode(ART[art], 128).ok()?;
            Some(std::array::from_fn(|layer| {
                let mut pixels = crate::media::Pixels {
                    bytes: vec![0; 148 * 148 * 4],
                    w: 148,
                    h: 148,
                    original: mask.original,
                };
                let radius = [9i32, 5, 0][layer];
                for (i, src) in mask.bytes.chunks_exact(4).enumerate() {
                    if src[3] == 0 {
                        continue;
                    }
                    let x = 10 + (i % mask.w as usize) as i32;
                    let y = 10 + (i / mask.w as usize) as i32;
                    for dy in -radius..=radius {
                        let dx = ((radius * radius - dy * dy) as f32).sqrt().round() as i32;
                        let start = (((y + dy) * 148 + x - dx) * 4) as usize;
                        for p in pixels.bytes[start..start + (2 * dx + 1) as usize * 4]
                            .chunks_exact_mut(4)
                        {
                            p[3] = p[3].max(src[3]);
                        }
                    }
                }
                pixels
            }))
        }) else {
            return;
        };
        for (layer, tint) in colors.into_iter().enumerate() {
            if layer == 0 && tint == colors[1] {
                continue;
            }
            let key = (base + layer, tint);
            if layer == 2
                && !cache.contains_key(&key)
                && cache.keys().filter(|(id, _)| *id == key.0).count() >= 16
            {
                cache.retain(|(id, _), _| *id != key.0);
            }
            if let std::collections::hash_map::Entry::Vacant(slot) = cache.entry(key) {
                let mask = &masks[layer];
                let mut pixels = crate::media::Pixels {
                    bytes: mask.bytes.clone(),
                    w: mask.w,
                    h: mask.h,
                    original: mask.original,
                };
                for p in pixels.bytes.chunks_exact_mut(4) {
                    for c in 0..3 {
                        p[c] = ((((tint >> (c * 8)) & 255) * p[3] as u32 + 127) / 255) as u8;
                    }
                }
                let Ok(bmp) = self.upload(&pixels) else {
                    return;
                };
                slot.insert(bmp);
            }
            unsafe {
                self.context.DrawBitmap(
                    &cache[&key],
                    Some(&bounds),
                    1.,
                    windows::Win32::Graphics::Direct2D::D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
                    None,
                    None,
                );
            }
        }
    }

    // O zoom altera só o retângulo de destino. A textura serve a todas as escalas.
    pub fn chalk(&self, x: f32, y: f32, id: usize, tint: u32) -> bool {
        self.chalk_alpha(x, y, id, tint, 1.)
    }
    // A opacidade varia sem criar novas texturas no cache.
    pub fn chalk_alpha(&self, x: f32, y: f32, id: usize, tint: u32, alpha: f32) -> bool {
        self.chalk_scaled(x,y,id,tint,alpha,1.)
    }
    // Reutiliza a textura original em tamanhos diferentes.
    pub fn chalk_scaled(&self,x:f32,y:f32,id:usize,tint:u32,alpha:f32,fator:f32)->bool {
        let original=tint;
        let tint=self.ui(tint);
        let Some(bytes) = ART.get(id) else {
            return false;
        };
        let side = (match id {
            // As margens dos PNGs novos diferem. Ambos os sinais ocupam cerca de 20 px.
            7 => 40.,
            8 => 44.,
            18 => 44.,
            26 | 23 => 26.,
            _ => 28.,
        } * self.scale * fator)
            .round()
            .max(1.) as u32;
        let mut cache = self.chalk_cache.borrow_mut();
        // A logo mantém a arte original de cada tema, independente da tinta dos ícones.
        // Nas capas, a marca acompanha o contraste da miniatura.
        let marca_preta = id == 18 && (if fator==2. && matches!(tint,0|0xfefefe){tint==0}else{self.claro.get()});
        let key = (id, if id == 18 { u32::from(marca_preta) } else { tint });
        if let std::collections::hash_map::Entry::Vacant(entry) = cache.entry(key) {
            let arquivo: &[u8] = if marca_preta {
                include_bytes!("../../../recursos/logo/nexo_preto.png")
            } else {
                bytes
            };
            let Ok(mut pixels) = crate::media::decode(arquivo, if id == 18 { 192 } else { 128 }) else {
                return false;
            };
            if id != 18 {
                // BGRA pré-multiplicado. Os arquivos sem transparência usam luminância invertida.
                let opaque = pixels.bytes.chunks_exact(4).all(|p| p[3] == 255);
                for p in pixels.bytes.chunks_exact_mut(4) {
                    let a = if opaque {
                        255 - (p[0] as u32 * 19 + p[1] as u32 * 183 + p[2] as u32 * 54) / 256
                    } else {
                        p[3] as u32
                    };
                    for c in 0..3 {
                        p[c] = ((((tint >> (8 * c)) & 255) * a + 127) / 255) as u8;
                    }
                    p[3] = a as u8;
                }
            }
            let Ok(bitmap) = self.upload(&pixels) else {
                return false;
            };
            entry.insert(bitmap);
            // Aproveita o canal alfa já decodificado para preparar a tinta do outro tema.
            let outra=if self.claro.get(){original}else{Self::tom_claro(original)};
            if id!=18 && outra!=tint {
                if let std::collections::hash_map::Entry::Vacant(destino)=cache.entry((id,outra)) {
                    for p in pixels.bytes.chunks_exact_mut(4) {
                        let nivel=((outra & 255)*p[3] as u32+127)/255;
                        p[..3].fill(nivel as u8);
                    }
                    if let Ok(b)=self.upload(&pixels) { destino.insert(b); }
                }
            }
        }
        let align = |c: f32| (c * self.scale - side as f32 / 2.).round() / self.scale;
        let size = side as f32 / self.scale;
        // O filtro do Direct2D reduz o desenho mantendo a cobertura dos traços finos.
        let bounds = rect(align(x), align(y), size, size);
        unsafe {
            use windows::Win32::Graphics::Direct2D::D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC;
            self.context.DrawBitmap(&cache[&key], Some(&bounds), alpha,
                D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None);
        }
        true
    }

    // Desenha o símbolo solicitado na escala da interface.
    pub fn icon(&self, x: f32, y: f32, id: usize, tint: u32) {
        // Os ícones que ainda não foram fornecidos conservam o contorno vetorial.
        let paint = match tint {
            0x111111 | 0xff5757 | 0x909090 => tint,
            0x676767 => 0x909090,
            _ => 0xf5f5f5,
        };
        if id != 21 {
            let art = match id {
                16 => 21,
                17 => 22,
                18 => 19,
                19 => 27,
                20 => 16,
                22 => 17,
                23 => 20,
                _ => id,
            };
            self.chalk(x, y, art, paint);
            return;
        }
        let Some((style, paths)) = self.icons.get_or_init(|| shapes(self).ok()) else {
            return;
        };
        let (matrix, width) = icon_box(x, y, self.scale);
        unsafe {
            let mut old = Matrix3x2::default();
            self.context.GetTransform(&mut old);
            self.context.SetTransform(&matrix);
            self.brush.SetColor(&rgb(tint));
            if let Some(path) = id.checked_sub(21).and_then(|k| paths.get(k)) {
                self.context.DrawGeometry(path, &self.brush, width, style);
            }
            self.context.SetTransform(&old);
        }
    }
}

#[test]
// Teste de regressão de ícones vetoriais locais com verificação das condições esperadas.
fn icon_grid_is_square_and_aligned() {
    for dpi in [1., 1.25, 1.5, 2.] {
        let (m, w) = icon_box(43., 297.5, dpi);
        assert_eq!(m.M11, m.M22);
        assert_eq!((m.M11 * 24. * dpi).fract(), 0.);
        for center in [m.M31, m.M32] {
            let edge = (center - w * m.M11 / 2.) * dpi;
            assert!((edge - edge.round()).abs() < 0.0001);
        }
    }
}
