// Desenho das camadas do quadro.
use super::*;
use windows_numerics::Matrix3x2;
impl Graphics {
    // Transforma só o conteúdo local. Pinos, cordas e barras voltam aos eixos da tela.
    pub(super) fn oriented(&self, f: Frame, draw: impl FnOnce()) {
        if f.sin == 0. && f.cos == 1. {
            draw();
            return;
        }
        let offset = f.center - f.turn(f.center);
        unsafe {
            let mut old = Matrix3x2::default();
            self.context.GetTransform(&mut old);
            self.context.SetTransform(&Matrix3x2 {
                M11: f.cos as _,
                M12: f.sin as _,
                M21: -f.sin as _,
                M22: f.cos as _,
                M31: offset.x as _,
                M32: offset.y as _,
            });
            draw();
            self.context.SetTransform(&old);
        }
    }
}
impl App {
    // Dicas com doze pontos de margem por lado, sempre dentro da janela.
    pub(super) fn draw_hint(&self, label: &str, anchor: BoxF, top: f32) {
        self.draw_hint_panel(label, anchor, top, self.settings.grain);
    }

    fn draw_hint_panel(&self, label: &str, anchor: BoxF, top: f32, grain: bool) {
        if !self.settings.tips {return}
        let view = self.view();
        // Nas dicas curtas, a mesma tecla em relevo separa o comando do atalho.
        let (texto, tecla) = label.rsplit_once(" · ")
            .filter(|(_, k)| k.len() == 1 || k.starts_with("Ctrl+") || k.starts_with("Shift+")
                || matches!(*k, "Delete" | "Esc" | "F11" | "Backspace"))
            .unwrap_or((label, ""));
        let k = if tecla.is_empty() { 0. } else { self.theme.hint_width(tecla).unwrap_or(40.) };
        let width = (self.theme.hint_width(texto).unwrap_or(304.) + k)
            .min((view.x as f32 - 16.).max(1.));
        let left = if anchor.right == anchor.left {
            anchor.left
        } else {
            (anchor.left + anchor.right - width) / 2.
        };
        let x = left.clamp(8., (view.x as f32 - width - 8.).max(8.));
        let y = if top + 40. > view.y as f32 { anchor.top - 40. } else { top };
        // Alinha o centro da dica à grade de pixels da interface.
        let scale = self.graphics.scale;
        let bounds = rect((x * scale).round() / scale, (y.max(8.) * scale).round() / scale, width, 32.);
        self.graphics.panel(bounds, grain);
        if k > 0. && k + 20. < width {
            self.tecla_dica(rect(bounds.right - k - 6., bounds.top + 4., k, 24.), tecla);
            self.theme.text(&self.graphics, texto, BoxF { right: bounds.right - k - 3., ..bounds }, 6, 0xffffff);
        } else {
            self.theme.text(&self.graphics, label, bounds, 6, 0xffffff);
        }
    }

    // Desenha o quadro ou a biblioteca e apresenta a cena.
    // A tela inicial e o quadro usam as mesmas cores, chaves e transições.
    pub(super) fn desenhar_configuracoes(&self) {
        let g = &self.graphics;
        let grain = self.settings.grain;
        let alturas=self.alturas_secoes();
        let r=self.painel_altura(self.altura_base()+alturas.iter().sum::<f32>());
        let k = self.menu_factor() as f32;
        let mut old = Matrix3x2::default();
        unsafe {
            g.context.GetTransform(&mut old);
            g.context.SetTransform(&Matrix3x2 { M11: k, M22: k, M31: self.deslocamento_config(), ..Default::default() });
        }
        if self.ponteiro.aberto {
            {let _anim=self.expandir(abertura::Painel::Cursor,self.settings_rect()); self.desenhar_ponteiro();}
            unsafe {g.context.SetTransform(&old);} return;}
        let anim=self.expandir(abertura::Painel::Config,r);
        g.panel(r, grain);
        let hover=if self.modal() || self.busy() {Point::new(-1.,-1.)}else{self.local_config(self.cursor)};
        // Uma subopção inativa conserva a posição salva, mas tem menos contraste que "desligado".
        let texto_inativo = if self.settings.claro { 0x858585 } else { 0x787878 };
        // O botão de exportação fica fora do recorte rolável.
        unsafe {g.context.PushAxisAlignedClip(&rect(r.left,r.top+6.,316.,self.fim_opcoes(r)-r.top-6.),windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_ALIASED);}
        let y=|linha:usize|r.top+24.+36.*linha as f32-self.menu_scroll;
        let t=&self.theme;
        t.text(g,"Configurações",rect(98.,y(0)-18.,240.,36.),1,0xffffff);

        let s=&self.settings;
        let alvo=self.opcao_em(hover);
        let mut topo=y(1);
        for (k,(_,nome)) in [(1,"Aparência"),(8,"Comportamento"),(12,"Integrações e arquivos")].into_iter().enumerate() {
            let centro=topo;
            topo+=36.+alturas[k];
            // Gira no espaço do painel, preservando a escala congelada durante o zoom.
            let mut painel=Matrix3x2::default();
            unsafe {
                g.context.GetTransform(&mut painel);
                if self.settings.categorias[k] {
                    g.context.SetTransform(&Matrix3x2{M11:-painel.M11,M22:-painel.M22,
                        M31:painel.M31+720.*painel.M11,M32:2.*centro*painel.M22,..Default::default()});
                }
            }
            g.chalk_scaled(360.,centro,31,0xbdbdbd,0.9,0.85);
            unsafe {g.context.SetTransform(&painel);}
            g.fill(rect(96.,centro-16.,284.,1.),rgb(g.ui(0x262626)));
            t.text(g,nome,rect(98.,centro-15.,280.,34.),4,0xbdbdbd);
            if alturas[k]<=0. {continue}
            // Limita o desenho da seção até a próxima divisória.
            unsafe {g.context.PushAxisAlignedClip(&rect(r.left,centro+18.,316.,alturas[k]),windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_ALIASED);}
            let linha=|i:usize|{
                let id=Self::OPCOES[i];
                self.itens_secao(k).iter().position(|&item| item==id).map(|j|centro+36.*(j+1) as f32)
            };
        for (i,nome,on) in [
            (13,"Cursor personalizado",s.cursor_personalizado),(11,"Tema claro",s.claro),(1,"Granulação",s.grain),
            (8,"Transparência ao passar",s.fade),(2,"Física do barbante",s.physics),
            (10,"Dicas dos controles",s.tips),(12,"Dicas animadas",s.dicas_animadas && s.animacoes),(14,"Animações",s.animacoes),(3,"Discord Rich Presence",s.discord),
            (4,"Mostrar nome no Discord",s.discord_title),(5,"Associar arquivos .nexo",self.associated)
        ] {
            let Some(cy)=linha(i) else {continue};
            let (nome,on) = if i==2 && self.config_inicio() {
                ("Inverter botão de fechar o Nexo",s.fechar_direita)
            } else { (nome,on) };
            let ativo=(i!=4 || s.discord) && (i!=12 || (s.tips && s.animacoes));
            if ativo && alvo==Some(i) && !(i==13 && s.cursor_personalizado) {
                if i==3 && (290.0..332.0).contains(&hover.x) {
                    g.hover_round(rect(295.,cy-16.,32.,32.));
                } else {g.hover_round(rect(88.,cy-16.,300.,32.));}
            }
            if i==13 && s.cursor_personalizado {
                let sobre=alvo==Some(i) && (290.0..332.0).contains(&hover.x);
                if sobre {g.hover_round(rect(295.,cy-16.,32.,32.));}
                let fundo=if sobre {0x303030}else{0x101010};
                let n=s.cursor_icone.min(11);
                let x=match n {11=>308.,5=>306.,_=>303.};
                self.paint_pointer(x,cy-7.,n,s.cursor_cor,1.18,g.ui(fundo));
            }
            if i==3 {g.chalk(311.,cy,37,0xffffff);}
            let pos=if i==14 {on as u8 as f32}else{self.posicao_opcao(if i==12{15}else{i},on as u8 as f32)};
            t.text(g,nome,rect(98.,cy-18.,218.,36.),0,if ativo{0xe5e5e5}else{texto_inativo});
            let (trilha, botao) = match (s.claro, ativo) {
                (true, false) => (0xe4e4e4, 0xfafafa),
                (false, false) => (0x353535, 0x787878),
                (true, true) => (0xc2c2c2 - (pos*160.).round() as u32*0x010101, 0xffffff),
                (false, true) => ((53.+187.*pos).round() as u32*0x010101, if pos<0.35 {0xbdbdbd} else {0x161616}),
            };
            g.round_raw(rect(342.,cy-9.,36.,18.),9.,trilha,0);
            g.dot(351.+18.*pos,cy,6.,botao);
        }
        for (i,nome,valor) in [(7,"Zoom da interface",(self.ui_scale*100.).round() as u32),(9,"Intensidade",s.intensity as u32)] {
            let Some(cy)=linha(i) else {continue};
            let ativo=i!=9 || s.fade;
            let cor=if ativo {0xe5e5e5}else{texto_inativo};
            t.text(g,nome,rect(98.,cy-18.,170.,36.),0,cor);
            if ativo && alvo==Some(i) && (272.0..380.0).contains(&hover.x) {
                let (x,w)=if hover.x<302. {(272.,30.)} else if hover.x<350. {(302.,48.)} else {(350.,30.)};
                g.hover_round(rect(x,cy-15.,w,30.));
            }
            for (x,icone) in [(287.,8),(365.,7)] {
                g.icon(x,cy,icone,if ativo {0xffffff} else if s.claro {0xadadad} else {0x676767});
            }
            t.text(g,&format!("{valor}%"),rect(302.,cy-18.,48.,36.),6,cor);
        }
        if let Some(cy)=linha(0) {
        t.text(g,"Fundo",rect(98.,cy-18.,74.,36.),0,0xe5e5e5);
        for n in 0..2 {
            let b=rect(174.+34.*n as f32,cy-16.,32.,32.);
            let x=b.left+16.;
            let borda=if inside(hover,b) && (n==0 || s.grid){0x999999}else{0x707070};
            if n==0 {
                g.dot(x,cy,10.,borda);
                g.dot(x,cy,9.,self.cor_quadro(0).rgb);
            } else {
                g.round_raw(rect(x-8.,cy-8.,16.,16.),4.,self.cor_quadro(1).rgb,borda);
                if !s.grid {
                    let cor=ponteiro::readable_ink(self.cor_quadro(1).rgb);
                    g.line(Point::new((x-5.) as _,(cy+5.) as _),Point::new((x+5.) as _,(cy-5.) as _),rgb(cor),1.3);
                }
            }
        }
        // Três amostras sobre uma única trilha, com seleção deslizante.
        let pos=self.posicao_opcao(0,self.modo_grade() as f32);
        g.round(rect(254.,cy-17.,126.,34.),17.,0x242424,0);
        g.dot(271.+46.*pos,cy,15.,if s.claro {0xffffff}else{0x525252});
        for n in 0..3 {
            let x=271.+46.*n as f32;
            let cor=rgb(g.ui(if n==self.modo_grade() || (alvo==Some(0) && ((hover.x-254.)/42.) as usize==n && (254.0..380.0).contains(&hover.x)) {0xffffff}else{0xbdbdbd}));
            let p=|a:f32,b:f32| Point::new((x+a) as _,(cy+b) as _);
            match n {
                0=>for d in [-5.,5.] {g.line(p(-5.,d),p(5.,-d),cor,1.6);},
                1=>for a in [-5.,0.,5.] {for b in [-5.,0.,5.] {g.fill(rect(x+a-1.,cy+b-1.,2.,2.),cor);}},
                _=>for d in [-3.,3.] {g.line(p(d,-7.),p(d,7.),cor,1.3);g.line(p(-7.,d),p(7.,d),cor,1.3);}
            }
        }
        }
        unsafe {g.context.PopAxisAlignedClip();}
        }
        unsafe {g.context.PopAxisAlignedClip();}
        if !self.config_inicio() {
        let cy=r.bottom-60.;
        g.fill(rect(96.,cy-18.,284.,1.),rgb(g.ui(0x262626)));
        let cor=if self.board().images.is_empty(){0x676767}else{0xffffff};
        if alvo==Some(6) && !self.board().images.is_empty() {g.hover_round(rect(88.,cy-16.,300.,32.));}
        t.text(g,"Exportar imagem",rect(98.,cy-18.,208.,36.),0,cor);
        g.icon(360.,cy,16,cor);
        }
        g.fill(rect(96.,r.bottom-42.,284.,1.),rgb(g.ui(0x262626)));
        self.desenhar_feedback(Self::botao_feedback(r,self.menu_scroll),hover);
        drop(anim);
        unsafe { g.context.SetTransform(&old); }
    }
    pub fn draw(&self) {
        let g = &self.graphics;
        let v = self.view();
        if v.x <= 0.0 || v.y <= 0.0 {
            return;
        }
        let white = color(0.96, 0.96, 0.96, 1.0);

        if self.home() && self.path.as_os_str().is_empty() {
            self.draw_library();
            return;
        }
        g.begin();
        // Fundo e grade pertencem ao editor. O PNG conserva o fundo preto.
        let (fundo,grade)=(self.cor_quadro(0),self.cor_quadro(1));
        if !self.offscreen && fundo.rgb!=0 {
            let mut cor=rgb(fundo.rgb);
            cor.a=fundo.alpha;
            g.fill(rect(0.,0.,v.x as _,v.y as _),cor);
        }
        if self.settings.grid && !self.offscreen {
            let mut tinta=rgb(grade.rgb);
            tinta.a=grade.alpha;
            let step=self.passo_grade()*self.logical_camera().zoom;
            let o = self.screen(Point::default());
            let mut y = o.y.rem_euclid(step);
            if self.settings.linhas {
                let mut x=o.x.rem_euclid(step);
                while x<v.x {
                    g.fill(rect(x.floor() as _,0.,1.,v.y as _),tinta);
                    x+=step;
                }
            }
            while y < v.y {
                if self.settings.linhas {
                    g.fill(rect(0.,y.floor() as _,v.x as _,1.),tinta);
                    y+=step;
                    continue
                }
                let mut x = o.x.rem_euclid(step);
                while x < v.x {
                    g.fill(
                        rect(x.floor() as f32, y.floor() as f32, 2., 2.),
                        tinta,
                    );
                    x += step;
                }
                y += step;
            }
        }
        let group_frame = groups::frame(self.board(), &self.selected);
        for image in &self.board().images {
            if self.cropper.is_some_and(|c| c.id == image.id) {
                continue;
            }
            let (p, s) = self.image_bounds(image);
            let frame = Frame::new(p, s, image.angle());
            if !image.shape.is_some_and(|s| self.offscreen || s.bend.is_some()) && !frame.intersects(Point::default(), v)
            {
                continue;
            }
            let bounds = rect(p.x as f32, p.y as f32, s.x as f32, s.y as f32);
            g.oriented(frame, || {
                if let Some(d) = &image.drawing {
                    let _ = d.render(g, p, s, image.opacity);
                } else if let Some(f) = image.shape {
                    self.draw_vector(f, p, s, image.opacity, self.camera.zoom / self.ui_scale);
                } else if image.text.is_some() && image.asset==0 {
                    self.draw_text_box(image, bounds);
                } else if let Some(bitmap) = self.bitmaps.get(&image.asset) {
                    // A exportação e o recorte trabalham sempre com a imagem de origem.
                    let pic = if self.offscreen { bitmap }
                    else if self.tween.is_some() { self.detail.durante_zoom(image, s*g.scale as f64, bitmap) }
                    else { self.detail.choose(image, s*g.scale as f64, bitmap) };
                    g.photo(pic, self.moldura_foto(image,bounds), image.opacity, image.crop, image.raio_visivel());
                    if image.polaroid(){self.draw_text_box(image,bounds);}
                }
                if self.selected.contains(&image.id)
                    && (self.selected_line().is_none() || image.shape.is_some_and(|f| f.bend.is_some()))
                    && group_frame.is_none()
                {
                    // A moldura envolve a curva sem alterar o espaço das alças.
                    let caixa = if image.shape.is_some_and(|f| f.bend.is_some()) {
                        let curva = self.screen_frame(image);
                        area(curva.center - curva.half, curva.center + curva.half)
                    } else { bounds };
                    g.outline(caixa, rgb(0xa8c7ed), 1.);
                }
            });
        }
        // Prévia no mesmo plano do elemento definitivo, antes das conexões.
        if let Some(Gesture::Draw { points, ink, width }) = &self.gesture {
            let (p, s, d) = self.amostrar_traco(points, *ink, *width);
            let _ = d.render(g, self.screen(p), s * (self.camera.zoom / self.ui_scale), 1.);
        }
        if let Some(Gesture::TextBox(start)) = self.gesture && self.arraste_texto(start, self.cursor) {
            g.outline(area(start, self.cursor), rgb(0xa8c7ed), 1.);
        }
        if let Some(Gesture::Marquee { start, .. }) = self.gesture {
            let r = area(start, self.cursor);
            let cor=self.settings.cursor_personalizado.then(||rgb(self.settings.cursor_cor));
            let mut preenchimento=cor.unwrap_or(color(0.4,0.65,1.,1.));
            preenchimento.a=0.11;
            g.fill(r,preenchimento);
            g.outline(r,cor.unwrap_or(rgb(0xb4d6ff)),1.);
        }
        if self.cropping() {
            self.crop_overlay();
        } else if let Some((id, a, b)) = self.selected_line() {
            let m = self.line_middle(id,a,b);
            g.dot(m.x as _, m.y as _, 6., 0xffffff);
            g.dot(m.x as _, m.y as _, 3.5, 0x202020);
            for q in [a, b] {
                g.dot(q.x as _, q.y as _, 5., 0xffffff);
            }
        } else if self.popup != 1 && let Some(r) = self.selection_rect() {
            let frame = self.single_frame().map(|(_, f)| f).unwrap_or(Frame::new(
                Point::default(),
                Point::default(),
                0.,
            ));
            g.oriented(frame, || {
                g.outline(r, if self.settings.cursor_personalizado {rgb(self.settings.cursor_cor)}else{white}, 1.3);
                if self.frozen_size() {
                    return;
                }
                if self.selected.len() == 1
                    && self
                        .selected
                        .first()
                        .and_then(|id| self.board().image(*id))
                        .and_then(|i| i.text.as_ref())
                        .is_some_and(|t| t.auto_size != 0)
                {
                    for x in [r.left, r.right] {
                        g.round(
                            rect(x - 3., (r.top + r.bottom) / 2. - 6., 6., 12.),
                            2.,
                            0xffffff,
                            0x405066,
                        );
                    }
                }
                for q in corners(r) {
                    g.round(
                        rect(q.x as f32 - 4., q.y as f32 - 4., 8., 8.),
                        2.,
                        0xffffff,
                        0x405066,
                    );
                }
            });
            if let Some((_, _, knob)) = self.radius_handle() {
                g.dot(knob.x as _, knob.y as _, 6., 0xffffff);
                g.dot(knob.x as _, knob.y as _, 3.5, 0x202020);
            }
            if let Some((_, top, knob)) = self.rotation_handle() {
                g.line(top, knob, white, 1.25);
                g.dot(knob.x as _, knob.y as _, 6., 0xffffff);
                g.dot(knob.x as _, knob.y as _, 4., 0x171717);
            }
        }
        let anchors = self.anchors();
        self.draw_connections(&anchors);
        let origem=if let Some(Gesture::Connect(id))=self.gesture {Some(id)}
            else if self.tool==Tool::Cord {self.origem_corda} else {None};
        let ponto=|id:Id|anchors.get(&id).copied().or_else(||self.previa_ancora(id));
        if let Some(id)=origem && let Some(anchor)=ponto(id)
        {
            let target = self
                .alvo_corda(self.cursor)
                .and_then(ponto)
                .unwrap_or(self.cursor);
            // Mostra cada ligação antes de soltar o botão.
            if !self.pinos_area.is_empty() {
                for id in &self.pinos_area { if let Some(inicio)=ponto(*id) {g.line(inicio,target,white,1.5);} }
            } else if self.selected.len() > 1 {
                for origem in &self.selected {
                    if let Some(inicio) = ponto(*origem) {
                        g.line(inicio, target, white, 1.5);
                    }
                }
            } else {
                g.line(anchor, target, white, 1.5);
            }
        }
        let hovered = self.hover_pin();
        for image in &self.board().images {
            for (id, pin) in image.pinos() {
                let anchor = anchors[&id];
                let size = pin.size * (self.camera.zoom / self.ui_scale);
                if !hit(anchor, -size, -size, v.x + size * 2.0, v.y + size * 2.0) {
                    continue;
                }
                let scale = size / Pin::WIDTH;
                let origin = anchor - Pin::NECK * scale;
                let tip = origin + Pin::TIP * scale;
                let opacity = pin.opacity
                    * if hovered == Some(id) {
                        1.-self.settings.intensity.min(100) as f32/100.
                    } else {
                        self.hover.borrow().pin_alpha(image.id, tip)
                    };
                let bounds = rect(
                    origin.x as f32,
                    origin.y as f32,
                    size as f32,
                    (Pin::HEIGHT * scale) as f32,
                );
                g.bitmap(&self.tinted_pin(pin.color), bounds, opacity);
            }
        }
        if self.offscreen {
            return;
        }
        if let Some(Selection::Cord(id)) = self.selection
            && let Some((a, b)) = self.endpoints(id)
        {
            for p in [a, b] {
                g.outline(
                    rect((p.x - 6.0) as f32, (p.y - 6.0) as f32, 12.0, 12.0),
                    white,
                    1.5,
                );
            }
        }
        // Identifica a proteção na seleção e oferece desbloqueio ao lado da barra.
        if let Some(b) = self.unlock_box() {
            g.panel(b, self.settings.grain);
            g.icon(b.left + 20., b.top + 20., 21, 0xffffff);
            for i in self
                .board()
                .images
                .iter()
                .filter(|i| i.locked && self.selected.contains(&i.id))
            {
                let f = self.screen_frame(i);
                let p = f.center + f.turn(Point::new(f.half.x, -f.half.y));
                g.round(
                    rect(p.x as f32 - 14., p.y as f32 - 14., 28., 28.),
                    6.,
                    0x242424,
                    0x555555,
                );
                g.icon(p.x as _, p.y as _, 21, 0xffffff);
            }
        }
        g.claro.set(self.settings.claro && !self.offscreen);
        self.draw_vector_bar();
        self.draw_vector_color();
        // A barra da nota não deve cobrir a posição inferior do pino.
        if self.popup != 1 { self.draw_note_bar(); self.desenhar_coletiva(); }
        if !self.cropping() {
            self.draw_styles();
        }
        if !self.focus && !self.cropping() {
            self.draw_top();
            let y = self.sidebar();
            let grain = self.settings.grain;
            g.panel(rect(16., y, 54., self.step_tool() * 12. + 14.), grain);
            self.pen_panel();
            for i in 0..12 {
                let cell = y + 6. + i as f32 * self.step_tool();
                let top = cell + self.step_tool() / 2. - 21.;
                let r = rect(23., cell, 40., self.step_tool() - 2.);
                let hover = !self.modal() && !self.busy() && inside(self.cursor, r);
                if i == self.tool as usize || i == 11 && self.menu || hover {
                    g.round(r, 7., if hover { 0x242424 } else { 0x313131 }, 0);
                }
                // Mesma grade e espessura para os contornos laterais.
                if i == 9 || i == 10 {
                    g.chalk(43., top + 20., if i == 9 { 26 } else { 23 }, 0xf5f5f5);
                } else {
                    g.icon(
                        43.,
                        top + 20.,
                        [0, 1, 2, 3, 13, 12, 14, 15, 23, 0, 0, 10][i],
                        0xf5f5f5,
                    );
                }
                if hover && self.tip.visible && self.settings.tips && self.exemplo.is_none() && !self.menu && !self.cord_menu && self.popup==0 && !self.modal() {
                    let key = ["Selecionar · V", "Mover quadro · H", "Pino · P", "Conectar pinos · C", "Texto · T", "Nota · N", "Linha · L", "Seta · A", "Caneta · B", "Marca-texto · Shift+B", "Borracha · E", "Configurações"][i];
                    // A dica de atalho acompanha o acabamento da barra lateral.
                    self.draw_hint_panel(key, rect(79., top, 0., 40.), top + 4., self.settings.grain);
                }
            }
            let x = v.x as f32 - 224.;
            let h = v.y as f32 - 62.;
            g.panel(rect(x, h, 205., 44.), grain);
            g.icon(x + 24., h + 22., 9, 0xffffff);
            g.fill(rect(x + 49., h + 10., 1., 24.), rgb(g.ui(0x262626)));
            g.icon(x + 76., h + 22., 8, 0xffffff);
            g.icon(x + 181., h + 22., 7, 0xffffff);
            self.theme.text(
                g,
                &format!("{:.0}%", self.camera.zoom * 100.),
                rect(x + 100., h, 58., 44.),
                6,
                0xffffff,
            );
        }
        let y = self.sidebar();
        let grain = self.settings.grain;
        if self.menu { self.desenhar_configuracoes(); }

        if self.cord_menu {
            // Alterna o tipo de corda.
            let top = y + 108.;
            let _anim=self.expandir(abertura::Painel::Cordas,rect(80.,top,195.,92.));
            g.panel(rect(80., top, 195., 92.), grain);
            for (i, title) in ["Barbante", "Linha simples"].iter().enumerate() {
                let yy = top + 6. + i as f32 * 40.;
                if (i == 0) == self.settings.rope {
                    g.round(rect(86., yy, 183., 40.), 6., 0x2b2b2b, 0);
                }
                if i == 0 {
                    self.fiber(
                        &[
                            Point::new(98., yy as f64 + 17.),
                            Point::new(114., yy as f64 + 23.),
                            Point::new(130., yy as f64 + 17.),
                        ],
                        6.,
                        0xe2272b,
                    );
                } else {
                    g.fill(rect(98., yy + 19., 32., 2.), rgb(g.ui(0xededed)));
                }
                self.theme
                    .text(g, title, rect(146., yy, 121., 40.), 0, 0xffffff);
            }
        }
        if let Some(Gesture::Rotate { id, .. }) = self.gesture
            && let Some(i) = self.board().image(id)
        {
            let x = (self.cursor.x + 16.).clamp(0., (v.x - 74.).max(0.)) as f32;
            let y = (self.cursor.y - 40.).clamp(0., (v.y - 32.).max(0.)) as f32;
            g.round(rect(x, y, 70., 30.), 7., 0x191919, 0x444444);
            self.theme.text(
                g,
                &format!(
                    "{}°",
                    (if self.selected.len() > 1 {
                        i.group_angle
                    } else {
                        i.angle()
                    })
                    .round() as i32
                ),
                rect(x + 10., y, 60., 30.),
                1,
                0xffffff,
            );
        }
        drop(anchors);
        self.draw_toolbar();
        self.overlay();
        self.draw_pins_panel();
        self.draw_picker();
        self.desenhar_aviso();
        self.mostrar_exemplo();
        g.revelar(if self.transicoes[11].1.start.is_some(){self.transicoes[11].1.amount()}else{1.});
        self.transicao_saida();
        self.draw_feedback();
        self.draw_local_pointer();
        if let Err(error) = g.finish() {
            eprintln!("{error:#}");
        }
        #[cfg(test)]
        crate::window::drag_bench::presented();
    }
}
