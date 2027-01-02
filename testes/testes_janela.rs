//! Testes com janela real. Executar individualmente em um desktop Windows.
use super::*;
use windows::{
    Win32::{System::Com::*, UI::WindowsAndMessaging::*},
    core::w,
};

// Aguarda as operações de teste com limite de tempo.
fn aguardar_operacoes(app: &mut App) {
    let start = Instant::now();
    while app.busy() {
        app.status_changed();
        assert!(start.elapsed().as_secs() < 10);
        std::thread::sleep(std::time::Duration::from_millis(8));
    }
}

// Nas operações comuns, qualquer aviso inesperado segue sendo uma falha.
fn wait_for_io(app: &mut App) {
    aguardar_operacoes(app);
    assert!(app.message.is_none(), "{:?}", app.message);
}

#[test]
#[ignore = "requer desktop Windows"]
fn coletivo110() -> Result<()> {
    with_window(|a| {
        let p=Point::new;
        let [x,y]=[240.,580.].map(|x|{
            a.create_note(p(x,200.));
            let id=a.writing.as_ref().unwrap().id;
            a.finish_edit();
            id
        });
        let z=a.editor.board.add_pin(a.world(p(940.,300.)));
        a.select_only(x);
        let q=p(650.,260.);
        a.start_left(q,true,false);a.finish_gesture(q);
        assert_eq!(a.selected,[x,y].into());
        a.start_left(q,true,false);a.finish_gesture(q);
        assert_eq!(a.selected,[x].into());
        a.pick_unit(y,true);
        let antes=a.board().clone();
        let b=a.bounds().unwrap();
        let acao=p(((b.left+b.right)*0.5) as f64-21.,b.bottom as f64+30.);
        assert!(a.clique_coletivo(acao));
        for id in [x,y] {assert_eq!(a.board().image(id).unwrap().text.as_ref().unwrap().note,3);}
        a.undo();
        assert_eq!(&antes,a.board());
        a.select_group([x,y,z].into());
        let ink=crate::model::Ink{rgb:0x8833aa,alpha:0.4};
        a.open_picker(rect(70.,240.,40.,40.),ink,picker::Target::Coletivo);
        let r=a.picker.as_ref().unwrap().r;
        a.picker_click(p(r.left as f64+65.,r.top as f64-62.));
        a.draw_preview();
        assert_eq!(&antes,a.board());
        a.picker_char(13);
        for id in [x,y] {
            assert_eq!(a.board().image(id).unwrap().text.as_ref().unwrap().background.rgb,notes::PALETTE[1]);
        }
        assert_eq!(a.board().image(z).unwrap().pin.as_ref().unwrap().color,notes::PALETTE[1]);
        a.undo();
        assert_eq!(&antes,a.board());
        a.select_group([x,y].into());
        a.organize(71,false);
        a.pick_unit(x,true);
        assert!(a.selected.is_empty());
        a.pick_unit(x,true);
        assert_eq!(a.selected,[x,y].into());
        a.draw();
    })
}

#[test]
#[ignore = "requer desktop Windows"]
fn camadas110() -> Result<()> {
    with_window(|a| {
        let p=Point::new;
        let (inicio,fim)=(p(440.,330.),p(480.,370.));
        let pos=a.camera.center;
        assert!(a.iniciar_direita(inicio));
        a.move_cursor(fim,false);
        assert!(a.soltar_direita(fim));
        assert_eq!(a.screen(pos),a.view()/2.+p(40.,40.));
        a.camera.zoom=0.5;
        let pos=a.camera.center;
        a.navegar_seta(39,false);
        assert_eq!(a.camera.center-pos,p(96.,0.));
        a.navegar_seta(40,true);
        assert_eq!(a.camera.center-pos,p(96.,384.));
        let [um,dois,tres]=[3.,104.,201.].map(|x|a.editor.board.add_text(p(x,3.),crate::rich::RichText::new("teste")));
        a.select_group([um,dois].into());
        a.settings.linhas=false;
        let original=a.board().clone();
        a.navegar_seta(39,false);
        assert!((a.board().image(um).unwrap().position.x-56.).abs()<0.001);
        assert_eq!(a.board().image(dois).unwrap().position-a.board().image(um).unwrap().position,p(101.,0.));
        a.undo();
        assert_eq!(a.board(),&original);
        a.select_group([um,dois].into());
        for _ in 0..8 {a.layer_step(true);}
        assert_eq!(a.board().images.iter().map(|i|(i.id,i.camada)).collect::<Vec<_>>(),[(tres,3),(um,5),(dois,5)]);
        for _ in 0..8 {a.layer_step(false);}
        assert_eq!(a.board().images.iter().map(|i|(i.id,i.camada)).collect::<Vec<_>>(),[(um,1),(dois,1),(tres,3)]);
        a.undo();
        assert_eq!(a.board().image(um).unwrap().camada,2);
        a.redo();
        let fim=a.board().clone();
        let path=a.path.clone();
        a.nav_click(p(40.,38.),false);
        wait_for_io(a);
        a.request_open(path);
        wait_for_io(a);
        assert_eq!(a.board(),&fim);
        a.draw();
    })
}

#[test]
#[ignore = "requer desktop Windows"]
fn conexoes110() -> Result<()> {
    with_window(|a| {
        let p=Point::new;
        for x in [305.,735.] {
            a.create_note(p(x,235.));
            a.finish_edit();
        }
        a.escape();
        let antes=a.board().clone();
        let clicar=|a:&mut App,q|{if a.start_left(q,false,false) {a.finish_gesture(q)}};
        let (u,v)=(p(360.,320.),p(850.,310.));
        a.tool_key(67);
        clicar(a,u);
        assert!(a.origem_corda.is_some() && !a.dragging());
        assert_eq!(a.board(),&antes);
        a.move_cursor(v,false);a.draw();
        a.escape();
        assert_eq!(a.board(),&antes);
        a.tool_key(67);
        clicar(a,u);clicar(a,v);
        assert_eq!(a.board().cords.len(),1);
        assert!(a.board().images.iter().all(|i|i.pin.is_some()));
        a.move_cursor(p(500.,520.),false);
        assert!(a.tool==Tool::Select);
        let depois=a.board().clone();
        let b=a.bar().unwrap().0;
        let corte=p(b.left as f64+20.,b.top as f64+20.);
        assert_eq!(a.hint_at(corte).unwrap().1,"Cortar corda");
        clicar(a,corte);
        assert!(a.board().cords.is_empty() && a.board().images.iter().all(|i|i.pin.is_some()));
        a.undo();assert_eq!(a.board(),&depois);
        // O histórico nunca reutiliza o identificador da corda removida.
        a.undo();
        assert_eq!(a.board().images,antes.images);
        assert_eq!(a.board().cords,antes.cords);
        assert_eq!(a.board().next_id,depois.next_id);
        a.redo();assert_eq!(a.board(),&depois);
    })
}

#[test]
#[ignore = "requer desktop Windows"]
fn arquivos150() -> Result<()> {
    with_window(|a| {
        let p=Point::new(380.,300.);
        let tmp=tempfile::tempdir_in("target").unwrap();
        let foto=tmp.path().join("Imagem ação.PNG");
        let esperado=include_bytes!("../recursos/nexo_pino.png");
        std::fs::write(&foto,esperado).unwrap();
        a.receber_arquivos(vec![foto.clone()],p);
        wait_for_io(a);
        let (origem,recorte)=a.foto_selecionada().unwrap();
        assert!(recorte.is_none());
        assert_eq!(&**origem,esperado);
        let dib=crate::clipboard::imagem_dib(&origem,None).unwrap();
        let refoto=crate::media::decode(&crate::clipboard::dib_to_bmp(&dib).unwrap(),8192).unwrap();
        let original=crate::media::decode(&origem,8192).unwrap();
        assert_eq!((refoto.w,refoto.h),(original.w,original.h));
        assert!(original.bytes.iter().zip(refoto.bytes.iter()).all(|(&x,&y)|x.abs_diff(y)<=1));
        let metade=crate::model::Crop{a:Point::default(),b:Point::new(0.5,1.)};
        let dib=crate::clipboard::imagem_dib(&origem,Some(metade)).unwrap();
        assert_eq!(dib.len(),124+original.h as usize*original.w.div_ceil(2) as usize*4);
        let path=a.path.clone();
        a.nav_click(Point::new(40.,38.),false);
        wait_for_io(a);
        assert!(a.home());
        a.receber_arquivos(vec![foto],p);
        wait_for_io(a);
        assert!(!a.home() && a.foto_selecionada().is_some());
        let arquivos=["Nota.nexo","Conexão.nexo"].map(|nome|{
            let out=tmp.path().join(nome);
            crate::storage::export_one(&path,&out,crate::model::Ink{rgb:0x123456,alpha:1.}).unwrap();
            out
        });
        a.receber_arquivos(arquivos.to_vec(),p);
        let t=Instant::now();
        while a.busy(){a.status_changed();assert!(t.elapsed().as_secs()<8);
            std::thread::sleep(std::time::Duration::from_millis(8));}
        assert!(a.home());
        assert_eq!(a.aviso.map(|(_, id)| id), Some(36));
        assert!(a.message.take().unwrap().contains("Importados: 2"));
        for item in &arquivos {
            assert!(item.is_file());
            let dest=a.library.folder.join(item.file_name().unwrap());
            assert!(dest.is_file());
            assert_eq!(a.fundo_salvo(&dest).rgb,0x123456);
        }
        a.receber_arquivos(arquivos.to_vec(),p);
        wait_for_io(a);
        assert!(a.modal());
        a.input_char(27);
        assert!(!a.modal() && !a.busy());
        // Comando antigo, confirmação válida e troca concorrente, sem acesso de escrita ao registro.
        use crate::window::autoriza_troca as ok;
        assert!(!ok("antigo","novo",true,None));
        assert!(ok("antigo","novo",true,Some("antigo")));
        assert!(!ok("terceiro","novo",true,Some("antigo")));
        assert!(!ok("antigo","novo",false,Some("antigo")));
        assert!(ok("novo","novo",false,None));
        a.confirmar_associacao(r#""Versão guardada\Nexo.exe" "%1""#.into());
        a.frame();
        assert!(a.modal());
        a.nav_click(Point::new(10.,185.),false);
        assert!(!a.modal());
        assert!(a.message.is_none());
    })
}

#[test]
#[ignore = "requer desktop Windows"]
fn inicio160() -> Result<()> {
    with_window(|a| {
        let p=Point::new;
        let centro=|r:BoxF|p(((r.left+r.right)/2.) as f64,((r.top+r.bottom)/2.) as f64);
        a.error("Exemplo de aviso");
        assert!(a.animando_aviso());
        a.frame();
        a.aviso=Some((Instant::now()-std::time::Duration::from_secs(7),16));
        assert!(a.status_changed());
        assert!(a.message.is_none());
        a.nav_click(p(40.,38.),false);
        wait_for_io(a);
        for claro in [false,true] {
            a.settings.claro=claro;
            let antigo=a.isqueiro();
            let gear=a.botao_inicio(0);
            assert!(gear.left-a.botao_inicio(1).right>=20.);
            assert_eq!(a.hint_at(centro(gear)).unwrap().1,"Configurações");
            assert!(a.nav_click(centro(gear),false));
            a.frame();
            assert!(a.library.configurando);
            let r=a.painel_inicio();
            assert!(r.left>0. && r.right<a.view().x as f32);
            let y = r.top+24.+36.*a.linha_menu(9).unwrap() as f32;
            assert!(a.nav_click(p((r.left+36.) as f64,y as f64),false));
            assert!(!a.library.configurando);
            assert_eq!(read_settings(&a.library.folder).fechar_direita,!claro);
            assert!((a.isqueiro().left-antigo.left).abs()>200.);
            assert_eq!(a.hint_at(centro(a.isqueiro())).unwrap().1,"Fechar o Nexo");
            assert!(a.nav_click(centro(a.botao_inicio(2)),false));
            assert!(a.cloud_open());
            a.frame();
            a.input_char(27);
            assert!(a.nav_click(centro(a.botao_inicio(1)),false));
            assert!(a.naming());
            a.input_char(27);
        }
        a.error("Erro temporário");
        a.frame();
        a.message=None;
    })
}

#[test]
#[ignore = "requer desktop Windows"]
fn feedback170() -> Result<()> {
    with_window(|a| {
        let centro=|r:BoxF|Point::new(((r.left+r.right)/2.) as _,((r.top+r.bottom)/2.) as _);
        let antes=a.board().clone();
        for cancelar in [true,false] {
            a.menu=true;
            let p=centro(App::botao_feedback(a.settings_rect(),0.))*a.menu_factor();
            assert_eq!(a.hint_at(p).unwrap().1,"Enviar feedback");
            a.start_left(p,false,false);
            assert!(a.modal() && !a.menu);
            a.frame();
            if cancelar {
                a.nav_click(Point::new(1.,1.),false);
                assert!(!a.modal() && a.open_url.is_none());
            } else {
                a.input_char(13);
                assert_eq!(a.open_url.take().as_deref(),Some("https://github.com/andrealvesjacintho/Nexo/issues/new"));
                assert_eq!(a.board(),&antes);
            }
        }
        a.nav_click(Point::new(40.,38.),false);
        wait_for_io(a);
        for confirmar in [false,true] {
            a.nav_click(centro(a.botao_inicio(0)),false);
            let p=centro(App::botao_feedback(a.painel_inicio(),0.));
            assert_eq!(a.hint_at(p).unwrap().1,"Enviar feedback");
            a.nav_click(p,false);
            a.frame();
            assert!(a.modal() && a.open_url.is_none());
            if confirmar {
                a.nav_click(a.view()/2.+Point::new(135.,51.),false);
                assert_eq!(a.open_url.take().as_deref(),Some("https://github.com/andrealvesjacintho/Nexo/issues/new"));
            } else {
                a.input_char(27);
                assert!(a.open_url.is_none());
            }
            assert!(!a.modal());
        }
    })
}

#[test]
#[ignore = "requer desktop Windows"]
fn dicas180() -> Result<()> {
    with_window(|a| {
        let centro=|a:&App,i:usize|Point::new(43.,(a.sidebar()+6.+(i as f32+0.5)*a.step_tool()) as _);
        let p0=centro(a,0);
        a.move_cursor(p0,false);
        a.frame();
        assert!(a.exemplo.is_none());
        std::thread::sleep(std::time::Duration::from_millis(520));
        a.status_changed();
        a.frame();
        assert!(a.exemplo.is_some());
        for i in 0..12 {
            a.move_cursor(centro(a,i),false);
            a.frame();
            if i == 11 {
                assert!(a.tip.visible && a.exemplo.is_none() && !a.proxima_cena());
                continue;
            }
            let demo=a.exemplo.as_mut().unwrap();
            assert_eq!(demo.id,i);
            assert!((75..=200).contains(&demo.quantidade));
            demo.inicio=Instant::now()-std::time::Duration::from_millis(1400);
            demo.atualizar(&a.graphics).unwrap();
            assert!(demo.indice>=56);
            assert!(a.poll_delay()<=25);
            a.frame();
        }
        a.move_cursor(Point::new(480.,190.),false);
        a.frame();
        assert!(a.exemplo.is_none());
        a.menu=true;
        a.settings.categorias[1]=true;
        let r=a.settings_rect();
        let ponto=Point::new(351.,(r.top+24.+36.*a.linha_menu(11).unwrap() as f32) as _)*a.menu_factor();
        assert_eq!(a.hint_at(ponto).unwrap().1,"Mostrar demonstrações nas ferramentas");
        a.controls(ponto);
        assert!(a.settings.tips && !a.settings.dicas_animadas);
        assert!(!read_settings(&a.library.folder).dicas_animadas);
        a.menu=false;
        a.move_cursor(p0,false);
        a.tip.visible=true;
        a.frame();
        assert!(a.exemplo.is_none());
        a.settings.dicas_animadas=true;
        a.frame();
        assert!(a.exemplo.is_some());
        a.leave_cursor();
        assert!(a.exemplo.is_none());
        a.settings.tips=false;
        a.move_cursor(p0,false);
        a.frame();
        assert!(a.exemplo.is_none());
    })
}

#[test]
#[ignore = "requer desktop Windows"]
fn ajuda190() -> Result<()> {
    with_window(|a| {
        let p=Point::new;
        a.nav_click(p(40.,38.),false);
        wait_for_io(a);
        a.settings.tips=false;
        a.settings.dicas_animadas=false;
        let guia=|a:&App,x:f64,y:f64| {
            let v=a.view();
            let k=((v.x-16.)/752.).min((v.y-16.)/500.).clamp(0.05,1.);
            p(v.x/2.+(x-376.)*k,v.y/2.+(y-250.)*k)
        };
        for z in [1.,1.5] {
            a.graphics.scale=z;
            a.settings.claro=z>1.;
            a.settings.fechar_direita=z>1.;
            let b=a.botao_inicio(3);
            assert!(b.right<a.botao_inicio(2).left && b.left>=0.);
            let pt=p((b.left+22.) as _,56.);
            assert_eq!(a.hint_at(pt).unwrap().1,"Ajuda");
            assert!(a.nav_click(pt,false));
            assert!(a.ajuda_aberta()&&a.modal());
            let mut total=0;
            for (i,&(_,ini,n)) in demos::GRUPOS.iter().enumerate(){
                assert_eq!(ini,total);
                let x = 16. + (i as f64 + 0.5) * 720. / demos::GRUPOS.len() as f64;
                a.nav_click(guia(a,x,81.),false);
                for j in 0..n {
                    assert_eq!(a.ajuda.unwrap().indice,ini+j);
                    a.frame();
                    let item=&demos::EXEMPLOS[ini+j];
                    assert!(!item.titulo.is_empty() && !item.dica.is_empty());
                    assert!(item.icone < 37 && !item.gif.is_empty());
                    let cena=a.exemplo.as_ref().unwrap();
                    assert_eq!(cena.id,ini+j);
                    assert!((75..=200).contains(&cena.quantidade));
                    assert!(a.poll_delay()<=25);
                    if j+1<n {a.tecla_ajuda(39);}
                }
                total+=n;
                a.tecla_ajuda(36);
                a.rolar_ajuda(guia(a,103.,210.),-120);
                let topo=a.ajuda.unwrap().topo;
                assert_eq!(topo,ini);
                assert_eq!(a.ajuda.unwrap().indice,ini+1);
                // A última opção da aba também recebe clique sem rolar a lista.
                a.nav_click(guia(a,80.,131.+(n-1) as f64*30.),false);
                assert_eq!(a.ajuda.unwrap().indice,ini+n-1);
                a.nav_click(guia(a,80.,132.),false);
                assert_eq!(a.ajuda.unwrap().indice,topo);
            }
            assert_eq!(total,demos::EXEMPLOS.len());
            assert_eq!((demos::GRUPOS.len(), demos::FERRAMENTAS, total), (5, 11, 23));
            let atual=a.ajuda.unwrap().indice;
            a.nav_click(guia(a,660.,462.),false);
            assert_eq!(a.ajuda.unwrap().indice,atual-1);
            a.nav_click(guia(a,710.,462.),false);
            assert_eq!(a.ajuda.unwrap().indice,atual);
            if z==1. {a.input_char(27)}else{a.nav_click(guia(a,717.,30.),false);}
            a.frame();
            assert!(!a.modal()&&a.exemplo.is_none()&&!a.busy()&&a.home());
        }
    })
}

// Executa o teste numa janela e biblioteca isoladas.
fn with_window(run: impl FnOnce(&mut App)) -> Result<()> {
    let dir = tempfile::tempdir_in("target")?;
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            w!("Nexo · verificação"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            20,
            20,
            1200,
            800,
            None,
            None,
            None,
            None,
        )?;
        let mut app = App::open(
            Graphics::new(hwnd, 1184, 761)?,
            dir.path().join("Teste.nexo"),
            dir.path().to_owned(),
        )?;
        wait_for_io(&mut app);
        run(&mut app);
        app.request_quit();
        wait_for_io(&mut app);
        drop(app);
        DestroyWindow(hwnd)?;
        CoUninitialize();
    }
    Ok(())
}

#[test]
#[ignore = "requer desktop Windows"]
// Teste de regressão de testes de janelas nativas com verificação das condições esperadas.
fn rename_undo_window() -> Result<()> {
    with_window(|app| {
        let bytes = include_bytes!("../recursos/nexo_pino.png").to_vec();
        let pos = Point::new(150., 150.);
        app.import_async(vec![], vec![bytes.clone()], pos);
        wait_for_io(app);
        assert_eq!(app.selected.len(), 1);
        app.delete();
        assert!(app.board().images.is_empty());
        app.settings.fundos.insert(App::chave_fundo(&app.path),crate::model::Ink{rgb:0xabcdef,alpha:1.});
        app.rename();
        for c in "Outro\r".encode_utf16() {
            app.input_char(c);
        }
        wait_for_io(app);
        assert!(app.path.ends_with("Outro.nexo"));
        assert_eq!(app.fundo_salvo(&app.path).rgb,0xabcdef);
        app.undo();
        let id = app.board().images[0].asset;
        assert!(app.bitmaps.contains_key(&id));
        let path = app.path.clone();
        app.nav_click(Point::new(40., 38.), false);
        wait_for_io(app);
        app.request_open(path);
        wait_for_io(app);
        assert_eq!(*app.assets[&id], bytes);
    })
}

#[test]
#[ignore = "medição com janela visível, executar em release"]
// Teste de regressão de testes de janelas nativas com verificação das condições esperadas.
fn bench_window() -> Result<()> {
    with_window(|app| {
        for (count, rope) in [(1000, false), (100, true), (500, true), (1000, true)] {
            app.editor = Editor::default();
            app.ropes.clear();
            let b = &mut app.editor.board;
            for i in 0..count {
                let x = ((i * 173) % 720) as f64 - 550.;
                let y = ((i * 241) % 530) as f64 - 260.;
                let a = b.add_pin(Point::new(x, y));
                let z = b.add_pin(Point::new(x + 380., y));
                b.connect(a, z).unwrap();
                let c = b.cords.last_mut().unwrap();
                c.rope = rope;
                c.width = 6.;
            }
            for i in &mut b.images {
                i.pin.as_mut().unwrap().size = 12.;
            }
            app.sync_ropes();
            if rope {
                assert_eq!(app.ropes.len(), count);
            }
            let mut ms = vec![];
            for frame in 0..70 {
                unsafe {
                    let mut msg = MSG::default();
                    while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                        let _ = DispatchMessageW(&msg);
                    }
                }
                let start = Instant::now();
                for pair in app.editor.board.images.chunks_exact_mut(2) {
                    pair[1].position.y = pair[0].position.y + 20. * (frame as f64 * 0.13).sin();
                }
                app.sync_ropes();
                for r in app.ropes.values_mut() {
                    r.step();
                }
                app.draw();
                if frame >= 10 {
                    ms.push(start.elapsed().as_secs_f64() * 1000.);
                }
            }
            ms.sort_by(f64::total_cmp);
            println!(
                "n={count} barbante={rope} mediana={:.3} ms p95={:.3} ms",
                ms[30], ms[56]
            );
        }
    })
}

#[test]
#[ignore = "requer desktop Windows"]
// Teste de regressão de testes de janelas nativas com verificação das condições esperadas.
fn library_actions_window() -> Result<()> {
    with_window(|app| {
        let click = |app: &mut App, x, y| {
            assert!(app.nav_click(Point::new(x, y), false));
            wait_for_io(app);
        };
        let type_in = |app: &mut App, text: &str| {
            for c in text.encode_utf16() {
                app.input_char(c);
            }
            wait_for_io(app);
        };
        let folder = app.library.folder.clone();
        click(app, 40., 38.);
        assert!(app.home());
        click(app, app.botao_inicio(1).left as f64 + 22., 50.);
        type_in(app, "Ação\r");
        let path = folder.join("Ação.nexo");
        assert_eq!(app.path, path);
        click(app, 40., 38.);
        click(app, 370., 337.);
        click(app, 270., 408.);
        app.frame();
        click(app, app.view().x / 2. - 174., app.view().y / 2. - 125.);
        assert_eq!(crate::storage::preview(&path).unwrap().0.emoji, "nexo:0");
        click(app, 370., 337.);
        click(app, 270., 443.);
        let pick = app.pick_cover().unwrap();
        app.cover(pick, PathBuf::from("../recursos/nexo_pino.png"));
        wait_for_io(app);
        assert!(!crate::storage::preview(&path).unwrap().0.bytes.is_empty());
        click(app, 370., 337.);
        click(app, 270., 478.);
        assert!(crate::storage::preview(&path).unwrap().0.bytes.is_empty());
        click(app, 370., 337.);
        app.settings.fundos.insert(App::chave_fundo(&path),crate::model::Ink{rgb:0xabcdef,alpha:1.});
        click(app, 270., 514.);
        assert_eq!(app.fundo_salvo(&folder.join("Ação - cópia.nexo")).rgb,0xabcdef);
        assert!(folder.join("Ação - cópia.nexo").exists());
        click(app, 370., 337.);
        click(app, 270., 549.);
        let source = app.pick_board_export().unwrap();
        let dir = tempfile::tempdir_in("target").unwrap();
        let target = dir.path().join("Exportado.nexo");
        app.export_board(source, target.clone());
        wait_for_io(app);
        assert!(target.is_file());
        assert!(crate::storage::export_one(&path, &target, crate::model::Ink{rgb:0,alpha:1.}).is_err());
        assert!(crate::storage::export_one(&path, &path, crate::model::Ink{rgb:0,alpha:1.}).is_err());
        assert_eq!(crate::storage::preview(&target).unwrap().1, crate::storage::preview(&path).unwrap().1);
        click(app, 370., 337.);
        click(app, 270., 584.);
        assert!(app.modal());
        type_in(app, "\x1b");
        assert!(path.exists());
        click(app, 370., 337.);
        click(app, 270., 584.);
        type_in(app, "\r");
        assert!(!path.exists());
        click(app, 180., 215.);
        assert!(!app.home());
    })
}

#[test]
#[ignore = "requer desktop Windows"]
// Teste de regressão de testes de janelas nativas com verificação das condições esperadas.
fn connections_and_selection_window() -> Result<()> {
    with_window(|app| {
        let gesture = |app: &mut App, a: Point, b: Point, shift: bool| {
            app.start_left(a, shift, false);
            app.move_cursor((a + b) / 2., shift);
            app.move_cursor(b, shift);
            app.finish_gesture(b);
        };
        let p = Point::new;
        let a = p(245., 175.);
        let b = p(620., 210.);
        let c = p(930., 500.);
        app.tool_key(80);
        for pos in [a, b, c] {
            gesture(app, pos, pos, false);
        }
        app.escape();
        gesture(app, a - p(42., 45.), b + p(45., 45.), false);
        assert_eq!(app.selected.len(), 2);
        gesture(app, c, c, true);
        assert_eq!(app.selected.len(), 3);
        let original = app.board().clone();
        gesture(app, a, a + p(30., 50.), false);
        for (i, old) in app.board().images.iter().zip(&original.images) {
            assert_eq!(i.position, old.position + p(30., 50.));
        }
        app.undo();
        assert_eq!(*app.board(), original);
        app.tool_key(67);
        app.settings.rope = true;
        gesture(app, a, b, false);
        // Desde a 1.0.2, a seleção só retorna ao sair do pino de destino.
        assert!(matches!(app.tool,Tool::Cord));
        app.move_cursor(b+p(100.,100.),false);
        assert!(matches!(app.tool,Tool::Select));
        app.tool_key(67);
        app.settings.rope = false;
        gesture(app, a, c, false);
        assert_eq!(app.board().cords.len(), 2);
        assert!(app.board().cords[0].rope);
        assert_eq!(app.ropes.len(), 1);
        app.tool_key(86);
        let mid = (a + c) / 2. + app.board().images[0].pin.as_ref().unwrap().neck_offset();
        gesture(app, mid, mid + p(45., 90.), false);
        assert_eq!(app.board().cords[1].bend, p(45., 90.));
        app.set_style(Some(0x998877), 1.);
        app.settings.physics = false;
        app.sync_ropes();
        assert!(app.ropes.is_empty());
        app.draw();
        let expected = app.board().clone();
        let path = app.path.clone();
        app.nav_click(p(40., 38.), false);
        wait_for_io(app);
        app.request_open(path);
        wait_for_io(app);
        assert_eq!(*app.board(), expected);
        app.draw();
    })
}

#[test]
#[ignore = "requer desktop Windows"]
// Teste de regressão de testes de janelas nativas com verificação das condições esperadas.
fn alt_drag_and_duplicate_are_single_edits() -> Result<()> {
    with_window(|app| {
        let p = Point::new;
        let a = p(260., 230.);
        let b = p(630., 280.);
        let id = app.editor.board.add_pin(app.world(a));
        let other = app.editor.board.add_pin(app.world(b));
        app.editor.board.connect(id, other).unwrap();
        app.select_group([id, other].into());
        assert!(app.start_left(a, true, true));
        app.move_cursor(a + p(1., 0.), true);
        assert_eq!(app.board().images.len(), 2);
        for j in 1..6 {
            app.move_cursor(a + p(4., 25. * j as f64), true);
        }
        assert_eq!(app.selected.len(), 2);
        assert_eq!(app.state().board.images.len(), 2);
        assert_eq!(app.board().images.len(), 4);
        app.finish_gesture(a + p(4., 125.));
        assert_eq!(
            app.board().images[2].position,
            app.board().images[0].position + p(0., 125.)
        );
        assert_eq!(app.board().cords.len(), 2);
        app.undo();
        assert_eq!(app.board().images.len(), 2);
        assert_eq!(app.board().cords.len(), 1);
        app.redo();
        assert_eq!(app.board().images.len(), 4);
        app.select_only(id);
        app.duplicate();
        assert_eq!(app.board().images.len(), 5);
        // Uma ponta duplicada mantém uma nova ligação ao vizinho original.
        assert_eq!(app.board().cords.len(), 3);
        let extra=&app.board().cords[2];
        assert_ne!(extra.id,app.board().cords[0].id);
        assert_eq!((extra.from,extra.to),(app.board().images[4].id,other));
        app.undo();
        assert_eq!(app.board().cords.len(),2);
        assert_eq!(app.board().images.len(), 4);
        app.select_only(id);
        app.start_left(a, false, true);
        app.move_cursor(a + p(80., 65.), false);
        assert_eq!(
            app.board().images[4].position,
            app.board().images[0].position + p(80., 65.)
        );
        assert_eq!(app.board().cords.len(),3);
        assert_eq!(app.board().cords[2].to,other);
        app.cancel_gesture();
        assert_eq!(app.board().cords.len(),2);
        assert_eq!(app.board().images.len(), 4);
        assert_eq!(app.selected, [id].into());
    })
}
#[test]
#[ignore = "requer desktop Windows"]
// Teste de regressão de testes de janelas nativas com verificação das condições esperadas.
fn texto_e_cores_na_janela() -> Result<()> {
    with_window(|a| {
        let p = Point::new(180., 215.);
        a.tool_key(84);
        a.start_left(p, false, false);
        a.finish_gesture(p);
        let id = a.writing.as_ref().unwrap().id;
        assert!(a.ime_point().is_some());
        a.draw();
        for c in "VHTPC · ação 😀".encode_utf16() {
            a.input_char(c)
        }
        a.edit_key(65, true, false);
        a.edit_key(66, true, false);
        a.format_action(5);
        a.format_action(6);
        a.format_action(7);
        a.format_action(8);
        a.format_action(2);
        for c in "32\r".encode_utf16() {
            a.input_char(c)
        }
        a.format_action(0);
        for c in "Georgia\r".encode_utf16() {
            a.input_char(c)
        }
        a.format_action(12);
        for c in "#EE00AA\r".encode_utf16() {
            a.input_char(c)
        }
        a.format_action(13);
        a.input_char(13);
        let t = a.board().image(id).unwrap().text.as_ref().unwrap();
        assert_eq!(t.text, "VHTPC · ação 😀");
        assert_eq!(t.background.alpha, 1.);
        assert_eq!(t.align, 1);
        let s = &t.runs[0].style;
        assert_eq!(&*s.family, "Georgia");
        assert_eq!(s.size, 32);
        assert!(s.bold && s.italic && s.underline && s.strike);
        assert_eq!(s.ink.rgb, 0xee00aa);
        a.apply_link("https://example.org").unwrap();
        let part = a.selected_text().unwrap();
        a.cut_inline();
        a.paste_inline(part.clone(), true);
        a.edit_key(90, true, false);
        assert!(
            a.board()
                .image(id)
                .unwrap()
                .text
                .as_ref()
                .unwrap()
                .text
                .is_empty()
        );
        a.edit_key(89, true, false);
        a.draw();
        assert_eq!(
            a.board().image(id).unwrap().text.as_ref().unwrap().runs,
            part.runs
        );
        assert!(a.text_click(p + Point::new(190., 28.), false, true, false, false));
        assert_eq!(a.open_url.take().as_deref(), Some("https://example.org"));
        a.input_char(27);
        a.tool_key(80);
        a.start_left(p + Point::new(60., 30.), false, false);
        a.finish_gesture(p);
        assert!(a.board().image(id).unwrap().pin.is_some());
        a.tool_key(86);
        a.duplicate();
        assert_eq!(a.board().images.len(), 2);
        a.undo();
        a.redo();
        let cp = &a.board().images[1];
        assert_eq!(cp.text, a.board().images[0].text);
        assert!(cp.pin.is_some());
        a.select_only(id);
        let (corner, size) = a.image_bounds(&a.board().images[1]);
        let from = corner + Point::new(size.x * 0.3, size.y * 0.6);
        let delta = Point::new(145., -58.);
        assert!(a.start_left(from, false, true));
        a.move_cursor(from + delta, false);
        a.finish_gesture(from + delta);
        assert_eq!(
            a.board().images.last().unwrap().position,
            a.board().images[1].position + delta
        );
        a.undo();
        assert_eq!(a.board().images.len(), 2);
        let dest = Point::new(255., 535.);
        a.create_text(dest, &"uma linha de texto\n".repeat(120), false);
        assert!(a.text_click(dest + Point::new(24., 20.), true, false, false, false));
        a.finish_gesture(dest);
        assert!(a.text_scroll(-120, dest));
        assert!(a.writing.as_ref().unwrap().scroll > 0.);
        assert!(a.ime_point().is_some());
        a.draw();
        let expected = a.board().clone();
        let path = a.path.clone();
        a.nav_click(Point::new(40., 38.), false);
        wait_for_io(a);
        a.request_open(path);
        wait_for_io(a);
        assert_eq!(*a.board(), expected);
        assert!(a.missing.is_none());
        a.draw();
    })
}
#[test]
#[ignore = "requer desktop Windows"]
// Teste de regressão de testes de janelas nativas com verificação das condições esperadas.
fn fonte_ausente_retorna_sem_mudar_original() -> Result<()> {
    with_window(|a| {
        let mut t = crate::rich::RichText::new("Inspeção");
        let font = "Georgia";
        a.typeset.simulate_missing(font);
        t.runs[0].style.family = font.into();
        t.runs[0].style.italic = true;
        a.insert_rich(Point::new(260., 260.), t.clone());
        let path = a.path.clone();
        a.nav_click(Point::new(40., 38.), false);
        wait_for_io(a);
        a.request_open(path);
        aguardar_operacoes(a);
        // O aviso de substituição é a resposta esperada neste cenário.
        assert_eq!(a.message.as_deref(), a.missing.as_deref());
        let aviso = a.missing.as_ref().unwrap();
        assert!(aviso.contains(font) && aviso.contains("Arial"));
        assert_eq!(a.typeset.resolve(font), "Arial");
        a.draw();
        assert_eq!(a.board().images[0].text.as_deref(), Some(&t));
        a.refresh_fonts();
        a.draw();
        assert!(a.missing.is_none());
        assert_eq!(a.typeset.resolve(font), font);
        assert_eq!(a.board().images[0].text.as_deref(), Some(&t));
    })
}
#[test]
#[ignore = "medição com janela visível, executar em release"]
// Teste de regressão de testes de janelas nativas com verificação das condições esperadas.
fn bench_texto() -> Result<()> {
    with_window(|a| {
        for count in [100, 500, 1000] {
            a.editor = Editor::default();
            a.typeset.clear();
            a.camera.zoom = 0.10;
            for k in 0..count {
                let mut r = crate::rich::RichText::new(&format!(
                    "Registro {k:04}\nLinha de investigação\nAnotações e referências"
                ));
                r.background.alpha = 1.;
                let mut first = r.runs[0].clone();
                first.len = 13;
                first.style.bold = true;
                first.style.ink.rgb = 0xaad2ff;
                r.runs[0].len -= first.len;
                r.runs.insert(0, first);
                let id = a.editor.board.add_text(
                    Point::new(
                        -5700. + (k % 32) as f64 * 356.,
                        -3600. + (k / 32) as f64 * 220.,
                    ),
                    r,
                );
                a.editor.board.image_mut(id).unwrap().size = Point::new(342., 204.);
            }
            let mut ms = vec![];
            for frame in 0..70 {
                let start = Instant::now();
                a.camera.center.x = (frame as f64 * 0.1).sin() * 80.;
                a.frame();
                if frame >= 10 {
                    ms.push(start.elapsed().as_secs_f64() * 1000.)
                }
            }
            ms.sort_by(f64::total_cmp);
            println!(
                "{count} caixas, 3 linhas e 2 trechos, 1184x761, 10%: mediana {:.3} ms, p95 {:.3} ms",
                ms[30], ms[56]
            );
        }
        while a.status_changed() {}
        assert!(!a.moving());
        assert_eq!(a.poll_delay(), u32::MAX);
        let start = Instant::now();
        let mut dirty = 0;
        while start.elapsed().as_secs_f32() < 2. {
            dirty += usize::from(a.status_changed() || a.moving());
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        println!("Repouso 2s: {dirty} solicitações de quadro pelo estado do app");
        assert_eq!(dirty, 0);
    })
}
#[test]
#[ignore = "usa cópias de amostras locais geradas nas prévias anteriores"]
// Teste de regressão de testes de janelas nativas com verificação das condições esperadas.
fn abrir_amostras_legadas() -> Result<()> {
    with_window(|a| {
        for (v, source) in [
            ("0.2.1", "../target/021/Detalhe.nexo"),
            ("0.3.0", "../target/030/Cópia de grupo.nexo"),
        ] {
            let path = a.library.folder.join(format!("{v}.nexo"));
            std::fs::copy(source, &path).unwrap();
            a.request_open(path.clone());
            wait_for_io(a);
            a.draw();
            let before = a.board().clone();
            let count = before.images.len();
            assert!(count > 0);
            a.create_text(Point::new(410., 410.), "Migração · versão 3", false);
            a.nav_click(Point::new(40., 38.), false);
            wait_for_io(a);
            let copia = path.with_extension("v2.bak.nexo");
            assert_eq!(
                crate::storage::Database::open(&copia)
                    .unwrap()
                    .load()
                    .unwrap()
                    .0
                    .board,
                before
            );
            let db = rusqlite::Connection::open(&path).unwrap();
            assert_eq!(
                db.query_row("pragma user_version", [], |r| r.get::<_, i32>(0))
                    .unwrap(),
                3
            );
            assert_eq!(
                db.query_row("pragma integrity_check", [], |r| r.get::<_, String>(0))
                    .unwrap(),
                "ok"
            );
            drop(db);
            a.request_open(path);
            wait_for_io(a);
            a.draw();
            assert_eq!(a.board().images[..count], before.images);
            assert_eq!(a.board().cords, before.cords);
            assert_eq!(
                a.board().images[count].text.as_ref().unwrap().text,
                "Migração · versão 3"
            );
            println!(
                "{v} → v3: {count} elementos e {} cordas preservados",
                before.cords.len()
            );
        }
    })
}

#[test]
#[ignore = "requer desktop Windows"]
// Exercita as duas pilhas e a prévia sem transferir dados ao Windows.
fn sessao_texto_e_previa() -> Result<()> {
    with_window(|a| {
        let p = Point::new(300., 320.);
        a.create_text(p, "Original", false);
        let id = a.board().images[0].id;
        a.begin_edit(id);
        for c in " AB".encode_utf16() {
            a.input_char(c)
        }
        a.edit_key(90, true, false);
        assert_eq!(
            a.board().images[0].text.as_ref().unwrap().text,
            "Original A"
        );
        a.edit_key(89, true, false);
        a.edit_key(65, true, false);
        for _ in 0..3 {
            a.format_action(8);
        }
        assert!(a.board().images[0].text.as_ref().unwrap().justified);
        let before = a.board().clone();
        a.format_action(12);
        for c in "123456".encode_utf16() {
            a.input_char(c);
        }
        a.frame();
        a.input_char(27);
        assert_eq!(a.board(), &before);
        a.input_char(27);
        a.undo();
        assert_eq!(a.board().images[0].text.as_ref().unwrap().text, "Original");
        a.redo();
        assert_eq!(a.board(), &before);
    })
}
#[test]
#[ignore = "requer layout ABNT2 do Windows"]
// Traduz teclas no thread de ensaio com o layout ABNT2, sem enviar teclas ao desktop.
fn teclado_abnt2() -> Result<()> {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    with_window(|a| unsafe {
        let mut layouts = [HKL::default(); 64];
        let n = GetKeyboardLayoutList(Some(&mut layouts));
        let layout =
            LoadKeyboardLayoutW(w!("00010416"), ACTIVATE_KEYBOARD_LAYOUT_FLAGS(0)).unwrap();
        a.create_text(Point::new(250., 210.), "", true);
        let key = |vk: u32, shift: bool, altgr: bool| {
            let mut state = [0u8; 256];
            if shift {
                state[16] = 128;
            }
            if altgr {
                state[17] = 128;
                state[18] = 128;
                state[165] = 128;
            }
            let mut buf = [0u16; 8];
            let n = ToUnicodeEx(
                vk,
                MapVirtualKeyExW(vk, MAPVK_VK_TO_VSC, Some(layout)),
                &state,
                &mut buf,
                0,
                Some(layout),
            );
            (n, buf[0])
        };
        let mut actual = String::new();
        for (vk, shift, base) in [
            (0xdb, false, 65),
            (0xde, false, 65),
            (0xde, true, 65),
            (0xdb, true, 65),
            (0x36, true, 85),
            (0xba, false, 0),
        ] {
            let (n, c) = key(vk, shift, false);
            let c = if n < 0 { key(base, false, false).1 } else { c };
            actual.push(char::from_u32(c as u32).unwrap());
            a.input_char(c);
        }
        let (_, alt) = key(0x51, false, true);
        a.input_char(alt);
        println!(
            "ABNT2: {actual}, AltGr+Q: {}",
            String::from_utf16_lossy(&[alt])
        );
        if !layouts[..n as usize].contains(&layout) {
            let _ = UnloadKeyboardLayout(layout);
        }
        assert_eq!(actual, "áãâàüç");
        assert_eq!(alt, '/' as u16);
        assert_eq!(a.board().images[0].text.as_ref().unwrap().text, "áãâàüç/");
    })
}

#[test]
#[ignore = "requer desktop Windows"]
// Transfere bytes de imagem e texto em memória entre quadros, sem publicar no Windows.
fn transferencia_isolada() -> Result<()> {
    with_window(|a| {
        let p = Point::new(180., 210.);
        a.import_async(
            vec![],
            vec![include_bytes!("../recursos/nexo_pino.png").to_vec()],
            p,
        );
        wait_for_io(a);
        let image = a.board().images[0].id;
        a.create_text(Point::new(650., 260.), "Ação", false);
        let text = a.board().images[1].id;
        a.editor.board.toggle_pin(image);
        a.editor.board.toggle_pin(text);
        a.editor.board.connect(image, text);
        a.select_group([image, text].into());
        let raw = a.selection_bytes().unwrap();
        a.delete();
        a.undo();
        assert_eq!(a.board().cords.len(), 1);
        a.request_open(a.library.folder.join("Destino.nexo"));
        wait_for_io(a);
        a.paste_selection(raw, p);
        wait_for_io(a);
        assert_eq!(a.board().images.len(), 2);
        assert_eq!(a.board().cords.len(), 1);
        assert_eq!(a.assets.len(), 1);
        a.undo();
        assert!(a.board().images.is_empty());
        a.redo();
        let id = a.board().images[1].id;
        a.begin_edit(id);
        let mut r = crate::rich::RichText::new(" externa");
        r.runs[0].style.family = "Georgia".into();
        r.runs[0].style.ink.rgb = 0x010203;
        a.paste_inline(r, false);
        a.input_char(27);
        let t = a.board().images[1].text.as_ref().unwrap();
        assert_eq!(t.text, "Ação externa");
        assert_eq!(t.runs.len(), 1);
        a.undo();
        assert_eq!(a.board().images[1].text.as_ref().unwrap().text, "Ação");
    })
}

#[test]
#[ignore = "requer janela DirectWrite"]
// Mede a largura natural, quebras explícitas e caixa fixa e descarta caixa vazia.
fn crescimento_texto() -> Result<()> {
    with_window(|a| {
        let p = Point::new(240., 260.);
        a.tool_key(84);
        a.start_left(p, false, false);
        a.finish_gesture(p);
        let id = a.writing.as_ref().unwrap().id;
        for c in "Texto comprido".encode_utf16() {
            a.input_char(c)
        }
        let natural = a.board().image(id).unwrap().size;
        for c in " ainda mais longo".encode_utf16() {
            a.input_char(c)
        }
        assert!(a.board().image(id).unwrap().size.x > natural.x);
        a.input_char(13);
        a.input_char('X' as u16);
        assert!(a.board().image(id).unwrap().size.y > natural.y);
        a.input_char(27);
        a.tool_key(84);
        a.start_left(p, false, false);
        a.finish_gesture(p + Point::new(100., 0.));
        let id = a.writing.as_ref().unwrap().id;
        let size = a.board().image(id).unwrap().size;
        for c in "Palavra palavra palavra palavra palavra".encode_utf16() {
            a.input_char(c)
        }
        let grown = a.board().image(id).unwrap().size;
        assert_eq!(grown.x, size.x);
        assert!(grown.y > size.y);
        a.input_char(27);
        a.tool_key(84);
        a.start_left(p, false, false);
        a.finish_gesture(p);
        a.input_char(27);
        assert_eq!(a.board().images.len(), 2);
        a.undo();
        assert_eq!(a.board().images.len(), 1);
    })
}

#[test]
#[ignore = "requer desktop Windows"]
// Testa somente quadros temporários, com destino explicitamente criado pelo tempfile.
fn notas_completas() -> Result<()> {
    let isolated = tempfile::tempdir_in("target")?;
    with_window(|a| {
        let p = Point::new(240., 240.);
        a.tool_key(78);
        a.start_left(p, false, false);
        a.finish_gesture(p);
        for c in "Nota de investigação".encode_utf16() {
            a.input_char(c)
        }
        let id = a.writing.as_ref().unwrap().id;
        a.input_char(27);
        a.change_note(|t| {
            t.note = 1;
            t.background.rgb = 0xaecff7;
        });
        a.change_note(|t| t.note = 3);
        assert_eq!(a.board().image(id).unwrap().size.y, 275.);
        a.undo();
        a.redo();
        a.editor.board.toggle_pin(id);
        a.select_only(id);
        a.duplicate();
        let ids: BTreeSet<_> = a.board().images.iter().map(|i| i.id).collect();
        let v: Vec<_> = ids.iter().copied().collect();
        a.editor.board.connect(v[0], v[1]);
        a.select_group(ids);
        let bytes = a.selection_bytes().unwrap();
        let dest = isolated.path().join("Notas destino.nexo");
        assert!(!dest.exists());
        a.request_open(dest);
        wait_for_io(a);
        a.paste_selection(bytes, p);
        wait_for_io(a);
        assert_eq!(a.board().images.len(), 2);
        assert_eq!(a.board().cords.len(), 1);
        assert!(
            a.board()
                .images
                .iter()
                .all(|i| i.text.as_ref().unwrap().note == 3 && i.pin.is_some())
        );
        let expected = a.board().clone();
        a.undo();
        assert!(a.board().images.is_empty());
        a.redo();
        a.draw();
        let path = a.path.clone();
        a.nav_click(Point::new(40., 38.), false);
        wait_for_io(a);
        a.request_open(path);
        wait_for_io(a);
        assert_eq!(a.board(), &expected);
    })
}
#[test]
#[ignore = "medição release com janela"]
// Mede 500 notas procedurais em janela temporária.
fn bench_notas() -> Result<()> {
    with_window(|a| {
        a.camera.zoom = 0.1;
        for k in 0..500 {
            let mut t = crate::rich::RichText::new("Nota de investigação");
            t.note = [1, 3][k % 2];
            t.background.rgb = 0xffe59b;
            t.background.alpha = 1.;
            t.runs[0].style.ink.rgb = 0x252525;
            let id = a.editor.board.add_text(
                Point::new(
                    -5600. + (k % 25) as f64 * 450.,
                    -3500. + (k / 25) as f64 * 350.,
                ),
                t,
            );
            a.editor.board.image_mut(id).unwrap().size = Point::new(420., 320.);
        }
        let mut times = vec![];
        for i in 0..70 {
            let start = Instant::now();
            a.camera.center.x = (i as f64 * 0.1).sin() * 100.;
            a.frame();
            if i >= 10 {
                times.push(start.elapsed().as_secs_f64() * 1000.);
            }
        }
        times.sort_by(f64::total_cmp);
        println!("mediana {:.3} ms", times[times.len() / 2]);
        while a.status_changed() {}
        assert!(!a.moving());
        assert_eq!(a.poll_delay(), u32::MAX);
    })
}

#[test]
#[ignore = "requer desktop"]
// Valida integração da biblioteca e decisões de colisão em pasta de teste.
fn backup_na_biblioteca() -> Result<()> {
    let package_dir = tempfile::tempdir()?;
    with_window(|a| {
        a.create_text(Point::new(200., 200.), "Backup de teste", false);
        a.nav_click(Point::new(40., 38.), false);
        wait_for_io(a);
        let package = package_dir.path().join("teste.zip");
        a.start_backup(package.clone(), true);
        while a.busy() {
            a.status_changed();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(package.is_file());
        a.start_backup(package, false);
        while a.busy() {
            a.status_changed();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(a.modal());
        a.nav_click(Point::new(a.view().x / 2. + 39., a.view().y / 2. + 32.), false);
        while a.busy() {
            a.status_changed();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(!a.modal());
        assert_eq!(
            a.library
                .folder
                .read_dir()
                .unwrap()
                .filter_map(|e| e.ok())
                .filter(|e| e.path().extension().is_some_and(|x| x == "nexo"))
                .count(),
            2
        );
        let source = a.library.folder.join("Teste.nexo");
        let backup = a.library.folder.join("Teste.v4.bak.nexo");
        std::fs::copy(source, &backup).unwrap();
        let right = a.view().x - 50.;
        assert!(a.nav_click(Point::new(a.botao_inicio(2).left as f64 + 22., 50.), false));
        assert!(a.nav_click(Point::new(right - 35., 166.), false));
        assert!(a.nav_click(Point::new(right - 82., 246.), false));
        wait_for_io(a);
        assert!(!backup.exists());
        assert!(a.cloud_open());
        a.input_char(27);
        for k in 1..=5 {
            std::fs::copy(a.library.folder.join("Teste.nexo"),
                a.library.folder.join(format!("Teste.v{k}.bak.nexo"))).unwrap();
        }
        a.nav_click(Point::new(a.botao_inicio(2).left as f64 + 22., 50.), false);
        a.frame();
        let next = Point::new(right - 35., 423.);
        assert!(a.nav_click(next, false));
        a.frame();
        assert!(a.nav_click(Point::new(right - 305., 423.), false));
        a.frame();
        assert!(a.cloud_open());
    })
}

// Mesmas rotas de entrada e desenho utilizadas na janela do aplicativo.
#[test]
#[ignore = "requer desktop Windows"]
fn texto110() -> Result<()> {
    with_window(|a| {
        a.create_text(Point::new(250.,240.),"primeira linha longa\nmeio\nfinal",true);
        let id=a.writing.as_ref().unwrap().id;
        a.writing.as_mut().unwrap().doc.set_caret(22,false);
        a.format_action(8);
        let i=a.board().image(id).unwrap();
        assert_eq!(i.text.as_ref().unwrap().alinhamentos,[0,1,0]);
        let l=a.typeset.layout(&a.graphics,i).unwrap();
        let (x,y,h)=typeset::caret(&l,21);
        assert!(x>30. && y>0.);
        assert_eq!(typeset::locate(&l,x+0.1,y+h/2.).0,21);
        a.edit_key(35,true,false);
        a.edit_key(37,true,true);
        assert_eq!(a.selected_text().unwrap().text,"final");
        a.edit_key(8,true,false);
        a.format_action(14);
        assert!(a.board().image(id).unwrap().text.as_ref().unwrap().text.ends_with("☐ "));
        a.edit_key(90,true,false);
        a.edit_key(90,true,false);
        assert!(a.board().image(id).unwrap().text.as_ref().unwrap().text.ends_with("final"));
        a.finish_edit();
        a.create_note(Point::new(540.,300.));
        let id=a.writing.as_ref().unwrap().id;
        a.update_doc(|d|d.insert_str(&"texto\n".repeat(40)));
        let i=a.board().image(id).unwrap();
        assert!(typeset::limit(&a.typeset.layout(&a.graphics,i).unwrap(),i)>0.);
        a.draw();
        a.finish_edit();
        a.draw();
        a.camera.zoom=0.1;
        a.draw();
    })
}
// Exercita o mesmo fluxo das mensagens de teclado e mouse em duas bibliotecas descartáveis.
#[test]
#[ignore = "requer desktop"]
fn gestos_curtos103() -> Result<()> {
    with_window(|a| {
        for key in [76, 65, 66] {
            a.tool_key(key);
            let p = Point::new(250., 230.);
            let q = Point::new(252., 231.);
            assert!(a.start_left(p, false, false));
            a.move_cursor(q, false);
            a.finish_gesture(q);
            assert!(a.board().images.is_empty());
        }
    })
}
#[test]
#[ignore]
fn linhas_etapa4() -> Result<()> {
    let tmp = tempfile::tempdir_in("target")?;
    with_window(|a| {
        let p = Point::new(230., 170.);
        let b = Point::new(370., 250.);
        for key in [76, 65] {
            // Liberar a ponta antes de criar outro vetor exatamente sobre ela.
            a.escape();
            a.tool_key(key);
            assert!(a.start_left(p, false, false));
            a.move_cursor(b, key == 82);
            a.finish_gesture(b);
            let id = *a.selected.first().unwrap();
            let i = a.board().image(id).unwrap();

            if key == 65 {
                assert_eq!(i.shape.unwrap().heads, 1);
                assert!(a.tool == Tool::Select);
                a.tool_key(86);
                let q = Point::new(420., 110.);
                assert!(a.start_left(b, false, false));
                a.move_cursor(q, false);
                a.finish_gesture(q);
                let (_, start, end) = a.selected_line().unwrap();
                assert!((start - p).length() < 0.01 && (end - q).length() < 0.01);
                a.change_vector(|f| {
                    f.heads = 2;
                    f.dashed = true;
                    f.width = 8.;
                    f.stroke.alpha = 0.4;
                });
            }
            assert!(a.bar().is_none());
            a.editor.board.toggle_pin(id);
            assert!(a.board().image(id).unwrap().pin.is_none());
            a.frame();
        }
        let ids = a.board().images.iter().map(|i| i.id).collect();
        a.select_group(ids);
        let bytes = a.selection_bytes().unwrap();
        a.duplicate();
        assert_eq!(a.board().images.len(), 4);
        a.undo();
        assert_eq!(a.board().images.len(), 2);
        let path = tmp.path().join("Vetores.nexo");
        a.request_open(path.clone());
        wait_for_io(a);
        a.paste_selection(bytes, p);
        wait_for_io(a);
        let expected = a.board().clone();
        assert_eq!(expected.images.len(), 2);
        assert!(
            expected
                .images
                .iter()
                .all(|i| i.pin.is_none() && i.shape.is_some())
        );
        assert_eq!(expected.images[1].shape.unwrap().heads, 2);
        assert!(expected.cords.is_empty());
        a.undo();
        assert!(a.board().images.is_empty());
        a.redo();
        a.frame();
        a.nav_click(Point::new(40., 38.), false);
        wait_for_io(a);
        a.request_open(path);
        wait_for_io(a);
        assert_eq!(&expected, a.board());
    })
}

// Confere as barras e o efeito sobre a nota em edição sem movimentar o cursor do sistema.
#[test]
#[ignore = "requer desktop"]
fn foco_etapa4() -> Result<()> {
    with_window(|a| {
        let p = Point::new(470., 220.);
        a.tool_key(78);
        a.start_left(p, false, false);
        a.finish_gesture(p);
        a.input_char(65);
        a.input_char(27);
        let id = *a.selected.first().unwrap();
        let btn = Point::new(556., 518.);
        a.start_left(btn, false, false);
        a.finish_gesture(btn);
        assert_eq!(a.board().image(id).unwrap().text.as_ref().unwrap().note, 3);
        a.editor.board.toggle_pin(id);
        let left = a.editor.board.add_pin(a.world(Point::new(200., 270.)));
        let right = a.editor.board.add_pin(a.world(Point::new(940., 270.)));
        a.editor.board.connect(left, right);
        a.editor.board.cords[0].rope = true;
        a.sync_ropes();
        a.begin_edit(id);
        a.move_cursor(Point::new(515., 310.), false);
        for _ in 0..12 {
            std::thread::sleep(std::time::Duration::from_millis(10));
            a.frame();
        }
        assert_eq!(a.hover.borrow().pin_alpha(id, Point::default()), 0.25);
        a.finish_edit();
        a.tool_key(82);
        a.tool_key(79);
        assert!(a.tool == Tool::Select);
        a.tool_key(78);
        a.start_left(p, false, false);
        a.finish_gesture(p);
        a.input_char(27);
        a.select_only(id);
        a.move_cursor(Point::new(515., 310.), false);
        for _ in 0..16 {
            std::thread::sleep(std::time::Duration::from_millis(11));
            a.frame();
        }
        assert_eq!(a.hover.borrow().pin_alpha(id, Point::default()), 1.);
    })
}

// Confere a grade, o cancelamento e a restauração com cliques apenas no diretório temporário.
#[test]
#[ignore = "requer desktop"]
fn menu_etapa5() -> Result<()> {
    with_window(|a| {
        a.tool_key(80);
        a.start_left(Point::new(260., 185.), false, false);
        a.flush().unwrap();
        a.create_text(Point::new(410., 212.), "Exemplo", false);
        a.nav_click(Point::new(40., 38.), false);
        wait_for_io(a);
        let folder = a.library.folder.clone();
        let copies = crate::storage::backup::copies(&folder).unwrap();
        assert_eq!(copies.len(), 1);
        assert_eq!(a.visible_boards(), 1);
        let w = a.view().x;
        let cloud = Point::new(a.botao_inicio(2).left as f64+22., 50.);
        assert!(a.nav_click(cloud, false));
        a.frame();
        for x in [w - 80., w - 120.] {
            a.nav_click(Point::new(x, 153.), false);
            a.frame();
            a.nav_click(Point::new(w - 310., 246.), false);
            assert!(copies[0].path.exists());
            assert!(!a.busy());
        }
        a.nav_click(Point::new(w - 157., 153.), false);
        wait_for_io(a);
        assert!(folder.join("Teste - restaurado 1.nexo").exists());
        assert!(copies[0].path.exists());
    })
}

// Simula uma rotação completa e confere a posição do canto fixo e a cópia entre bibliotecas.
#[test]
#[ignore = "requer janela Direct2D"]
fn giro_janela() -> Result<()> {
    let tmp = tempfile::tempdir_in("target")?;
    with_window(|a| {
        let p = Point::new;
        a.tool_key(78);
        a.start_left(p(410., 250.), false, false);
        a.finish_gesture(p(410., 250.));
        for ch in "Pista com acento: ação".encode_utf16() {
            a.input_char(ch);
        }
        a.input_char(27);
        let id = *a.selected.first().unwrap();
        a.change_note(|t| t.note = 1);
        a.editor.board.toggle_pin(id);
        let loose = a.editor.board.add_pin(a.world(p(160., 270.)));
        a.editor.board.connect(loose, id);
        let old = a.board().clone();
        let (_, _, handle) = a.rotation_handle().unwrap();
        let center = a.screen_frame(a.board().image(id).unwrap()).center;
        assert!(a.start_left(handle, false, false));
        let q = center + p(100., -111.);
        a.move_cursor(center + p(40., -160.), false);
        a.move_cursor(q, false);
        assert!((a.board().image(id).unwrap().angle() - 42.).abs() < 0.1);
        a.move_cursor(q, true);
        a.frame();
        assert_eq!(a.state().board, old);
        a.finish_gesture(q);
        assert_eq!(a.board().image(id).unwrap().angle(), 45.);
        a.undo();
        assert_eq!(a.board(), &old);
        a.redo();
        a.select_only(id);
        let (_, _, h) = a.rotation_handle().unwrap();
        a.start_left(h, false, false);
        a.move_cursor(center + p(0., 100.), false);
        a.cancel_gesture();
        assert_eq!(a.board().image(id).unwrap().angle(), 45.);
        let f = a.screen_frame(a.board().image(id).unwrap());
        let fixed = f.center - f.turn(f.half);
        let corner = f.center + f.turn(f.half);
        assert!(a.start_left(corner, false, false));
        let drag = corner + f.turn(p(55., 15.));
        a.move_cursor(drag, false);
        a.finish_gesture(drag);
        let next = a.screen_frame(a.board().image(id).unwrap());
        assert!((next.center - next.turn(next.half) - fixed).length() < 0.001);
        assert!((next.half - p(137.5, 117.5)).length() < 0.001);
        // O mesmo caractere deve ser atingido pelos dois referenciais.
        let i = a.board().image(id).unwrap();
        let mut straight = i.clone();
        straight.rotation = 0.;
        let xy = next.center - next.half + p(65., 24.);
        let at = a.point_index(i, next.project(xy));
        assert_eq!(at, a.point_index(&straight, xy));
        assert!(at.0 > 0);
        assert!(a.text_click(next.project(xy), true, false, false, false));
        a.frame();
        assert!(a.ime_point().is_some());
        a.finish_edit();
        assert!(a.start_left(next.center, false, true));
        let end = next.center + p(266., 0.);
        a.move_cursor(end, false);
        a.finish_gesture(end);
        assert_eq!(a.board().images.last().unwrap().rotation, 45.);
        a.undo();
        a.select_only(id);
        a.duplicate();
        assert_eq!(a.board().images.last().unwrap().rotation, 45.);
        a.undo();
        a.select_group([id, loose].into());
        assert!(a.rotation_handle().is_none());
        a.select_only(loose);
        assert!(a.rotation_handle().is_none());
        a.select_only(id);
        let bytes = a.selection_bytes().unwrap();
        let path = tmp.path().join("Giro.nexo");
        a.request_open(path.clone());
        wait_for_io(a);
        a.paste_selection(bytes, p(240., 260.));
        wait_for_io(a);
        let expected = a.board().clone();
        assert_eq!(expected.images[0].rotation, 45.);
        a.nav_click(p(40., 38.), false);
        wait_for_io(a);
        a.request_open(path);
        wait_for_io(a);
        assert_eq!(a.board(), &expected);
    })
}

// Ensaio único com cem imagens compartilhando mídia, cem textos e cem notas de cada estilo.
#[test]
#[ignore = "medição release com janela"]
fn bench_rotacao() -> Result<()> {
    with_window(|a| {
        a.camera.zoom = 0.1;
        let size = Point::new(290., 225.);
        let mut asset = 0;
        for k in 0..500 {
            let pos = Point::new(
                -4800. + (k % 25) as f64 * 385.,
                -3040. + (k / 25) as f64 * 308.,
            );
            let kind = k % 5;
            let id = if kind == 0 {
                let id = a.editor.board.add_image(pos, size);
                if asset == 0 {
                    asset = id;
                    a.bitmaps.insert(id, a.pin.clone());
                    a.assets.insert(
                        id,
                        Arc::new(include_bytes!("../recursos/nexo_pino.png").to_vec()),
                    );
                }
                a.editor.board.image_mut(id).unwrap().asset = asset;
                id
            } else {
                let mut t = crate::rich::RichText::new("Anotação de campo\nCaso 035");
                t.note = [0, 1, 1, 3][kind - 1];
                if t.note != 0 {
                    t.background.rgb = if t.note == 3 { 0xffffff } else { 0xffed91 };
                    t.background.alpha = 1.;
                    t.runs[0].style.ink.rgb = 0x242424;
                }
                a.editor.board.add_text(pos, t)
            };
            let i = a.editor.board.image_mut(id).unwrap();
            i.size = size;
            i.rotation = ((k * 37) % 179 + 1) as f64;
        }
        let mut times = vec![];
        for j in 0..70 {
            let start = Instant::now();
            a.camera.center.x = (j as f64 * 0.1).sin() * 100.;
            a.frame();
            if j >= 10 {
                times.push(start.elapsed().as_secs_f64() * 1000.);
            }
        }
        times.sort_by(f64::total_cmp);
        println!("mediana {:.3} ms", times[times.len() / 2]);
        while a.status_changed() {}
        assert!(!a.moving());
        assert_eq!(a.poll_delay(), u32::MAX);
    })
}

// Uma imagem achatada expõe cantos vazios na envolvente e extremos fora da caixa sem giro.
#[test]
#[ignore = "requer janela Direct2D"]
fn giro_imagem_e_largura() -> Result<()> {
    with_window(|a| {
        let p = Point::new;
        let bytes = include_bytes!("../recursos/nexo_pino.png").to_vec();
        let pix = crate::media::decode(&bytes, 256).unwrap();
        a.import(vec![(bytes, pix)], p(360., 300.));
        let id = *a.selected.first().unwrap();
        let i = a.editor.board.image_mut(id).unwrap();
        i.size = p(240., 50.);
        let (_, _, h) = a.rotation_handle().unwrap();
        a.start_left(h, false, false);
        let q = p(545., 260.);
        a.move_cursor(q, true);
        a.finish_gesture(q);
        let f = a.board().image(id).unwrap().frame();
        assert_eq!(a.board().image(id).unwrap().angle(), 45.);
        a.escape();
        let corner = p(555., 240.);
        let end = corner + p(10., 10.);
        assert!(a.start_left(corner, false, false));
        a.move_cursor(end, false);
        a.finish_gesture(end);
        assert!(a.selected.is_empty());
        let extreme = a.screen(f.center + f.turn(p(100., 0.)));
        a.start_left(extreme, false, false);
        a.finish_gesture(extreme);
        assert!(a.selected.contains(&id));
        let start = extreme + p(45., -10.);
        a.start_left(start, false, false);
        a.move_cursor(extreme, false);
        a.finish_gesture(extreme);
        assert!(a.selected.contains(&id));
        // A alça lateral recompõe um texto girado mantendo a borda inicial.
        a.create_text(p(490., 370.), "Uma linha com várias palavras", true);
        a.finish_edit();
        let text = *a.selected.first().unwrap();
        let i = a.editor.board.image_mut(text).unwrap();
        i.rotation = -32.;
        let f = a.screen_frame(a.board().image(text).unwrap());
        let fixed = f.center - f.turn(f.half);
        let edge = f.center + f.turn(p(f.half.x, 0.));
        let to = edge - f.turn(p(95., 0.));
        a.start_left(edge, false, false);
        assert!(matches!(a.gesture, Some(Gesture::TextWidth { .. })));
        a.move_cursor(to, false);
        a.finish_gesture(to);
        let next = a.screen_frame(a.board().image(text).unwrap());
        assert!(next.half.x < f.half.x && next.half.y > f.half.y);
        assert!((next.center - next.turn(next.half) - fixed).length() < 0.01);
        a.begin_edit(text);
        a.input_char(13);
        let grown = a.screen_frame(a.board().image(text).unwrap());
        assert!((grown.center - grown.turn(grown.half) - fixed).length() < 0.01);
        a.finish_edit();
        a.frame();
    })
}

// Percorre atalhos, histórico, proteção e intercâmbio sem usar a área de transferência real.
#[test]
#[ignore = "requer desktop"]
fn grupos06() -> Result<()> {
    let tmp = tempfile::tempdir_in("target")?;
    with_window(|a| {
        let p = Point::new;
        for x in [220., 600.] {
            a.tool_key(78);
            a.start_left(p(x, 210.), false, false);
            a.finish_gesture(p(x, 210.));
            a.input_char(65);
            a.finish_edit();
        }
        let ids: Vec<_> = a.board().images.iter().map(|i| i.id).collect();
        for &id in &ids {
            a.editor.board.toggle_pin(id);
        }
        a.editor.board.connect(ids[0], ids[1]);
        a.select_group(ids.iter().copied().collect());
        a.organize(71, false);
        let group = a.board().images[0].group;
        assert!(group > 0 && !a.frozen_size());
        // Duplo clique edita a nota do grupo e mantém a conexão protegida.
        assert!(a.text_click(p(270.,320.),true,false,false,false));
        assert!(a.editing());
        let ponto=a.screen(a.board().pin_position(ids[0]).unwrap());
        assert!(a.text_click(ponto,false,false,false,false));
        assert!(!matches!(a.selection,Some(Selection::Cord(_))));
        a.finish_edit();
        assert_eq!(a.board().images[0].group,group);
        a.escape();
        let pt = p(270., 320.);
        assert!(a.start_left(pt, false, false));
        a.move_cursor(pt + p(25., 0.), false);
        a.finish_gesture(pt + p(25., 0.));
        assert_eq!(a.selected.len(), 2);
        a.undo();
        a.redo();
        a.pick_unit(ids[1], false);
        a.organize(71, true);
        assert!(a.board().images.iter().all(|i| i.group == 0));
        a.undo();
        a.pick_unit(ids[0], false);
        a.organize(76, false);
        let locked = a.board().clone();
        assert!(a.protected());
        assert!(!a.start_left(pt, false, false));
        a.delete();
        a.begin_edit(ids[0]);
        assert!(!a.editing());
        assert_eq!(&locked, a.board());
        a.escape();
        a.start_left(p(160., 140.), false, false);
        a.move_cursor(p(900., 550.), false);
        a.finish_gesture(p(900., 550.));
        assert!(a.selected.is_empty());
        a.start_left(pt, false, false);
        assert_eq!(a.selected.len(), 2);
        assert!(a.text_click(pt, false, true, false, false));
        assert_eq!(a.selected.len(), 1);
        a.pick_unit(ids[0], false);
        let bytes = a.selection_bytes().unwrap();
        a.duplicate();
        assert_eq!(a.board().cords.len(), 2);
        a.undo();
        let path = tmp.path().join("Unidades.nexo");
        a.request_open(path.clone());
        wait_for_io(a);
        a.paste_selection(bytes, pt);
        wait_for_io(a);
        let b = a.board().clone();
        assert_eq!(b.cords.len(), 1);
        assert_ne!(b.images[0].group, group);
        assert!(
            b.images.iter().all(|i| i.group != 0
                && i.group == b.images[0].group
                && i.locked
                && i.pin.is_some())
        );
        a.nav_click(p(40., 38.), false);
        wait_for_io(a);
        a.request_open(path);
        wait_for_io(a);
        assert_eq!(a.board(), &b);
        a.pick_unit(b.images[0].id, false);
        let r = a.unlock_box().unwrap();
        a.start_left(p(r.left as f64 + 20., r.top as f64 + 20.), false, false);
        assert!(!a.protected());
        a.delete();
        assert!(a.board().images.is_empty());
        a.undo();
        assert_eq!(a.board().cords.len(), 1);
        a.navigation(9);
        assert!(a.focus);
        a.frame();
        a.navigation(9);
        assert!(!a.focus);
    })
}

// Dois movimentos usam sempre o tamanho inicial, inclusive com giro.
#[test]
#[ignore = "requer desktop"]
fn escala040() -> Result<()> {
    with_window(|a| {
        a.create_text(Point::new(280., 265.), "Escala", false);
        let id = a.board().images[0].id;
        a.select_only(id);
        a.editor.board.image_mut(id).unwrap().rotation = 32.;
        let before = a.board().clone();
        let old = before.image(id).unwrap();
        let f = a.screen_frame(old);
        let corner = f.project(f.center + f.half);
        let fixed = f.project(f.center - f.half);
        let end = fixed + (corner - fixed) * 2.;
        assert!(a.start_left(corner, false, false));
        a.move_cursor((corner + end) / 2., false);
        a.move_cursor(end, false);
        a.finish_gesture(end);
        let i = a.board().image(id).unwrap();
        assert_eq!(
            i.text.as_ref().unwrap().runs[0].style.size,
            old.text.as_ref().unwrap().runs[0].style.size * 2
        );
        assert!((i.size.x - old.size.x * 2.).abs() < 0.1);
        a.undo();
        assert_eq!(a.board(), &before);
    })
}

// A borracha desfaz por gesto, respeita bloqueio e remove o vínculo do traço.
#[test]
#[ignore = "requer desktop"]
fn desenho041() -> Result<()> {
    let dir = tempfile::tempdir_in("target")?;
    with_window(|a| {
        let p = Point::new;
        let start = p(280., 300.);
        let end = p(460., 360.);
        a.tool_key(66);
        assert!(a.start_left(start, false, false));
        a.move_cursor(end, false);
        a.finish_gesture(end);
        let id = a.board().images[0].id;
        let d = a.board().image(id).unwrap().drawing.clone().unwrap();
        assert_eq!(d.points.len(), 2);
        assert!(d.points.iter().all(|p| p.pressure == 1.));
        a.undo();
        assert!(a.board().images.is_empty());
        a.redo();
        a.editor.board.toggle_pin(id);
        let other = a.editor.board.add_pin(p(310., 55.));
        a.editor.board.connect(id, other);
        a.select_only(id);
        a.organize(76, false);
        a.tool_key(69);
        let mid = (start + end) / 2.;
        a.start_left(mid, false, false);
        a.finish_gesture(mid);
        assert_eq!(a.board().cords.len(), 1);
        a.select_only(id);
        a.organize(76, false);
        let bytes = a.selection_bytes().unwrap();
        a.start_left(mid, false, false);
        a.finish_gesture(mid);
        assert!(a.board().image(id).is_none());
        assert!(a.board().cords.is_empty());
        a.undo();
        assert_eq!(a.board().cords.len(), 1);
        let path = dir.path().join("Traço.nexo");
        a.request_open(path.clone());
        wait_for_io(a);
        a.paste_selection(bytes, start);
        wait_for_io(a);
        let i = &a.board().images[0];
        assert!(i.pin.is_some());
        assert_eq!(i.drawing.as_ref(), Some(&d));
        assert!(a.board().cords.is_empty());
        a.duplicate();
        assert_eq!(a.board().images.len(), 2);
        a.undo();
        a.tool_key(1066);
        a.start_left(start, false, false);
        a.move_cursor(end, false);
        a.finish_gesture(end);
        a.frame();
        assert!(a.board().images[1].drawing.as_ref().unwrap().ink.alpha < 1.);
        let expected = a.board().clone();
        a.nav_click(p(40., 38.), false);
        wait_for_io(a);
        a.request_open(path);
        wait_for_io(a);
        assert_eq!(a.board(), &expected);
    })
}
// Medição única solicitada: 500 traços visíveis de 32 pontos a 10%, com movimento de câmera.
#[test]
#[ignore = "medição release com janela"]
fn bench_desenho041() -> Result<()> {
    with_window(|a| {
        a.camera.zoom = 0.1;
        for k in 0..500 {
            let start = Point::new(
                (k % 25) as f64 * 385. - 4800.,
                (k / 25) as f64 * 296. - 2950.,
            );
            let points: Vec<_> = (0..32)
                .map(|j| start + Point::new(j as f64 * 10., (j as f64 * 0.29).sin() * 84.))
                .collect();
            let (origin, size, d) =
                crate::model::Drawing::build(&points, a.pens[k % 2].0, a.pens[k % 2].1);
            let id = a.editor.board.add_image(origin, size);
            let i = a.editor.board.image_mut(id).unwrap();
            i.asset = 0;
            i.drawing = Some(Arc::new(d));
        }
        let mut samples = vec![];
        for k in 0..71 {
            a.camera.center.x = (k as f64 * 0.1).sin() * 55.;
            let t = Instant::now();
            a.frame();
            if k >= 10 {
                samples.push(t.elapsed().as_secs_f64() * 1000.);
            }
        }
        samples.sort_by(f64::total_cmp);
        println!("Mediana {:.3} ms", samples[samples.len() / 2]);
    })
}

// Testa duplo clique, reexpansão, cancelamento, cópia e leitura dos bytes sem perdas.
#[test]
#[ignore = "requer desktop"]
fn recorte041() -> Result<()> {
    let dir = tempfile::tempdir_in("target")?;
    with_window(|a| {
        let p = Point::new;
        let bytes = include_bytes!("../recursos/nexo_pino.png").to_vec();
        let pix = crate::media::decode(&bytes, 360).unwrap();
        a.import(vec![(bytes.clone(), pix)], p(300., 185.));
        let id = *a.selected.first().unwrap();
        let i = a.editor.board.image_mut(id).unwrap();
        i.rotation = 30.;
        i.size = p(320., 240.);
        a.editor.board.toggle_pin(id);
        let loose = a.editor.board.add_pin(p(460., 130.));
        a.editor.board.connect(id, loose);
        let before = a.board().clone();
        let f = a.screen_frame(before.image(id).unwrap());
        assert!(a.text_click(f.center, true, false, false, false));
        assert!(a.cropping());
        a.frame();
        let start = f.project(f.center - f.half);
        let end = f.project(f.center - f.half / 2.);
        assert!(a.start_left(start, false, false));
        a.move_cursor(end, true);
        a.finish_gesture(end);
        // Desloca até o limite mesmo com a foto girada, depois retorna.
        let area = a.cropper.unwrap().area;
        assert!(a.start_left(f.center,false,false));
        a.move_cursor(start,false);
        let movida = a.cropper.unwrap().area;
        assert!(movida.a.length()<0.0001);
        assert!(((movida.b-movida.a)-(area.b-area.a)).length()<0.0001);
        a.move_cursor(f.center,false);
        a.finish_gesture(f.center);
        a.frame();
        a.start_left(p(5., 5.), false, false);
        assert!(!a.cropping());
        let expected = a.board().clone();
        let crop = expected.image(id).unwrap().crop.unwrap();
        assert!((crop.a.x - 0.25).abs() < 0.001);
        assert_ne!(before.pin_position(id), expected.pin_position(id));
        assert_eq!(expected.cords.len(), 1);
        a.undo();
        assert_eq!(a.board(), &before);
        a.redo();
        a.select_only(id);
        let center = a.screen_frame(a.board().image(id).unwrap()).center;
        assert!(a.text_click(center, true, false, false, false));
        assert!(a.start_left(end, false, false));
        a.move_cursor(start, false);
        a.finish_gesture(start);
        a.end_crop(false);
        assert_eq!(a.board(), &expected);
        let raw = a.selection_bytes().unwrap();
        a.duplicate();
        assert_eq!(a.board().images.last().unwrap().crop, Some(crop));
        a.undo();
        let path = dir.path().join("Recorte.nexo");
        a.request_open(path.clone());
        wait_for_io(a);
        a.paste_selection(raw, p(270., 240.));
        wait_for_io(a);
        a.nav_click(p(40., 38.), false);
        wait_for_io(a);
        a.frame();
        a.request_open(path);
        wait_for_io(a);
        let i = &a.board().images[0];
        assert_eq!(i.crop, Some(crop));
        assert_eq!(&**a.assets.get(&i.asset).unwrap(), &bytes);
        let mut restored = i.clone();
        restored.apply_crop(crate::model::Crop::default());
        assert!((restored.size - p(320., 240.)).length() < 0.001);
        a.frame();
    })
}

// Exercita a geometria e a aplicação das cores sem tocar em quadros pessoais.
#[test]
#[ignore = "requer desktop Windows"]
fn barras042() -> Result<()> {
    with_window(|a| {
        let p = Point::new;
        a.create_note(p(470., 220.));
        a.input_char(65);
        let id = a.writing.as_ref().unwrap().id;
        assert!(a.toolbar_click(p(728., 142.)));
        assert!(a.text_slide.open);
        let settle = |a: &mut App| {
            std::thread::sleep(std::time::Duration::from_millis(200));
            a.frame();
        };
        settle(a);
        assert!(a.text_slide.start.is_none());
        assert!(a.toolbar_click(p(507., 142.)));
        assert!(!a.text_slide.open);
        a.input_char(27);
        let width = |a: &App| {
            let r = a.bar().unwrap().0;
            r.right - r.left
        };
        assert_eq!(width(a), 44.);
        let add=a.bar().unwrap().0;
        assert!(add.bottom<220.);
        a.start_left(p((add.left+24.) as _,(add.top+20.) as _), false, false);
        settle(a);
        assert_eq!(width(a), 208.);
        let active=a.bar().unwrap().0;
        assert!(active.bottom<220.);
        // O botão direito mantém o estilo. A posição encaixa com Shift.
        let botao = |x:f32| p((active.left+x) as _,(active.top+20.) as _);
        let tamanho = a.bar().unwrap().2;
        a.begin_edit(id);
        assert!(a.bar().is_none());
        a.frame();
        a.finish_edit();
        assert_eq!(a.bar().unwrap().2,tamanho);
        let q=botao(104.);
        assert!(a.cursor_numero(q));
        assert!(a.iniciar_numero(q));
        let longe=q+p(420.,0.);
        a.move_cursor(longe,false);
        assert!(a.cursor_numero(longe));
        assert_eq!(a.bar().unwrap().2,256.);
        assert_eq!(a.bar().unwrap().0.top,active.top);
        a.finish_gesture(longe);
        a.undo();
        a.select_only(id);
        a.start_left(botao(64.), false, false);
        assert!(a.bar().unwrap().2 < tamanho);
        a.start_left(botao(144.), false, false);
        assert_eq!(a.bar().unwrap().2, tamanho);
        a.start_left(botao(184.), false, false);
        assert!(a.picker.is_some());
        a.picker_char(27);
        a.context_at(a.screen(a.board().pin_position(id).unwrap()));
        assert_eq!(a.popup, 1);
        let dir=a.pin_cell(a.pins_box(),5);
        a.start_left(p((dir.left+16.) as _,(dir.top+16.) as _), false, false);
        assert_eq!(a.board().image(id).unwrap().pin.as_ref().unwrap().offset,p(0.5,0.));
        let inicio=a.screen(a.board().pin_position(id).unwrap());
        let i=a.board().image(id).unwrap();
        let alvo=a.screen(i.position+p(i.size.x*0.9,i.size.y*0.45));
        assert!(a.start_left(inicio,true,false));
        a.move_cursor(alvo,true);
        assert!(a.encaixando());
        a.move_cursor(alvo,false);
        assert_eq!(a.popup,0);
        a.move_cursor(alvo,true);
        a.finish_gesture(alvo);
        assert_eq!(
            a.board().image(id).unwrap().pin.as_ref().unwrap().offset,
            p(1., 0.5)
        );
        a.start_left(p((active.left+24.) as _,(active.top+20.) as _), false, false);
        settle(a);
        assert_eq!(width(a), 44.);
        assert!(a.note_click(p(604., 519.)));
        a.picker_click(p(704., 228.));
        a.draw_preview();
        let color = |a: &App| {
            a.board()
                .image(id)
                .unwrap()
                .text
                .as_ref()
                .unwrap()
                .background
                .rgb
        };
        assert_eq!(color(a), notes::PALETTE[0]);
        a.picker_click(p(100., 340.));
        assert_eq!(color(a), notes::PALETTE[1]);
        a.undo();
        assert_eq!(color(a), notes::PALETTE[0]);
    })
}

// A origem não deve atrair a câmera quando o conteúdo está distante.
#[test]
#[ignore = "requer desktop Windows"]
fn centralizar045() -> Result<()> {
    with_window(|a| {
        let p = Point::new;
        a.editor
            .board
            .add_text(p(50000., -80000.), crate::rich::RichText::new("Distante"));
        a.camera.zoom = 1.;
        a.recentre();
        let z = a.tween.as_ref().unwrap();
        assert_eq!(z.centers.unwrap().1, p(50200., -79910.));
        assert_eq!(z.to, 1.);
        a.editor.board.add_text(
            p(54000., -80000.),
            crate::rich::RichText::new("Outra pista"),
        );
        a.recentre();
        let z = a.tween.as_ref().unwrap();
        assert_eq!(z.centers.unwrap().1, p(52200., -79910.));
        assert!(z.to < 1.);
    })
}

// Gravações consecutivas mantêm o mesmo indicador até a fila esvaziar.
#[test]
#[ignore = "requer desktop Windows"]
fn indicador_salvamento() -> Result<()> {
    with_window(|a| {
        a.save_view();
        let inicio = a.save_fade.start;
        assert!(inicio.is_some());
        a.save_view();
        assert_eq!(inicio, a.save_fade.start);
        std::thread::sleep(std::time::Duration::from_millis(220));
        a.frame();
        assert_eq!(a.save_fade.amount(), 1.);
        for _ in 0..100 {
            a.status_changed();
            if !a.save_fade.open {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        std::thread::sleep(std::time::Duration::from_millis(220));
        a.frame();
        assert_eq!(a.save_fade.amount(), 0.);
        assert!(a.last_save.is_none());
    })
}

// Valida o fluxo real do menu sem abrir o diálogo do sistema ou usar a biblioteca pessoal.
#[test]
#[ignore = "requer desktop Windows"]
fn painel050() -> Result<()> {
    with_window(|a| {
        a.show_png();
        assert!(!a.modal());
        a.create_text(Point::new(210., 210.), "Painel PNG", false);
        a.settings.categorias=[true;3];
        a.menu = true;
        // O comando de exportação fica fixo no rodapé, mesmo com rolagem.
        let exportar = Point::new(148., a.settings_rect().bottom as f64 - 60.);
        assert_eq!(a.opcao_em(exportar), Some(6));
        a.start_left(exportar * a.menu_factor(), false, false);
        assert!(a.modal());
        a.frame();
        let center = a.view() / 2.;
        a.nav_click(center + Point::new(0., 56.), false);
        a.nav_click(center + Point::new(162., 124.), false);
        assert_eq!(a.png_name().as_deref(), Some("Teste.png"));
        let folder = tempfile::tempdir_in("target").unwrap();
        let path = folder.path().join("Teste.png");
        a.start_png(Ok(Some(path.clone())));
        for _ in 0..300 {
            a.status_changed();
            if !a.exporting() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(!a.modal());
        assert!(path.is_file());
        a.show_png();
        a.nav_click(center + Point::new(182., -133.), false);
        assert!(!a.modal());
    })
}

// Exercita alças reais em quadro misto e compara os dados antes e depois da persistência.
#[test]
#[ignore = "requer desktop Windows"]
fn escala_selecao_pinos() -> Result<()> {
    with_window(|a| {
        let p=Point::new;
        let [u,v,w,z]=[200.,400.,600.,800.].map(|x|a.editor.board.add_pin(a.world(p(x,x/2.+150.))));
        for (de,para) in [(u,v),(v,w),(w,z)] {
            a.editor.board.connect(de,para).unwrap();
        }
        a.editor.board.cords[0].rope=true;
        a.editor.board.cords[1].bend=p(18.,24.);
        a.select_group([u,v,w].into());
        let antes=a.board().clone();
        let r=a.selection_rect().unwrap();
        let inicio=a.world(corners(r)[2]);
        let base=a.world(corners(r)[0]);
        a.gesture=Some(Gesture::Resize{before:antes.clone(),start:inicio,anchor:base});
        for k in [2.,0.5,1.5] {
            let fim=a.screen(base+(inicio-base)*k);
            a.move_cursor(fim,false);
            let b=a.board();
            assert!((b.image(u).unwrap().pin.as_ref().unwrap().size-36.*k).abs()<0.001);
            for n in 0..2 {assert!((b.cords[n].width-antes.cords[n].width*k).abs()<0.001);}
            assert!((b.cords[1].bend-p(18.,24.)*k).length()<0.001);
            assert_eq!(b.cords[2],antes.cords[2]);
            assert_eq!(b.image(z),antes.image(z));
        }
        a.finish_gesture(a.cursor);
        a.undo();
        assert_eq!(a.board(),&antes);
    })
}

#[test]
#[ignore = "requer desktop Windows"]
fn grupos051() -> Result<()> {
    use crate::model::{Kind, Shape};
    with_window(|a| {
        let (mut b, assets) = exportacao_png::tests::sample();
        let p = Point::new;
        let line = b.add_image(p(165., 212.), p(96., 28.));
        let l = b.image_mut(line).unwrap();
        l.asset = 0;
        l.shape = Some(Shape::new(Kind::Line, true));
        let ids: BTreeSet<_> = b.images.iter().map(|i| i.id).collect();
        let sub = [b.images[0].id, b.images[1].id];
        let path = a.path.clone();
        a.camera.center = p(250., 120.);
        a.editor.board = b;
        a.assets = assets;
        for (&id, data) in &a.assets {
            a.bitmaps.insert(
                id,
                a.graphics
                    .upload(&crate::media::decode(data, 8192).unwrap())
                    .unwrap(),
            );
        }
        a.persist(a.assets.clone());
        a.flush().unwrap();
        a.select_group(sub.into());
        a.organize(71, false);
        a.select_group(ids.clone());
        a.organize(71, false);
        let before = a.board().clone();
        assert_eq!(before.images[0].inner.len(), 1);
        let f = a.single_frame().unwrap().1;
        let knob = f.center + f.half;
        let dest = knob + f.half * 0.5;
        assert!(a.start_left(knob, false, false));
        a.move_cursor(dest, true);
        a.finish_gesture(dest);
        let scaled = a.board().clone();
        for (i, j) in scaled.images.iter().zip(&before.images) {
            assert!((i.size - j.size * 1.25).length() < 0.001);
            let mut esperado=j.pin.clone();
            if let Some(pin)=&mut esperado {pin.size*=1.25;}
            assert_eq!(i.pin,esperado);
            if let Some(t) = &i.text {
                assert_eq!(
                    t.runs[0].style.size,
                    (j.text.as_ref().unwrap().runs[0].style.size as f64 * 1.25).round() as u16
                );
            }
        }
        assert_eq!(scaled.cords[0].width, before.cords[0].width*1.25);
        a.undo();
        assert_eq!(a.board(), &before);
        a.redo();
        assert_eq!(a.board(), &scaled);
        a.select_group(ids.clone());
        let spin = |a: &mut App, deg: f64| {
            let f = a.single_frame().unwrap().1;
            let (_, _, knob) = a.rotation_handle().unwrap();
            let dest = f.center + Frame::new(p(0., 0.), p(0., 0.), deg).turn(knob - f.center);
            assert!(a.start_left(knob, false, false));
            a.move_cursor(dest, true);
            a.finish_gesture(dest);
        };
        let original = a.single_frame().unwrap().1;
        for _ in 0..4 {
            spin(a, 90.);
        }
        for (i, j) in a.board().images.iter().zip(&scaled.images) {
            assert!((i.position - j.position).length() < 1e-8);
            assert!((i.size - j.size).length() < 1e-8);
            assert_eq!(i.rotation, j.rotation);
            assert_eq!(i.group_angle, 0.);
        }
        for _ in 0..10 {
            spin(a, 15.);
            let f = a.single_frame().unwrap().1;
            assert!((f.center - original.center).length() < 1e-8);
            assert!((f.half - original.half).length() < 1e-8);
        }
        spin(a, -135.);
        a.frame();
        a.editor.board.images[0].locked = true;
        assert!(a.frozen_size() && a.rotation_handle().is_none());
        a.editor.board.images[0].locked = false;
        // Após girar, a escala continua uniforme e conserva o vértice oposto.
        let frame = a.single_frame().unwrap().1;
        let fixed = frame.center - frame.turn(frame.half);
        let start = frame.center + frame.turn(frame.half);
        let dest = fixed + (start - fixed) * 0.8;
        assert!(a.start_left(start, false, false));
        a.move_cursor(dest, false);
        a.finish_gesture(dest);
        let changed = a.single_frame().unwrap().1;
        assert!((changed.center - changed.turn(changed.half) - fixed).length() < 1e-7);
        assert!((changed.half - frame.half * 0.8).length() < 1e-7);
        a.undo();
        a.select_group(ids.clone());
        let mut expected = a.board().clone();
        assert_eq!(expected.images[0].group_angle, 15.);
        let bytes = a.selection_bytes().unwrap();
        let copy = Fragment::decode(&bytes)
            .unwrap()
            .prepare(expected.next_id, &a.assets, p(0., 0.))
            .unwrap();
        assert_ne!(copy.board.images[0].inner, expected.images[0].inner);
        assert_eq!(copy.board.images[0].inner[0].1, 15.);
        a.duplicate();
        assert_eq!(a.board().cords.len(), 2);
        a.undo();
        // Duplicar reserva IDs que o histórico não reutiliza.
        expected.next_id = a.board().next_id;
        assert_eq!(a.board(), &expected);
        a.flush().unwrap();
        a.message = None;
        let backup = path.with_extension("v8.bak.nexo");
        assert!(backup.exists());
        let old = crate::storage::Database::open(&backup)
            .unwrap()
            .load()
            .unwrap()
            .0;
        assert!(
            old.board
                .images
                .iter()
                .all(|i| i.inner.is_empty() && i.group_angle == 0.)
        );
        a.nav_click(p(40., 38.), false);
        wait_for_io(a);
        a.request_open(path);
        wait_for_io(a);
        assert_eq!(a.board(), &expected);
        a.select_group(ids);
        a.organize(71, true);
        assert_eq!(a.board().images[0].group_angle, 15.);
        assert_ne!(a.board().images[0].group, 0);
    })
}

// Alternar Shift com o mouse parado deve prender e soltar a cópia de notas e textos.
#[test]
#[ignore = "requer desktop Windows"]
fn alt_shift_duplicacao() -> Result<()> {
    with_window(|app| {
        let p = Point::new;
        for note in [true, false] {
            let at = if note { p(260., 230.) } else { p(620., 230.) };
            if note {
                app.create_note(at);
                app.input_char(65);
                app.finish_edit();
            } else {
                app.create_text(at, "Texto", false);
            }
            let id = *app.selected.first().unwrap();
            let origin = app.board().image(id).unwrap().position;
            let start = app.screen(origin) + p(12., 12.);
            assert!(app.start_left(start, false, true));
            assert!(app.shift_snap());
            for (delta, shift, expected) in [
                (p(80., 55.), false, p(80., 55.)),
                (p(80., 55.), true, p(80., 0.)),
                (p(35., 95.), true, p(0., 95.)),
                (p(35., 95.), false, p(35., 95.)),
            ] {
                app.move_cursor(start + delta, shift);
                assert_eq!(
                    app.board().images.last().unwrap().position,
                    origin + expected
                );
            }
            app.cancel_gesture();
        }
    })
}

// A escala parte sempre do texto inicial, inclusive em folhas giradas.
#[test]
#[ignore = "requer desktop Windows"]
fn escala_anotacoes() -> Result<()> {
    with_window(|a| {
        for kind in [1, 3] {
            a.create_note(Point::new(330., 210.));
            a.input_char(65);
            a.finish_edit();
            a.change_note(|t| t.note = kind);
            let id = *a.selected.first().unwrap();
            a.editor.board.image_mut(id).unwrap().rotation = if kind == 3 { 15. } else { 0. };
            let before = a.board().clone();
            let i = before.image(id).unwrap();
            let f = a.screen_frame(i);
            let fixed = f.project(f.center - f.half);
            let corner = f.project(f.center + f.half);
            let size = i.text.as_ref().unwrap().runs[0].style.size;
            assert!(a.start_left(corner, false, false));
            for scale in [0.5, 1.5, 2.] {
                a.move_cursor(fixed + (corner - fixed) * scale, false);
                assert_eq!(
                    a.board().image(id).unwrap().text.as_ref().unwrap().runs[0]
                        .style
                        .size,
                    (size as f64 * scale).round() as u16
                );
            }
            a.finish_gesture(fixed + (corner - fixed) * 2.);
            a.undo();
            assert_eq!(a.board(), &before);
        }
    })
}

#[test]
#[ignore = "requer desktop Windows"]
// Verifica as duas opções sem publicar dados no Discord.
fn discord_menu() -> Result<()> {
    with_window(|a| {
        assert!(!a.settings.discord && !a.settings.discord_title);
        a.settings.categorias=[true;3];
        a.menu = true;
        // Use a posição da opção visível. O número de linhas das categorias pode mudar.
        let ponto = |a: &App, opcao: usize, x: f64| {
            let linha = a.linha_menu(App::OPCOES[opcao]).unwrap();
            let y = a.settings_rect().top + 24. + 36. * linha as f32 - a.menu_scroll;
            let p = Point::new(x, y as f64);
            assert_eq!(a.opcao_em(p), Some(opcao));
            p * a.menu_factor()
        };
        a.start_left(ponto(a, 3, 355.), false, false);
        let s = read_settings(&a.library.folder);
        assert!(s.discord && !s.discord_title);
        a.start_left(ponto(a, 4, 355.), false, false);
        let s = read_settings(&a.library.folder);
        assert!(s.discord && s.discord_title);
        a.start_left(ponto(a, 3, 355.), false, false);
        assert!(!read_settings(&a.library.folder).discord);
        for _ in 0..2 {
            a.start_left(ponto(a, 3, 311.), false, false);
            assert!(read_settings(&a.library.folder).discord);
        }
    })
}

// Verifica a alça nativa, a reversão do gesto e o raio guardado após reabrir.
#[test]
#[ignore = "requer desktop Windows"]
fn cursor_link_100() -> Result<()> {
    with_window(|a|{
        let p=Point::new;
        a.create_text(p(300.,300.),"",true);
        a.apply_link("https://example.org").unwrap();
        a.finish_edit();
        a.frame();
        let i=&a.board().images[0];
        let origem=a.screen(i.position);
        let alvo=(1..80).find_map(|x|(1..45).find_map(|y|{
            let q=origem+p(x as f64,y as f64);
            a.cursor_link(q).then_some(q)
        })).unwrap();
        assert!(!a.cursor_link(p(900.,600.)));
        assert!(a.open_url.is_none());
        assert!(a.text_click(alvo,false,true,false,false));
        assert_eq!(a.open_url.take().as_deref(),Some("https://example.org"));
    })
}

#[test]
#[ignore = "requer desktop Windows"]
fn atalhos_selecao_100() -> Result<()> {
    with_window(|a|{
        let p=Point::new;
        let id=a.editor.board.add_pin(p(9000.,4200.));
        a.editor.board.add_pin(p(-8000.,-3400.));
        a.select_only(id);
        a.tool_key(72);
        a.start_pan(p(310.,280.));
        assert!(a.atalho_selecao(86,false));
        assert!(matches!(a.tool,Tool::Select) && !a.dragging());
        for tecla in [50,98] {
            a.camera.center=p(0.,0.);
            assert!(a.atalho_selecao(tecla,true));
            a.tween.as_mut().unwrap().time=Instant::now()-std::time::Duration::from_millis(200);
            a.frame();
            assert!((a.camera.center-p(9000.,4200.)).length()<100.);
        }
        a.create_text(p(300.,300.),"Teste",true);
        assert!(!a.atalho_selecao(86,false));
        assert!(!a.atalho_selecao(86,true));
        assert!(a.atalho_selecao(50,true) && a.editing());
    })
}

#[test]
#[ignore = "requer desktop Windows"]
fn polaroid() -> Result<()> {
    with_window(|a|{
        let bytes=include_bytes!("../recursos/nexo_pino.png").to_vec();
        let pix=crate::media::decode(&bytes,360).unwrap();
        a.import(vec![(bytes.clone(),pix)],Point::new(280.,90.));
        wait_for_io(a);
        let id=a.board().images[0].id;
        let salva=a.board().images[0].clone();
        a.editor.board.image_mut(id).unwrap().corner_radius=0.22;
        let original=a.board().images[0].clone();
        let trocar=|a:&mut App|{
            let r=a.note_bar().unwrap().0;
            assert!(!a.start_left(Point::new(r.left as f64+24.,r.top as f64+19.),false,false));
            a.frame();
        };
        trocar(a);
        assert!(a.board().images[0].polaroid());
        assert_eq!(a.board().images[0].raio_visivel(),0.);
        a.undo();
        assert_eq!(a.board().images[0],original);
        a.redo();
        a.select_only(id);
        let i=&a.board().images[0];
        let p=a.screen(i.position+Point::new(i.size.x*0.5,i.size.y*0.9));
        assert!(a.text_click(p,true,false,false,false));
        assert!(a.editing());
        a.paste_inline(crate::rich::RichText::new("Memória"),false);
        // Confere a composição em faixa estreita, inclusive após alterar só a altura.
        let mut foto=a.board().images[0].clone();
        let mut legenda=crate::rich::RichText::new("Uma descrição longa com acentos e várias palavras");
        legenda.runs[0].style.size=96;
        foto.text=Some(legenda.into());
        for altura in [320.,120.,600.] {
            foto.size=Point::new(268.,altura);
            let l=a.typeset.layout(&a.graphics,&foto).unwrap();
            assert!(typeset::limit(&l,&foto)<0.01);
            assert!(typeset::margem_y(&foto,&l)>0.);
            assert_eq!(foto.text.as_ref().unwrap().runs[0].style.size,96);
        }
        a.frame();
        a.finish_edit();
        a.select_only(id);
        trocar(a);
        assert!((a.board().images[0].size-original.size).length()<0.001);
        assert_eq!(a.board().images[0].raio_visivel(),0.22);
        trocar(a);
        let copy=Fragment::capture(a.board(),&a.selected,&a.assets).unwrap();
        let decoded=Fragment::decode(&copy.encode().unwrap()).unwrap();
        assert_eq!(decoded.board.images[0].text,a.board().images[0].text);
        let path=a.path.clone();
        a.request_quit();
        wait_for_io(a);
        let (_,anterior,_)=crate::storage::preview(&path.with_extension("v2.bak.nexo")).unwrap();
        assert_eq!(anterior.board.images[0],salva);
        let (_,state,assets)=crate::storage::preview(&path).unwrap();
        let i=&state.board.images[0];
        assert_eq!(i.text.as_ref().unwrap().text,"Memória");
        assert_eq!(&**assets.get(&i.asset).unwrap(),&bytes);
        let db=rusqlite::Connection::open(&path).unwrap();
        assert_eq!(db.query_row("PRAGMA user_version",[],|r|r.get::<_,i64>(0)).unwrap(),13);
    })
}

#[test]
#[ignore = "requer desktop Windows"]
fn foto_arredondada_duh() -> Result<()> {
    let save = tempfile::tempdir_in("target")?;
    let path = save.path().join("Raio.nexo");
    with_window(|a| {
        let bytes = include_bytes!("../recursos/nexo_pino.png").to_vec();
        let pix = crate::media::decode(&bytes, 360).unwrap();
        a.import(vec![(bytes, pix)], Point::new(330., 270.));
        let (id, frame, knob) = a.radius_handle().unwrap();
        let other = a.editor.board.add_image(Point::default(), Point::new(200., 200.));
        a.select_group([id, other].into_iter().collect());
        a.organize(71, false);
        assert!(a.radius_handle().is_none());
        a.undo();
        a.editor.board.delete_image(other);
        a.select_only(id);
        let end = knob + frame.turn(Point::new(31., 31.));
        assert!(a.start_left(knob, false, false));
        a.move_cursor(end, false);
        a.finish_gesture(end);
        let radius = a.board().image(id).unwrap().corner_radius;
        assert!(radius > 0.);
        a.frame();
        a.undo();
        assert_eq!(a.board().image(id).unwrap().corner_radius, 0.);
        a.redo();
        assert_eq!(a.board().image(id).unwrap().corner_radius, radius);
        let source = a.path.clone();
        a.request_quit();
        wait_for_io(a);
        crate::storage::export_one(&source, &path, crate::model::Ink{rgb:0,alpha:1.}).unwrap();
    })?;
    let (_, state, _) = crate::storage::preview(&path)?;
    assert!(state.board.images[0].corner_radius > 0.);
    Ok(())
}

// Exercita o seletor da ferramenta e a cor herdada pelos próximos elementos.
#[test]
#[ignore = "requer desktop Windows"]
fn cores_das_ferramentas_duh() -> Result<()> {
    with_window(|a| {
        for (key, row, hex, color) in [(76, 6., "58ABE1", 0x58abe1), (65, 7., "DA7851", 0xda7851)] {
            a.tool_key(key);
            let y = (a.sidebar() + 22. + a.step_tool() * row) as f64;
            assert!(!a.start_left(Point::new(102., y), false, false));
            assert!(a.picker.is_some());
            for ch in hex.encode_utf16().chain([13]) {
                a.input_char(ch);
            }
            assert!(a.picker.is_none());
            for row in 0..2 {
                let start = Point::new(355., 200. + row as f64 * 175.);
                let end = start + Point::new(220., 60.);
                assert!(a.start_left(start, false, false));
                a.move_cursor(end, false);
                a.finish_gesture(end);
                let shape = a.board().images.last().unwrap().shape.unwrap();
                assert_eq!(shape.stroke.rgb, color);
                assert_eq!(shape.heads != 0, key == 65);
            }
            a.frame();
        }
        assert_ne!(a.settings.vector_colors[0], a.settings.vector_colors[1]);
    })
}

// Exercita as duas pontas, curva, camadas, cópia e persistência em janela nativa.
#[test]
#[ignore = "requer desktop Windows"]
fn ajustes_duh_vetores() -> Result<()> {
    with_window(|a| {
        let p = Point::new;
        a.create_text(p(250.,200.), "Origem", false);
        let one = a.board().images.last().unwrap().id;
        a.create_text(p(740.,440.), "Destino", false);
        let two = a.board().images.last().unwrap().id;
        a.layer_step(false);
        assert_eq!(a.board().images[0].id,two);
        a.layer_step(true);
        assert_eq!(a.board().images[0].id,one);
        let x = a.screen(a.board().image(one).unwrap().frame().corner(3));
        let y = a.screen(a.board().image(two).unwrap().frame().corner(0));
        a.tool_key(65);
        a.start_left(x,false,false);
        a.move_cursor(y,false);
        a.finish_gesture(y);
        assert!(a.tool == Tool::Select);
        a.tool_key(86);
        let (id,u,v) = a.selected_line().unwrap();
        let shape = |a:&App| a.board().image(id).unwrap().shape.unwrap();
        assert_eq!(shape(a).links,[Some((one,3)),Some((two,0))]);
        let mid = (u+v)/2.;
        assert!(a.start_left(mid,false,false));
        let handle = mid + p(0.,-83.);
        a.move_cursor(handle,false);
        a.finish_gesture(handle);
        assert!(shape(a).bend.is_some());
        let i = a.board().image(id).unwrap();
        let (pos, size) = a.image_bounds(i);
        assert!(a.vector_hit(i, handle, pos, size));
        // Pegar o corpo da curva solta as pontas e preserva a geometria.
        let original = i.clone();
        let path = connections::curve(u, v, handle - mid);
        let body = path[path.len() / 4];
        let dest = body + p(22., 30.);
        assert!(a.start_left(body, false, false));
        a.move_cursor(dest, false);
        a.finish_gesture(dest);
        let moved = a.board().image(id).unwrap();
        assert!(!moved.shape.unwrap().linked());
        assert_eq!(moved.shape.unwrap().bend, original.shape.unwrap().bend);
        assert!((moved.position - original.position - p(22., 30.)).length() < 0.01);
        a.undo();
        assert_eq!(a.board().image(id).unwrap(), &original);
        a.undo();
        assert_eq!(shape(a).bend, None);
        a.redo();
        a.select_only(id);
        a.frame();
        let i = a.editor.board.image_mut(one).unwrap();
        i.rotation = 32.;
        i.size = i.size * 1.6;
        let start = i.frame().corner(3);
        a.editor.board.image_mut(two).unwrap().position = p(21.,42.);
        a.editor.board.follow_corners();
        let i = a.board().image(id).unwrap();
        let (first,last) = shape(a).ends(i.position,i.size);
        assert!((first-start).length()<0.01 && (last-p(21.,42.)).length()<0.01);
        let copy = Fragment::capture(a.board(), &[one,two,id].into_iter().collect(),&a.assets).unwrap();
        let fragment = Fragment::decode(&copy.encode().unwrap()).unwrap().prepare(50,&a.assets,p(20.,20.)).unwrap();
        let cloned = fragment.board.images[2].shape.unwrap();
        assert!(cloned.links.iter().flatten().all(|(id,_)| *id>=50));
        let single = Fragment::capture(a.board(), &[id].into_iter().collect(),&a.assets).unwrap();
        assert!(!single.board.images[0].shape.unwrap().linked());
        a.editor.board.delete_image(one);
        assert_eq!(shape(a).links,[None,Some((two,0))]);
    })
}

#[test]
#[ignore = "requer desktop Windows"]
fn ajustes_duh_papel() -> Result<()> {
    with_window(|a| {
        let p = Point::new;
        a.create_note(p(470.,220.));
        a.input_char(65);
        a.input_char(27);
        let id = *a.selected.first().unwrap();
        let ink = crate::model::Ink{rgb:0x69ad82,alpha:0.73};
        a.change_note(|t| t.background = ink);
        assert!(a.note_click(p(555.,519.)));
        let i = a.editor.board.image_mut(id).unwrap();
        let text = Arc::make_mut(i.text.as_mut().unwrap());
        assert_eq!(text.note,3);
        text.runs[0].style.size = 52;
        assert!(typeset::ruling(text).0 > 52.);
        a.frame();
        assert!(a.note_click(p(555.,574.)));
        let t = a.board().image(id).unwrap().text.as_ref().unwrap();
        assert_eq!(t.background, ink);
        assert_eq!(t.note,1);
    })
}

// Testa a troca pela barra da corda e a preservação da curva após duas trocas.
#[test]
#[ignore = "requer desktop Windows"]
fn corda_duh() -> Result<()> {
    with_window(|a| {
        let p = Point::new;
        let x = a.editor.board.add_pin(p(-150.,-80.));
        let y = a.editor.board.add_pin(p(150.,-80.));
        let id = a.editor.board.connect(x,y).unwrap();
        a.selection = Some(Selection::Cord(id));
        a.editor.board.cords[0].bend = p(0.,42.);
        for expected in [true,false] {
            let r = a.bar().unwrap().0;
            assert!(a.style_click(p(r.left as f64+184.,r.top as f64+20.)));
            assert_eq!(a.board().cords[0].rope, expected);
            a.frame();
        }
        assert_eq!(a.board().cords[0].bend,p(0.,42.));
        let r = a.bar().unwrap().0;
        assert!(a.style_click(p(r.right as f64-24.,r.top as f64+20.)));
        assert!(a.picker.is_some());
        a.picker_char(27);
        let button = p(r.left as f64+224.,r.top as f64+20.);
        assert!(a.style_click(button));
        // Ao endireitar, a barra acompanha a nova posição da linha.
        let r = a.bar().unwrap().0;
        assert!(a.style_click(p(r.left as f64+224.,r.top as f64+20.)));
        assert_eq!(a.board().cords[0].bend,Point::default());
        a.undo();
        assert_eq!(a.board().cords[0].bend,p(0.,42.));
    })
}

// Rodada de desenvolvimento. Cada janela usa pasta temporária e recursos incorporados.
#[test]
#[ignore = "requer desktop Windows"]
fn rodada_nomes() -> Result<()> {
    with_window(|a| {
        let p = Point::new;
        a.create();
        for c in "🔎".encode_utf16() {
            a.input_char(c)
        }
        a.input_char(8);
        a.name_key(65, true, false);
        assert!(a.name_selection().is_empty());
        a.name_insert(&"Caso azul".encode_utf16().collect::<Vec<_>>());
        a.frame();
        let start = a.view() / 2. - p(181., 13.);
        a.nav_click(start + p(48., 0.), true);
        let sel = |a: &App| String::from_utf16(&a.name_selection()).unwrap();
        assert_eq!(sel(a), "azul");
        a.name_insert(&"nº 2".encode_utf16().collect::<Vec<_>>());
        a.name_key(65, true, false);
        assert_eq!(sel(a), "Caso nº 2");
        a.name_key(90, true, false);
        a.name_key(65, true, false);
        assert_eq!(sel(a), "Caso azul");
        a.name_key(89, true, false);
        a.name_key(36, false, false);
        a.name_key(39, false, true);
        assert_eq!(sel(a), "C");
        a.name_key(46, false, false);
        a.input_char(67);
        a.input_char(13);
        wait_for_io(a);
        assert!(a.path.ends_with("Caso nº 2.nexo"));
        a.rename();
        a.nav_click(start, false);
        assert!(a.name_dragging());
        a.name_motion(start + p(32., 0.));
        a.name_release();
        assert_eq!(sel(a), "Caso");
        a.input_char(8);
        for c in "Teste".encode_utf16() {
            a.input_char(c)
        }
        a.input_char(13);
        wait_for_io(a);
        assert!(a.path.ends_with("Teste nº 2.nexo"));
    })
}
#[test]
#[ignore = "requer desktop Windows"]
fn rodada_pinos() -> Result<()> {
    with_window(|a| {
        let p = Point::new;
        let tool = p(42., (a.sidebar() + 6. + 2.5 * a.step_tool()) as f64);
        a.context_at(tool);
        assert_eq!(a.popup, 2);
        let click = |a: &mut App, x: f64, y: f64| {
            let r = a.pins_box();
            a.start_left(p(r.left as f64 + x, r.top as f64 + y), false, false);
        };
        click(a, 146., 21.);
        assert_eq!(read_settings(&a.library.folder).pin.size, 40.);
        a.escape();
        for x in [210., 570., 900.] {
            a.create_text(p(x, 280.), "Elemento", false);
        }
        let ids: Vec<_> = a.board().images.iter().map(|i| i.id).collect();
        let (x, y, z) = (ids[0], ids[1], ids[2]);
        for id in [x, y, z] {
            a.switch_pin(id)
        }
        let b = &mut a.editor.board;
        b.connect(x, y).unwrap();
        b.connect(y, z).unwrap();
        b.cords[0].bend = p(0., 75.);
        b.cords[1].rope = true;
        // Parte de um tamanho manual conhecido para medir os incrementos.
        b.image_mut(x).unwrap().pin.as_mut().unwrap().size=40.;
        let other = b.image_mut(y).unwrap().pin.as_mut().unwrap();
        other.size = 24.;
        other.color = 0x123456;
        other.opacity = 0.7;
        let tip = |a: &App, id| a.screen(a.board().pin_position(id).unwrap());
        a.select_group([x, y].into_iter().collect());
        a.context_at(tip(a, x));
        assert_eq!(a.popup, 1);
        a.frame();
        click(a, 146., 22.);
        let pin = |a: &App, id| a.board().image(id).unwrap().pin.clone().unwrap();
        assert_eq!(pin(a, y).size, 44.);
        assert_eq!(pin(a, y).color, 0x123456);
        assert_eq!(pin(a, y).opacity, 0.7);
        click(a, 189., 22.);
        a.picker_char(1);
        for ch in "1289AA".encode_utf16() {
            a.picker_char(ch)
        }
        a.picker_char(13);
        assert_eq!(pin(a, x).color, pin(a, y).color);
        assert_eq!(pin(a, y).opacity, 0.7);
        let b=a.pins_box();
        let inicio=p((b.left+105.) as _,(b.top+22.) as _);
        assert!(a.iniciar_numero(inicio));
        a.move_cursor(inicio+p(10.,0.),false);
        assert_eq!(pin(a,x).size,52.);
        a.move_cursor(inicio-p(5.,0.),false);
        a.finish_gesture(inicio-p(5.,0.));
        assert_eq!(pin(a,x).size,40.);
        a.undo();
        a.popup=0;
        for k in 0..9 {
            let q=tip(a,x);
            let i=a.board().image(x).unwrap();
            let alvo=a.screen(i.position+p(i.size.x*(0.1+0.4*(k%3) as f64),i.size.y*(0.1+0.4*(k/3) as f64)));
            assert!(a.start_left(q,false,false));
            a.move_cursor(alvo,true);
            assert!(a.encaixando());
            a.frame();
            a.finish_gesture(alvo);
            assert_eq!(
                pin(a, x).offset,
                p((k % 3) as f64 / 2., (k / 3) as f64 / 2.)
            );
            assert_eq!(a.popup,0);
            assert_eq!(a.board().cords.len(), 2);
        }
        a.select_only(x);
        for key in [86, 80] {
            a.tool_key(key);
            let q = tip(a, x);
            assert!(a.start_left(q,false,false));
            a.move_cursor(q,false);
            a.finish_gesture(q);
            assert_eq!(a.popup,1);
            assert_eq!(a.pin_context_id,Some(x));
            a.popup=0;
            let i = a.board().image(x).unwrap();
            let to = a.screen(i.position + i.size * if key == 86 { 0.3 } else { 0.7 });
            assert!(a.start_left(q, false, false));
            a.move_cursor(to, false);
            a.finish_gesture(to);
            assert!(a.tool == Tool::Select);
            assert!((tip(a, x) - to).length() < 0.001);
        }
        let before = a.board().clone();
        a.select_group([x, y].into_iter().collect());
        a.duplicate();
        assert_eq!(a.board().cords.len(), 4);
        assert!(a.board().cords[2].from != x && a.board().cords[2].to != y);
        assert_eq!(a.board().cords[3].to, z);
        assert!(a.board().cords[3].rope);
        a.board().validate().unwrap();
        a.undo();
        // Desfazer preserva a reserva de identificadores para evitar reutilização.
        let mut restored = before.clone();
        assert!(a.board().next_id > before.next_id);
        restored.next_id = a.board().next_id;
        assert_eq!(a.board(), &restored);
        a.select_only(x);
        a.duplicate();
        assert_eq!(a.board().cords.len(), 3);
        assert_eq!(a.board().cords[2].bend, p(0., 75.));
        a.undo();
        a.flush().unwrap();
        let old = a.path.clone();
        a.request_open(a.library.folder.join("Intervalo.nexo"));
        wait_for_io(a);
        a.request_open(old.clone());
        wait_for_io(a);
        a.switch_pin(x);
        a.switch_pin(y);
        assert_eq!(a.board().dormant.len(), 2);
        a.select_group([x, y].into_iter().collect());
        let clip = Fragment::decode(&a.selection_bytes().unwrap()).unwrap();
        assert_eq!(clip.board.dormant.len(), 1);
        a.duplicate();
        a.board().validate().unwrap();
        assert_eq!(a.board().dormant.len(), 4);
        a.undo();
        a.board().validate().unwrap();
        a.flush().unwrap();
        a.request_open(a.library.folder.join("Intervalo.nexo"));
        wait_for_io(a);
        assert!(
            crate::storage::backup::copies(&a.library.folder)
                .unwrap()
                .iter()
                .any(|c| c.board == "Teste.nexo")
        );
        a.request_open(old);
        wait_for_io(a);
        assert_eq!(a.board().dormant.len(), 2);
        let db = rusqlite::Connection::open_with_flags(
            &a.path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .unwrap();
        assert_eq!(
            db.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
                .unwrap(),
            12
        );
        drop(db);
        a.switch_pin(x);
        assert!(a.board().cords.is_empty());
        a.switch_pin(y);
        assert_eq!(a.board().cords, before.cords);
        a.switch_pin(x);
        a.editor.board.delete_image(y);
        a.switch_pin(x);
        assert!(a.board().cords.is_empty() && a.board().dormant.is_empty());
        a.board().validate().unwrap();
    })
}
#[test]
#[ignore = "requer desktop Windows"]
fn rodada_bordas_e_curvas() -> Result<()> {
    with_window(|a| {
        let p = Point::new;
        let v = a.view();
        let center = v / 2.;
        for key in [76, 65, 67] {
            a.escape();
            a.tool_key(key);
            let start = if key == 67 {
                a.editor.board.add_pin(a.world(center));
                center
            } else {
                center - p(150., 100.)
            };
            assert!(a.start_left(start, false, false));
            for d in [p(1., 0.), p(-1., 0.), p(0., 1.), p(0., -1.)] {
                let edge = center + p(d.x * (center.x - 3.), d.y * (center.y - 3.));
                a.move_cursor(edge, false);
                a.edge_time = Some(Instant::now() - std::time::Duration::from_millis(16));
                let old = a.camera.center;
                a.frame();
                let delta = a.camera.center - old;
                assert!(delta.x * d.x + delta.y * d.y > 0.);
                a.move_cursor(center, false);
                a.frame();
                assert!(a.edge_velocity().is_none());
                assert!(a.dragging());
            }
            if key == 67 {
                let target = center + p(200., 0.);
                a.editor.board.add_pin(a.world(target));
                a.finish_gesture(target);
                assert_eq!(a.board().cords.len(), 1);
                continue;
            }
            a.finish_gesture(center);
            let count = a.board().images.len();
            let (id, x, y) = a.selected_line().unwrap();
            let q = (x + y) / 2.;
            assert!(a.start_left(q, false, false));
            a.move_cursor(q + p(0., 45.), false);
            a.finish_gesture(q + p(0., 45.));
            assert_eq!(a.board().images.len(), count);
            assert!(
                a.board()
                    .image(id)
                    .unwrap()
                    .shape
                    .unwrap()
                    .bend
                    .unwrap()
                    .length()
                    > 40.
            );
            // Só a linha permanece ativa. Uma nova flecha exige reativar A.
            if key==65 {
                assert!(matches!(a.tool,Tool::Select));
                a.tool_key(key);
            } else {
                assert!(matches!(a.tool,Tool::Line));
            }
            assert!(a.start_left(center + p(50., 0.), false, false));
            a.move_cursor(center + p(95., 60.), false);
            a.finish_gesture(center + p(95., 60.));
            assert_eq!(a.board().images.len(), count + 1);
        }
    })
}
#[test]
#[ignore = "requer desktop Windows"]
fn transicao_biblioteca() -> Result<()> {
    with_window(|a|{
        a.settings.claro=true;
        a.settings.fundos.insert(App::chave_fundo(&a.path),crate::model::Ink{rgb:0xabcdef,alpha:1.});
        assert!(a.nav_click(Point::new(40.,38.),false));
        a.frame();
        assert!(a.carga.open);
        wait_for_io(a);
        a.frame();
        assert!(a.home() && !a.carga.open && a.graphics.claro.get());
        assert_eq!(a.fundo_salvo(&a.library.folder.join("Teste.nexo")).rgb,0xabcdef);
        assert!(a.nav_click(Point::new(140.,218.),false));
        a.frame();
        assert!(a.carga.open);
        wait_for_io(a);
        a.frame();
        assert!(!a.home() && !a.carga.open);
    })
}

#[test]
#[ignore = "requer desktop Windows"]
fn rolagem_configuracoes() -> Result<()> {
    with_window(|a|{
        a.menu=true;
        a.settings.ui_percent=150;
        a.apply_ui_zoom();
        a.settings.categorias=[true;3];
        let r=a.settings_rect();
        assert!(r.top>=7.99 && r.bottom<=a.view().y as f32);
        let p=Point::new(200.,r.bottom as f64-60.);
        assert!(inside(p+Point::new(0.,36.),App::botao_feedback(r,0.)));
        assert!(!a.roda_configuracoes(Point::new(500.,200.),-120.));
        assert!(a.roda_configuracoes(p,-1200.));
        assert!(a.menu_scroll>0.);
        assert_eq!(a.opcao_em(p),Some(6));
        assert_eq!(a.opcao_em(Point::new(200.,p.y-36.)),Some(5));
        a.frame();
        assert!(a.roda_configuracoes(p,1200.));
        assert_eq!(a.menu_scroll,0.);
        assert!(a.roda_configuracoes(p,-1200.));
        a.settings.ui_percent=80;
        a.apply_ui_zoom();
        assert_eq!(a.menu_scroll,0.);
        a.frame();
    })
}

#[test]
#[ignore = "requer desktop Windows"]
fn animacao_categorias() -> Result<()> {
    with_window(|a|{
        a.menu=true;
        for (k,n) in [1,8,12].into_iter().enumerate() {
            for abrir in [false,true] {
                let r=a.settings_rect();
                let y=r.top+24.+36.*a.linha_menu(n).unwrap() as f32;
                // A área continua interativa nos dois estados, sem dica redundante.
                let titulo = Point::new(360., y as f64) * a.menu_factor();
                assert_eq!(a.hint_at(titulo).map(|(_, texto)| texto), Some(""));
                a.move_cursor(titulo, false);
                assert!(!a.tip.visible && a.tip.delay() == u32::MAX);
                assert!(a.controls(titulo));
                assert_eq!(a.settings.categorias[k],abrir);
                // Amostra a metade do gesto e depois o estado final.
                a.transicoes[12+k].1.start=Some(Instant::now()-std::time::Duration::from_millis(90));
                let h=a.alturas_secoes()[k];
                assert!(h>0. && h<[216.,108.,108.][k]);
                a.frame();
                a.transicoes[12+k].1.start=Some(Instant::now()-std::time::Duration::from_millis(200));
                a.frame();
                assert_eq!(a.alturas_secoes()[k],if abrir {[216.,108.,108.][k]}else{0.});
                assert_eq!(a.settings_rect().bottom,r.bottom);
            }
        }
    })
}

#[test]
#[ignore = "requer desktop Windows"]
fn categorias_compactas() -> Result<()> {
    with_window(|a|{
        // O rodapé não se desloca ao expandir as categorias.
        let base=a.settings_rect().bottom;
        a.menu=true;
        assert_eq!(a.settings.categorias,[true;3]);
        for mascara in [0,1,3,2,6,7,5,4,0] {
            for (k,n) in [1,8,12].into_iter().enumerate(){
                if a.settings.categorias[k] != (mascara & (1<<k)!=0) {
                    let y=a.settings_rect().top+24.+36.*a.linha_menu(n).unwrap() as f32;
                    assert!(a.controls(Point::new(360.,y as f64)*a.menu_factor()));
                }
            }
            assert_eq!(base,a.settings_rect().bottom);
            assert_eq!(a.settings.categorias,[(mascara&1)!=0,(mascara&2)!=0,(mascara&4)!=0]);
            assert_eq!(read_settings(&a.library.folder).categorias,a.settings.categorias);
            let r=a.settings_rect();
            assert_eq!(a.opcao_em(Point::new(200.,r.bottom as f64-60.)),Some(6));
            a.frame();
        }
    })
}

#[test]
#[ignore = "requer desktop Windows"]
fn grade_e_cores() -> Result<()> {
    with_window(|a|{
        a.settings.categorias=[true;3];
        a.menu=true;
        let y=a.settings_rect().top as f64;
        let clicar=|a:&mut App,x,dy|{a.start_left(Point::new(x,y+dy),false,false);};
        clicar(a,360.,96.);
        assert!(read_settings(&a.library.folder).claro);
        a.frame();
        assert!(a.graphics.claro.get());
        clicar(a,224.,132.);
        assert!(a.picker.is_none());
        for (x,modo) in [(317.,1),(359.,2),(275.,0)] {
            clicar(a,x,132.);
            assert_eq!(a.modo_grade(),modo);
            a.frame();
            let s=read_settings(&a.library.folder);
            assert_eq!((s.grid,s.linhas),(modo>0,modo==2));
            let k=usize::from(modo!=0);
            clicar(a,190.+34.*k as f64,132.);
            assert!(a.picker.is_some());
            a.picker_char(1);
            for c in "3479BC".encode_utf16(){a.picker_char(c);}
            a.frame();
            a.picker_char(13);
            let salvas=read_settings(&a.library.folder);
            if k==0 {
                assert_eq!(salvas.fundos[&App::chave_fundo(&a.path)].rgb,0x3479bc);
                assert_eq!(a.fundo_salvo(&a.library.folder.join("Outro.nexo")).rgb,0);
            }else{assert_eq!(salvas.cores_quadro[k].rgb,0x3479bc);}
        }
        assert_eq!(a.settings.cores_quadro[1].rgb,0x3479bc);
        // Inverte antes de terminar a transição e verifica o repouso.
        clicar(a,359.,132.);
        clicar(a,317.,132.);
        clicar(a,260.,168.);
        clicar(a,260.,168.);
        assert!(a.transicoes[0].1.start.is_some() && a.transicoes[1].1.start.is_some());
        a.frame();
        std::thread::sleep(std::time::Duration::from_millis(205));
        a.frame();
        assert!(a.transicoes.iter().all(|(_,s)|s.start.is_none()));
        assert_eq!(a.modo_grade(),1);
        assert!(a.settings.grain);
    })
}

#[test]
#[ignore = "requer desktop Windows"]
fn rodada_preferencias() -> Result<()> {
    with_window(|a| {
        let p = Point::new;
        a.settings.categorias=[true;3];
        a.menu = true;
        let y = a.settings_rect().top as f64;
        for dy in [276., 240., 384., 276.] {
            a.start_left(p(365., y + dy), false, false);
        }
        let s = read_settings(&a.library.folder);
        assert!(!s.fade && !s.tips && s.intensity == 80);
        a.frame();
        a.menu = false;
        a.create_text(p(400., 160.), "Teste de fontes", true);
        a.writing.as_mut().unwrap().font_search = Some(String::new());
        assert!(a.filtered().len() > 2);
        a.frame();
        a.writing.as_mut().unwrap().font_search = None;
        let id = a.writing.as_ref().unwrap().id;
        assert!(a.bar().is_none());
        a.finish_edit();
        let r = a.bar().unwrap().0;
        a.start_left(p(r.left as f64+24.,r.top as f64+20.),false,false);
        assert!(a.board().image(id).unwrap().pin.is_some());
        let pin = a.editor.board.add_pin(a.world(p(340., 330.)));
        let pin2 = a.editor.board.add_pin(a.world(p(810., 330.)));
        a.editor.board.connect(pin, pin2);
        a.select_only(pin);
        let b = a.bar().unwrap().0;
        let q = p(b.left as f64 + 144., b.top as f64 + 20.);
        assert_eq!(a.hint_at(q).unwrap().1, "Aumentar tamanho");
        a.move_cursor(q, false);
        a.frame();
        assert_eq!(a.tip.delay(), u32::MAX);
        a.settings.tips = true;
        a.settings.fade = true;
        a.move_cursor(q, false);
        assert!(a.tip.delay() <= 600);
        for z in [0.1, 1., 4.] {
            a.camera.zoom = z;
            let tip = a.screen(a.board().pin_position(pin).unwrap());
            assert_eq!(a.pin_near(tip - p(12., 0.), 9.), Some(pin));
            assert_eq!(a.pin_near(tip - p(200., 0.), 9.), None);
            let (x, y) = a.endpoints(a.board().cords[0].id).unwrap();
            assert!(a.cord_near((x + y) / 2. + p(0., 10.), 8.).is_some());
            assert!(a.cord_near((x + y) / 2. + p(0., 50.), 8.).is_none());
        }
        a.camera.zoom = 1.;
        a.frame();
    })
}
// Mede o que foi efetivamente pintado sem ler a tela do usuário.
fn superficie_ui(c:&windows::Win32::Graphics::Direct2D::ID2D1DeviceContext)->(
    windows::Win32::Graphics::Direct2D::ID2D1Bitmap1,
    windows::Win32::Graphics::Direct2D::ID2D1Bitmap1,
){
    use windows::Win32::Graphics::{Direct2D::{Common::*, *}, Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM};
    unsafe {
        let size=D2D_SIZE_U{width:1184,height:761};
        let props=|flags|D2D1_BITMAP_PROPERTIES1{
            pixelFormat:D2D1_PIXEL_FORMAT{format:DXGI_FORMAT_B8G8R8A8_UNORM,alphaMode:D2D1_ALPHA_MODE_IGNORE},
            dpiX:96., dpiY:96., bitmapOptions:flags,..Default::default()
        };
        let alvo=c.CreateBitmap(size,None,0,&props(D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW)).unwrap();
        let leitor=c.CreateBitmap(size,None,0,&props(D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW)).unwrap();
        (alvo,leitor)
    }
}

#[test]
#[ignore = "requer Direct2D em uma janela de teste"]
fn movimento_dicas_barra() -> Result<()> {
    use windows::Win32::Graphics::Direct2D::D2D1_MAP_OPTIONS_READ;
    // Alimenta a mesma barra usada na sessão. Não abre o guia e não força o índice da animação.
    with_window(|a| unsafe {
        let c=a.graphics.context.clone();
        let anterior=c.GetTarget().unwrap();
        let (alvo,leitor)=superficie_ui(&c);
        c.SetTarget(&alvo);
        a.settings.grid=false;
        let ler=|a:&App,y:f32|{
            let z=a.graphics.scale;
            let x=(91.*z)as usize;
            let topo=(y*z)as usize;
            let largura=(285.*z)as usize;
            let altura=(149.*z)as usize;
            leitor.CopyFromBitmap(None,&alvo,None).unwrap();
            let m=leitor.Map(D2D1_MAP_OPTIONS_READ).unwrap();
            let mut dados=Vec::with_capacity(largura*altura*4);
            for n in topo..topo+altura{
                dados.extend_from_slice(std::slice::from_raw_parts(m.bits.add(n*m.pitch as usize+x*4),largura*4));
            }
            leitor.Unmap().unwrap();dados
        };
        let ms=std::time::Duration::from_millis;
        let mut custos=Vec::new();
        for k in 0..12{
            let cy=a.sidebar()+6.+(k as f32+0.5)*a.step_tool();
            let topo=(cy-130.).clamp(8.,(a.view().y as f32-268.).max(8.))+10.;
            a.move_cursor(Point::new(43.,cy as f64),false);
            a.frame();
            if k==0{
                assert!(a.exemplo.is_none());
                std::thread::sleep(ms(530));a.status_changed();a.frame();
            }
            assert!(!a.ajuda_aberta());
            if k == 11 {
                assert!(a.tip.visible && a.exemplo.is_none() && !a.proxima_cena());
                continue;
            }
            let cena=a.exemplo.as_ref().expect("Dica da barra ausente");
            assert_eq!(cena.id,k);
            let inicio=cena.indice;
            let antes=ler(a,topo);
            let inicio_tempo=Instant::now();
            while inicio_tempo.elapsed()<ms(1170){
                std::thread::sleep(ms(a.poll_delay().clamp(1,40) as u64));
                if a.status_changed(){let t=Instant::now();a.frame();custos.push(t.elapsed().as_secs_f64()*1000.);}
            }
            let fim=a.exemplo.as_ref().unwrap().indice;
            assert!(fim>inicio);
            let depois=ler(a,topo);
            let delta=antes.chunks_exact(4).zip(depois.chunks_exact(4)).filter(|(a,b)|a!=b).count();
            println!("DICA {k}: {inicio} -> {fim}, pixels diferentes {delta}");
            assert!(delta>30,"Dica {k} estática");
        }
        a.move_cursor(Point::new(690.,435.),false);a.frame();
        assert!(a.exemplo.is_none()&&!a.proxima_cena());
        custos.sort_by(f64::total_cmp);
        println!("TEMPO_DICAS n={} p50={:.2} p95={:.2} ms",custos.len(),custos[custos.len()/2],custos[custos.len()*95/100]);
        c.SetTarget(&anterior);
    })
}

#[test]
#[ignore = "requer Direct2D em uma janela de teste"]
fn cartao_da_dica_na_barra() -> Result<()> {
    use windows::Win32::Graphics::Direct2D::D2D1_MAP_OPTIONS_READ;
    with_window(|a| unsafe {
        // Lê somente o alvo sintético. A dica deve manter a mesma forma da barra nos dois temas.
        let c = a.graphics.context.clone();
        let anterior = c.GetTarget().unwrap();
        let (alvo, leitor) = superficie_ui(&c);
        c.SetTarget(&alvo);
        a.settings.grid = false;
        let cy = a.sidebar() + 6. + 3.5 * a.step_tool();
        a.move_cursor(Point::new(43., cy as f64), false);
        a.frame();
        std::thread::sleep(std::time::Duration::from_millis(530));
        a.status_changed();
        for claro in [false, true] {
            for textura in [false, true] {
                a.settings.claro = claro;
                a.settings.grain = textura;
                a.frame();
                assert_eq!(a.exemplo.as_ref().unwrap().id, 3);
                leitor.CopyFromBitmap(None, &alvo, None).unwrap();
                let mapa = leitor.Map(D2D1_MAP_OPTIONS_READ).unwrap();
                let z = a.graphics.scale;
                let pixel = |x: usize, y: usize| {
                    let u = (x as f32 * z) as usize;
                    let v = ((cy - 130. + y as f32) * z) as usize;
                    *mapa.bits.add(v * mapa.pitch as usize + u * 4)
                };
                let tecla = pixel(363, 184);
                let fundo = if claro { 250u8 } else { 16u8 };
                let mut amostras = Vec::new();
                for y in 172..196 {
                    for x in 176..312 { amostras.push(pixel(x, y)); }
                }
                let contagem = amostras.iter().filter(|&&c| c != fundo).count();
                let largura = (75..415).filter(|&x| pixel(x, 184) != 0).count();
                let altura = (0..270).filter(|&y| pixel(86, y) != 0).count();
                leitor.Unmap().unwrap();
                println!("Cartão Windows claro={claro} grão={textura}: {largura}x{altura} tecla={tecla} textura={contagem}");
                assert_eq!(tecla, if claro { 218 } else { 36 });
                assert!((302..=306).contains(&largura) && (254..=262).contains(&altura));
                assert!(amostras.iter().all(|c| c.abs_diff(fundo) <= 5));
                assert_eq!(contagem > 0, textura);
            }
        }
        c.SetTarget(&anterior);
    })
}

#[test]
#[ignore = "requer desktop Windows"]
fn aparencia_carregamento() -> Result<()> {
    use windows::Win32::Graphics::Direct2D::D2D1_MAP_OPTIONS_READ;
    // Lê a composição do Direct2D em memória, sem capturar a área de trabalho.
    with_window(|a| unsafe {
        let g=&a.graphics;
        let c=&g.context;
        let anterior=c.GetTarget().unwrap();
        let (alvo,leitor)=superficie_ui(c);
        c.SetTarget(&alvo);
        for claro in [false,true] {
            a.settings.claro=claro;
            for y in [112.,73.] {
                a.carga_y=y;
                for fase in [0.,0.5,1.] {
                    // Congela a animação num instante intermediário sem depender da velocidade da máquina.
                    a.carga=Slide{open:fase>0.,from:fase,start:Some(Instant::now()),duration_ms:Some(600000)};
                    g.begin();
                    g.claro.set(claro);
                    c.Clear(Some(&color(0.5,0.5,0.5,1.)));
                    a.overlay();
                    c.EndDraw(None,None).unwrap();
                    assert_eq!(g.claro.get(),claro);
                    leitor.CopyFromBitmap(None,&alvo,None).unwrap();
                    let m=leitor.Map(D2D1_MAP_OPTIONS_READ).unwrap();
                    let amostra=|dx:f64,dy:f64|{
                        let x=((a.view().x/2.+dx)*g.scale as f64).round()as usize;
                        let y=((y as f64+dy)*g.scale as f64).round()as usize;
                        *m.bits.add(y*m.pitch as usize + x*4)
                    };
                    let fundo=amostra(0.,12.);
                    let pontos=[-8.,0.,8.].map(|x|amostra(x,0.));
                    leitor.Unmap().unwrap();
                    println!("claro={claro} altura={y} fase={fase} fundo={fundo} pontos={pontos:?}");
                    let contraste=|v:u8|if claro{v as i32 - 128}else{128 - v as i32};
                    assert!((contraste(fundo)as f32-120.*fase).abs()<9.);
                    assert!(pontos.iter().all(|&v| (contraste(v)as f32) <= 3.-65.*fase));
                }
            }
        }
        c.SetTarget(&anterior);
        a.carga=Slide::default();
    })
}

#[test]
#[ignore = "requer desktop Windows"]
fn indicador_importacao_e_grade() -> Result<()> {
    with_window(|a| {
        let bytes=include_bytes!("../recursos/nexo_pino.png").to_vec();
        a.tool=Tool::Hand;
        a.import_async(vec![],vec![bytes],Point::new(220.,260.));
        assert!(a.busy() && a.library.image_loading);
        a.frame();
        assert!(a.library.loading_since.is_some() && a.carga.open);
        wait_for_io(a);
        a.frame();
        assert!(a.tool==Tool::Select);
        assert!(!a.library.image_loading && a.library.loading_since.is_none() && !a.carga.open);
        std::thread::sleep(std::time::Duration::from_millis(210));
        a.frame();
        assert_eq!(a.carga.amount(),0.);
        let id=a.board().images[0].id;
        a.switch_pin(id);
        a.context_at(a.screen(a.board().pin_position(id).unwrap()));
        assert_eq!(a.popup,1);
        let ponto = a.board().pin_position(id).unwrap();
        a.camera.center = ponto - Point::new(70., 100.);
        let b=a.pins_box();
        assert!(b.bottom < a.screen(ponto).y as f32);
        a.frame();
        // A âncora acompanha a redução do zoom.
        a.camera.zoom *= 0.5;
        let novo = a.pins_box();
        assert_ne!(novo.left, b.left);
        for zoom in [0.01,0.5,1.,4.] {
            a.camera.zoom=zoom;
            let menu=a.pins_box();
            let tamanho=a.board().image(id).unwrap().pin.as_ref().unwrap().size;
            let topo=a.screen(ponto).y-tamanho*a.logical_camera().zoom*Pin::TIP.y/Pin::WIDTH;
            if topo>=64. {assert!((topo-menu.bottom as f64-12.).abs()<0.01);}
            a.popup=0;
            let q=a.screen(ponto);
            assert!(a.start_left(q,false,false));
            a.move_cursor(q+Point::new(6.,0.),true);
            let barra=a.pins_box();
            for k in 0..9 {
                let cell=a.pin_cell(barra,k);
                assert!(cell.top>barra.bottom && cell.right<=a.view().x as f32);
                for j in 0..k {
                    let outro=a.pin_cell(barra,j);
                    assert!(cell.left>=outro.right || cell.right<=outro.left ||
                        cell.top>=outro.bottom || cell.bottom<=outro.top);
                }
            }
            a.frame();
            a.cancel_gesture();
            a.context_at(q);
        }
        a.frame();
        a.escape();
    })
}
#[test]
#[ignore = "requer desktop Windows"]
fn rodada_detalhe() -> Result<()> {
    with_window(|a| {
        let bytes = include_bytes!("../recursos/nexo_pino.png").to_vec();
        let pix = crate::media::decode(&bytes, 8192).unwrap();
        let full = pix.w;
        a.import(vec![(bytes.clone(), pix)], Point::new(420., 270.));
        for (zoom, w) in [(0.1, 128), (0.38, 256), (0.7, 512), (2., full), (0.1, 128)] {
            a.camera.zoom = zoom;
            a.frame();
            let start = Instant::now();
            while a.detail.pending() {
                a.status_changed();
                std::thread::sleep(std::time::Duration::from_millis(5));
                assert!(start.elapsed().as_secs() < 5);
            }
            let i = &a.board().images[0];
            let original = &a.bitmaps[&i.asset];
            let durante = a.detail.durante_zoom(i, i.size * zoom, original);
            assert_eq!(unsafe { durante.GetPixelSize() }.width, w);
            let pic = a.detail.choose(i, i.size * zoom, original);
            assert_eq!(unsafe { pic.GetPixelSize() }.width, w);
            assert_eq!(unsafe { original.GetPixelSize() }.width, full);
            assert_eq!(a.assets[&i.asset].as_ref(), &bytes);
            a.frame();
            assert!(!a.detail.pending());
        }
    })
}
#[test]
#[ignore = "requer desktop Windows"]
fn rodada_importacao() -> Result<()> {
    with_window(|a| {
        let wait = |a: &mut App| {
            let now = Instant::now();
            while a.busy() {
                a.status_changed();
                assert!(now.elapsed().as_secs() < 6);
                std::thread::sleep(std::time::Duration::from_millis(8))
            }
            a.frame();
        };
        let path = a.path.clone();
        a.create_text(Point::new(380., 300.), "Original", false);
        a.nav_click(Point::new(40., 38.), false);
        wait_for_io(a);
        let tmp = tempfile::tempdir_in("target").unwrap();
        let file = tmp.path().join("Teste.nexo");
        crate::storage::export_one(&path, &file, crate::model::Ink{rgb:0,alpha:1.}).unwrap();
        for (n, label) in [
            (0, "Nenhum quadro"),
            (3, "Nenhum quadro"),
            (2, "Importação concluída"),
        ] {
            a.start_backup(file.clone(), false);
            wait(a);
            assert!(a.modal());
            a.nav_click(
                a.view() / 2. + Point::new(-117. + 78. * n as f64, 32.),
                false,
            );
            wait(a);
            assert!(
                a.message.as_deref().unwrap_or_default().starts_with(label),
                "{:?}",
                a.message
            );
        }
        assert!(a.library.folder.join("Teste - importado 1.nexo").is_file());
        let bad = tmp.path().join("inválido.nexo");
        std::fs::write(&bad, b"invalido").unwrap();
        a.start_backup(bad, false);
        wait(a);
        assert!(a.message.take().unwrap().starts_with("Falha ao importar"));
        assert!(crate::storage::preview(&path).is_ok());
    })
}

// Um clique liga a seleção inteira e um único desfazer remove o lote.
#[test]
#[ignore = "requer desktop Windows"]
fn cordas_em_lote() -> Result<()> {
    with_window(|a| {
        let ids = [350., 550., 750.].map(|x| a.editor.board.add_pin(a.world(Point::new(x, 300.))));
        let [u,v,d] = ids;
        let destino = a.screen(a.board().pin_position(d).unwrap());
        a.select_group([u,v].into_iter().collect());
        a.tool_key(67);
        assert!(a.settings.rope);
        assert!(a.start_left(destino,false,false));
        a.frame();
        a.finish_gesture(destino);
        assert_eq!(a.board().cords.len(),2);
        assert!(a.board().cords.iter().all(|c| c.rope && c.to == d));
        assert!(a.tool == Tool::Cord && !a.cord_menu);
        a.move_cursor(destino,false);
        assert!(a.tool==Tool::Cord);
        a.move_cursor(destino+Point::new(80.,80.),false);
        assert!(a.tool == Tool::Select && !a.cord_menu);
        a.undo();
        assert!(a.board().cords.is_empty());
        a.redo();
        assert_eq!(a.board().cords.len(),2);
        a.undo();
        a.select_group([u,v].into_iter().collect());
        a.tool_key(67);
        a.settings.rope = false;
        let inicio = a.screen(a.board().pin_position(u).unwrap());
        assert!(a.start_left(inicio,false,false));
        a.move_cursor(destino,false);
        a.finish_gesture(destino);
        assert_eq!(a.board().cords.len(),2);
        assert!(a.board().cords.iter().all(|c| !c.rope && c.to == d));
        assert!(a.tool == Tool::Cord && !a.cord_menu);
        a.move_cursor(destino,false);
        assert!(a.tool==Tool::Cord);
        a.move_cursor(destino+Point::new(80.,80.),false);
        assert!(a.tool == Tool::Select && !a.cord_menu);
        a.undo();
        a.select_only(u);
        a.tool_key(67);
        assert!(a.start_left(inicio,false,false));
        a.finish_gesture(inicio);
        assert!(a.tool == Tool::Cord && a.board().cords.is_empty());
        assert!(a.start_left(inicio,false,false));
        a.finish_gesture(destino);
        assert_eq!(a.board().cords.len(),1);
        // Emenda uma segunda corda sem mover o pino de destino.
        assert!(a.start_left(destino,false,false));
        let terceira=a.screen(a.board().pin_position(v).unwrap());
        a.move_cursor(terceira,false);
        a.finish_gesture(terceira);
        assert_eq!(a.board().cords.len(),2);
        assert_eq!(a.screen(a.board().pin_position(d).unwrap()),destino);
        let destino=terceira;
        assert!(a.tool == Tool::Cord && !a.cord_menu);
        a.move_cursor(destino,false);
        assert!(a.tool==Tool::Cord);
        a.move_cursor(destino+Point::new(80.,80.),false);
        assert!(a.tool == Tool::Select && !a.cord_menu);
    })
}

// Confere os limites de clique e a distância entre a barra e a alça.
#[test]
#[ignore = "requer desktop Windows"]
fn barras_cor_direita() -> Result<()> {
    with_window(|a| {
        let p = Point::new;
        for key in [76,65] {
            a.escape();
            a.tool_key(key);
            let y = if key == 76 {200.} else {400.};
            a.start_left(p(350.,y),false,false);
            // WM_LBUTTONUP entrega o último movimento antes de concluir o gesto.
            a.move_cursor(p(680.,y+60.),false);
            a.finish_gesture(p(680.,y+60.));
            a.tool_key(86);
            let (r,_) = a.vector_bar().unwrap();
            let at = |x:f32| p((r.right-x) as _,(r.top+19.) as _);
            assert_eq!(r.right-r.left,302.);
            let inicial = u8::from(key==65);
            for (x, esperado, esquerda) in [(287.,1+inicial,true),(217.,2-inicial,true),(287.,1-inicial,false),(217.,inicial,false)] {
                a.vector_click(at(x));
                let (novo,forma)=a.vector_bar().unwrap();
                assert_eq!(novo.left,r.left);
                assert_eq!(forma.heads,esperado);
                if forma.heads==1 {assert_eq!(forma.reverse_x, esquerda);}
            }
            for zoom in [0.01,0.1,1.,4.] {
                a.camera.zoom=zoom;
                let (barra,_) = a.vector_bar().unwrap();
                assert!((barra.right-barra.left-302.).abs()<0.01);
                a.frame();
            }
            a.camera.zoom=1.;
            a.vector_click(at(252.));
            assert!(a.vector_bar().unwrap().1.dashed);
            a.frame();
            a.vector_click(at(27.));
            assert!(a.picker.is_some());
            a.picker_char(27);
        }
        a.escape();
        let bytes = include_bytes!("../recursos/nexo_pino.png").to_vec();
        let pix = crate::media::decode(&bytes, 256).unwrap();
        a.import(vec![(bytes,pix)],p(480.,360.));
        let id = *a.selected.first().unwrap();
        a.switch_pin(id);
        a.editor.board.image_mut(id).unwrap().pin.as_mut().unwrap().size=60.;
        a.camera.center = a.board().pin_position(id).unwrap();
        for z in [0.1,1.,2.,4.] {
            a.camera.zoom=z;
            let (_,_,h)=a.rotation_handle().unwrap();
            let r=a.bar().unwrap().0;
            assert!(h.y > r.bottom as f64 || h.x < r.left as f64 || h.x > r.right as f64);
            a.frame();
        }
    })
}

// Mesma arte em texturas distintas. A geração e o envio à GPU ficam fora da medição.
#[test]
#[ignore = "ensaio local com janela Windows em release"]
fn stress_zoom_imagens() -> Result<()> {
    use std::time::Duration;
    with_window(|a| {
        let bytes = std::sync::Arc::new(include_bytes!("../recursos/nexo_pino.png").to_vec());
        let pix = crate::media::decode(&bytes,512).unwrap();
        let centro = a.view()/2.;
        // A abertura da interface é medida separadamente do zoom.
        let abrir = Instant::now();
        a.frame();
        println!("Abertura {:?}",abrir.elapsed());
        a.camera.center = Point::default();
        for n in [100usize,200,500,1000,2000] {
            let cols = ((n as f64 * 1.5).sqrt().ceil()) as usize;
            let rows = n.div_ceil(cols);
            let size = Point::new(512.,482.);
            while a.editor.board.images.len() < n {
                let id = a.editor.board.add_image(Point::default(),size);
                a.bitmaps.insert(id,a.graphics.upload(&pix).unwrap());
                a.assets.insert(id,bytes.clone());
            }
            for (j,i) in a.editor.board.images.iter_mut().enumerate() {
                i.position = Point::new(((j%cols) as f64-cols as f64/2.)*530.,
                    ((j/cols) as f64-rows as f64/2.)*500.);
            }
            for volta in 0..3 {
                a.camera.zoom=1.;
                a.tween=None;
                a.zoom(0.01,centro);
                let mut ms=Vec::new();
                let mut trabalho=Vec::new();
                for k in 0..90 {
                    unsafe {
                        let mut msg=MSG::default();
                        while PeekMessageW(&mut msg,None,0,0,PM_REMOVE).as_bool() {
                            let _=DispatchMessageW(&msg);
                        }
                    }
                    // Percorre a animação com passos idênticos, depois mantém todas visíveis.
                    if let Some(z)=a.tween.as_mut() { z.time=Instant::now()-Duration::from_millis((k*2).min(129)); }
                    let inicio=Instant::now();
                    a.frame();
                    let tempo=inicio.elapsed();
                    ms.push(tempo.as_secs_f64()*1000.);
                    if k>=65 {trabalho.push(tempo.saturating_sub(crate::graphics::ESPERA.get()).as_secs_f64()*1000.);}
                }
                assert!(a.camera.zoom<0.011 && a.message.is_none());
                ms.sort_by(f64::total_cmp);
                trabalho.sort_by(f64::total_cmp);
                let custo=trabalho[12];
                println!("ZOOM {n} volta={volta} custo={custo:.3} p50={:.2} p95={:.2} pico={:.2} acima33={}",ms[45],ms[85],ms[89],ms.iter().filter(|&&t| t>33.33).count());
            }
        }
        a.tween=None;
        a.editor=Editor::default();
        a.assets.clear();
        a.bitmaps.clear();
    })
}

// Exercita inversões antes do fim da animação e pausas para carregar níveis de detalhe.
#[test]
#[ignore = "requer cenas locais, GPU e janela real"]
fn stress_alta() -> Result<()> {
    use windows::Win32::System::{ProcessStatus::*,Threading::GetCurrentProcess,SystemInformation::*};
    use std::time::Duration;
    with_window(|a| {
        let limite:u32=std::env::var("NEXO_LIMITE").unwrap_or("3840".into()).parse().unwrap();
        let mut ram=0;
        let mut vram=0;
        let mut medir=|a:&App| unsafe {
            let mut m=PROCESS_MEMORY_COUNTERS::default();
            GetProcessMemoryInfo(GetCurrentProcess(),&mut m,std::mem::size_of_val(&m) as _).unwrap();
            ram=ram.max(m.WorkingSetSize>>20);
            let (uso,orcamento)=a.graphics.memoria_local().unwrap();
            vram=vram.max(uso>>20);
            let mut livre=MEMORYSTATUSEX::default();
            livre.dwLength=std::mem::size_of_val(&livre) as _;
            GlobalMemoryStatusEx(&mut livre).unwrap();
            assert!(livre.ullAvailPhys>1024*1024*1024 && uso+536870912<orcamento);
            (ram,vram)
        };
        a.frame();
        // O cursor central mantém o efeito de transparência durante as inversões.
        a.cursor=a.view()/2.;
        a.settings.fade=std::env::var_os("SEM_EFEITO").is_none();
        println!("INICIO {limite} {:?}",medir(a));
        for k in 0..64 {
            let bytes=std::fs::read(format!("../logs/cenas/{k}.jpg")).unwrap();
            let pixels=crate::media::decode(&bytes,limite).unwrap();
            assert_eq!(pixels.original,Point::new(3840.,2160.));
            let id=a.editor.board.add_image(Point::default(),Point::new(640.,360.));
            a.assets.insert(id,std::sync::Arc::new(bytes));
            a.bitmaps.insert(id,a.graphics.upload(&pixels).unwrap());
            medir(a);
        }
        let centro=a.view()/2.;
        for n in [100usize,200,500,1000,2000] {
            let cols=(n as f64).sqrt().ceil() as usize;
            let b=&mut a.editor.board;
            while b.images.len()<n {
                let asset=b.images[b.images.len()%64].asset;
                b.add_image(Point::default(),Point::new(640.,360.));
                b.images.last_mut().unwrap().asset=asset;
            }
            for (j,i) in b.images.iter_mut().enumerate() {
                i.position=Point::new(((j%cols) as f64-cols as f64/2.)*680.,((j/cols) as f64-cols as f64/2.)*400.);
                i.pin=Some(a.settings.pin.clone());
            }
            for j in b.cords.len()+1..n {
                b.connect(b.images[j-1].id,b.images[j].id).unwrap();
            }
            for perfil in 0..3 {
                a.settings.physics=perfil==2;
                for (j,c) in a.editor.board.cords.iter_mut().enumerate() {
                    c.rope=perfil>0 && j%2==0;
                    c.width=if c.rope {7.} else {2.};
                }
                a.sync_ropes();
                a.camera.center=Point::default();
                a.camera.zoom=1.;
                a.tween=None;
                let mut tempos=vec![];
                let mut custos=vec![];
                for k in 0..160 {
                    unsafe {
                        let mut msg=MSG::default();
                        while PeekMessageW(&mut msg,None,0,0,PM_REMOVE).as_bool() {
                            let _=DispatchMessageW(&msg);
                        }
                    }
                    let ini=Instant::now();
                    a.status_changed();
                    let fase=k%40;
                    if fase%10==0 { a.zoom(if fase%20==0 {0.01} else {100.},centro); }
                    if let Some(z)=a.tween.as_mut() {
                        z.time=Instant::now()-Duration::from_millis((fase%10)*if fase<20 {14} else {23});
                    }
                    a.frame();
                    let dt=ini.elapsed();
                    tempos.push(dt.as_secs_f64()*1000.);
                    custos.push(dt.saturating_sub(crate::graphics::ESPERA.get()).as_secs_f64()*1000.);
                    if k%5==0 {medir(a);}
                }
                assert!(a.message.is_none());
                tempos.sort_by(f64::total_cmp);
                custos.sort_by(f64::total_cmp);
                let (r,v)=medir(a);
                println!("ALTA {limite} {n} {perfil} {:.2} {:.2} {:.2} {} {r} {v}",custos[151],tempos[151],tempos[159],tempos.iter().filter(|&&t|t>33.33).count());
            }
        }
        a.tween=None;
        a.editor=Editor::default();
        a.assets.clear();
        a.bitmaps.clear();
    })
}

// Compara o custo da seleção com as mesmas 64 cenas em diferentes resoluções.
#[test]
#[ignore = "medição local com janela e cenas 4K"]
fn stress_selecao() -> Result<()> {
    with_window(|a| {
        let p=Point::new;
        let lado=std::env::var("NEXO_LADO").unwrap_or("3840".into()).parse().unwrap();
        a.frame();
        for k in 0..64 {
            let bytes=std::fs::read(format!("../logs/cenas/{k}.jpg")).unwrap();
            let id=a.editor.board.add_image(Point::default(),p(640.,360.));
            let pix=crate::media::decode(&bytes,lado).unwrap();
            a.bitmaps.insert(id,a.graphics.upload(&pix).unwrap());
        }
        for n in [500usize,1000,2000] {
            let cols=(n as f64).sqrt().ceil() as usize;
            let b=&mut a.editor.board;
            while b.images.len()<n {
                let asset=b.images[b.images.len()%64].asset;
                b.add_image(Point::default(),p(640.,360.));
                b.images.last_mut().unwrap().asset=asset;
            }
            for (j,i) in b.images.iter_mut().enumerate() {
                i.position=p(((j%cols) as f64-cols as f64/2.)*680.,((j/cols) as f64-cols as f64/2.)*400.);
                i.pin=Some(a.settings.pin.clone());
            }
            for j in b.cords.len()+1..n {
                b.connect(b.images[j-1].id,b.images[j].id).unwrap();
                let c=b.cords.last_mut().unwrap();
                c.rope=j%2==0;
                c.width=if c.rope {7.} else {2.};
            }
            a.camera.center=Point::default();
            a.camera.zoom=0.028;
            a.sync_ropes();
            let centro=a.view()/2.;
            let inicio=centro-p(460.,280.);
            let fim=centro+p(460.,280.);
            for fase in 0..4 {
                if fase==1 {assert!(a.start_left(inicio,false,false));}
                if fase==3 {a.gesture=Some(Gesture::Move{before:a.board().clone(),start:a.world(centro)});}
                let mut tempos=vec![];
                let mut custos=vec![];
                for k in 0..65 {
                    unsafe {
                        let mut msg=MSG::default();
                        while PeekMessageW(&mut msg,None,0,0,PM_REMOVE).as_bool(){let _=DispatchMessageW(&msg);}
                    }
                    let ini=Instant::now();
                    let dx=(k as f64*0.2).sin()*20.;
                    a.move_cursor(if fase==1 {fim+p(dx,0.)} else {centro+p(dx,10.)},false);
                    a.frame();
                    let dt=ini.elapsed();
                    if k>=5 {
                        tempos.push(dt.as_secs_f64()*1000.);
                        custos.push(dt.saturating_sub(crate::graphics::ESPERA.get()).as_secs_f64()*1000.);
                    }
                }
                if fase==1 {a.finish_gesture(fim);}
                if fase>0 {assert_eq!(a.selected.len(),n);}
                tempos.sort_by(f64::total_cmp);
                custos.sort_by(f64::total_cmp);
                println!("SEL {lado} {n} {fase} {:.2} {:.2} {:.2}",custos[29],tempos[56],tempos[59]);
            }
            a.cancel_gesture();
            a.escape();
        }
        a.editor=Editor::default();
        a.bitmaps.clear();
    })
}

// O deslocamento horizontal em tela define o gesto, sem temporizador.
#[test]
#[ignore = "requer desktop Windows"]
fn tolerancia_texto_e_nome() -> Result<()> {
    with_window(|a| {
        let dir = &a.library.folder;
        assert!(path_for_new(dir).ends_with("Quadro.nexo"));
        std::fs::write(dir.join("Quadro.nexo"), []).unwrap();
        assert!(path_for_new(dir).ends_with("Quadro 2.nexo"));
        let p = Point::new(420.,300.);
        for (dx,modo) in [(9.,1),(120.,2)] {
            a.tool_key(84);
            assert!(a.start_left(p,false,false));
            let fim = p+Point::new(dx,14.);
            a.move_cursor(fim,false);
            a.finish_gesture(fim);
            let id = a.writing.as_ref().unwrap().id;
            assert!(a.bar().is_none());
            assert_eq!(a.board().image(id).unwrap().text.as_ref().unwrap().auto_size,modo);
            let b=a.buttons()[2];
            let q=Point::new((b.left+12.) as _,(b.top+10.) as _);
            let tamanho=|a:&App|a.writing.as_ref().unwrap().doc.selected_style().size;
            let t=tamanho(a);
            assert!(a.iniciar_numero(q));
            a.move_cursor(q+Point::new(15.,0.),false);
            assert_eq!(tamanho(a),t+3);
            a.move_cursor(q-Point::new(5.,0.),false);
            a.finish_gesture(q-Point::new(5.,0.));
            assert_eq!(tamanho(a),t-1);
            a.frame();
            a.finish_edit();
        }
    })
}

#[test]
#[ignore = "requer desktop Windows"]
fn area_cordas_1100() -> Result<()> {
    with_window(|a| {
        let p = Point::new;
        // Dois textos, um terceiro bloqueado e uma nota, todos sem pino.
        let [um, dois, travado] = [185., 320., 448.].map(|y| {
            let pos = a.world(p(300., y));
            let id = a.editor.board.add_text(pos, crate::rich::RichText::new("origem"));
            a.editor.board.image_mut(id).unwrap().size = p(145., 70.);
            id
        });
        a.editor.board.image_mut(travado).unwrap().locked = true;
        a.create_note(p(720., 245.));
        a.finish_edit();
        a.escape();
        let alvo = a.board().images.last().unwrap().id;
        let antes = a.board().clone();
        let destino = a.screen(a.board().image(alvo).unwrap().frame().center);
        for cancelar in [true, false] {
            a.tool_key(67);
            assert!(a.start_left(p(240., 147.), false, false));
            a.move_cursor(p(550., 537.), false);
            a.frame();
            a.finish_gesture(p(550., 537.));
            assert_eq!(a.selected, [um, dois].into_iter().collect());
            assert_eq!(a.board(), &antes);
            a.move_cursor(destino, false);
            a.frame();
            if cancelar {
                a.escape();
                assert_eq!(a.board(), &antes);
                continue;
            }
            assert!(a.start_left(destino, false, false));
            a.finish_gesture(destino);
            assert_eq!(a.board().cords.len(), 2);
            assert!(a.board().cords.iter().all(|c| c.to == alvo && c.rope));
            assert!(a.board().image(travado).unwrap().pin.is_none());
            let feito = a.board().clone();
            a.undo();
            assert!(a.board().cords.is_empty());
            assert!(a.board().images.iter().all(|i| i.pin.is_none()));
            a.redo();
            assert_eq!(a.board(), &feito);
        }
    })
}

#[test]
#[ignore = "requer desktop Windows"]
fn multiplos_pinos_1100() -> Result<()> {
    with_window(|a| {
        let p = Point::new;
        a.create_note(p(240., 270.));
        a.finish_edit();
        a.escape();
        let dono = a.board().images[0].id;
        let destino = a.editor.board.add_pin(a.world(p(835., 380.)));
        let clique = |a: &mut App, pos:Point| {
            if a.start_left(pos, false, false) { a.finish_gesture(pos); }
        };
        let pos = |a:&App,id| a.screen(a.board().pin_position(id).unwrap());
        let centro = a.screen(a.board().image(dono).unwrap().frame().center);
        a.tool_key(80);
        clique(a, centro);
        let primeiro = pos(a,dono);
        let outro = centro + p(58.,48.);
        clique(a, outro);
        let extra = a.board().image(dono).unwrap().pinos_extras[0].0;
        assert!((pos(a,extra) - outro).length() < 0.001);
        assert_eq!(pos(a,dono), primeiro);
        assert_eq!(a.pin_at(outro), Some(extra));
        clique(a, outro);
        assert_eq!(a.pin_context_id, Some(extra));
        assert_eq!(a.selected, [dono].into());
        let r = a.pins_box();
        clique(a, p(r.left as f64 + 147., r.top as f64 + 21.));
        let tinta = crate::model::Ink { rgb:0x2499ac, alpha:0.65 };
        a.tint_pins(tinta, true, true);
        let i = a.board().image(dono).unwrap();
        assert_eq!(i.pino(extra).unwrap().color, tinta.rgb);
        assert_eq!(i.pino(extra).unwrap().size, 40.);
        assert_eq!(i.pino(dono).unwrap().size, 36.);
        assert_ne!(i.pino(dono).unwrap().color, tinta.rgb);
        a.escape();
        a.tool_key(67);
        clique(a, outro);
        clique(a, pos(a,destino));
        assert_eq!(a.board().cords[0].from, extra);
        a.escape();
        a.frame();
        assert_eq!(a.anchors().len(), 3);
        let n = a.board().cords[0].id;
        assert_eq!(a.endpoints(n).unwrap().0, a.screen(a.board().no_pino(extra).unwrap()));
        assert!(a.start_left(outro,false,false));
        let novo = centro - p(58., 0.);
        a.move_cursor(novo,false);
        a.finish_gesture(novo);
        assert!((pos(a,extra) - novo).length() < 0.001);
        assert_eq!(pos(a,dono), primeiro);
        a.context_at(novo);
        assert_eq!(a.first_pin().unwrap().color, tinta.rgb);
        a.excluir_com_foco();
        assert!(a.board().image(dono).is_some() && a.board().cords.is_empty());
        a.undo();
        assert_eq!(a.board().cords[0].from, extra);
        a.select_only(dono);
        a.duplicate();
        assert_eq!(a.board().cords.len(),2);
        assert_ne!(a.board().cords[1].from,extra);
        assert_eq!(a.board().cords[1].to,destino);
        a.board().validate().unwrap();
        a.undo();
        a.flush().unwrap();
        let path = a.path.clone();
        let pronto = a.board().clone();
        a.request_open(a.library.folder.join("Outro.nexo"));
        wait_for_io(a);
        a.request_open(path);
        wait_for_io(a);
        a.frame();
        assert_eq!(a.board(), &pronto);
        assert_eq!(a.pin_at(novo),Some(extra));
    })
}

#[test]
#[ignore = "requer desktop Windows"]
fn moldura_curva_200() -> Result<()> {
    with_window(|a| {
        let p = Point::new;
        let inicio = p(180., 530.);
        let fim = p(615., 395.);
        a.tool_key(65);
        assert!(a.start_left(inicio, false, false));
        a.move_cursor(fim, false);
        a.finish_gesture(fim);
        let (id, x, y) = a.selected_line().unwrap();
        let meio = (x+y)/2.;
        let alvo = meio + p(249., -269.);
        assert!(a.start_left(meio, false, false));
        a.move_cursor(alvo, false);
        a.finish_gesture(alvo);
        a.frame();
        let original = a.board().image(id).unwrap().clone();
        let r = a.selection_rect().unwrap();
        assert!(r.top < alvo.y as f32 && r.right > fim.x as f32 + 30.);
        for zoom in [0.15, 1., 2.5] {
            a.camera.zoom = zoom;
            let (id, x, y) = a.selected_line().unwrap();
            let d = a.line_middle(id, x, y) - (x+y) / 2.;
            let r = a.selection_rect().unwrap();
            for j in 0..=500 {
                let t = j as f64 / 500.;
                let pt = x + (y-x)*t + d * (4.*t*(1.-t));
                assert!(inside(pt, r));
            }
        }
        a.camera.zoom = 1.;
        a.escape();
        a.tool_key(86);
        let canto = p(r.right as f64 + 20., r.top as f64 - 20.);
        assert!(a.start_left(canto, false, false));
        a.move_cursor(alvo - p(8.,-14.), false);
        a.finish_gesture(alvo - p(8.,-14.));
        assert!(a.selected.contains(&id));
        assert_eq!(a.board().image(id),Some(&original));
    })
}

#[test]
#[ignore = "requer desktop Windows"]
fn pino_mais_proximo_200() -> Result<()> {
    with_window(|a| {
        let p = Point::new;
        a.create_note(p(480.,230.));
        a.finish_edit();
        a.escape();
        let dono = a.board().images[0].id;
        a.editor.board.toggle_pin(dono);
        let extra = a.editor.board.adicionar_pino(dono, crate::model::Pin {
            offset:p(0.75,0.8), ..Default::default()
        }).unwrap();
        let inicio = a.editor.board.add_pin(a.world(p(180.,350.)));
        for (rotacao, zoom) in [(0.,1.), (72.,1.4), (137.,0.55)] {
            a.camera.zoom = zoom;
            a.editor.board.image_mut(dono).unwrap().rotation = rotacao;
            let f = a.board().image(dono).unwrap().frame();
            for (uv, esperado) in [(p(0.57,0.7), extra), (p(0.36,0.22), dono)] {
                let pos = a.screen(f.edge_point(uv));
                assert!(a.pin_at(pos).is_none());
                assert_eq!(a.alvo_corda(pos), Some(esperado));
                assert_eq!(a.destino_com_pino(pos), Some(esperado));
                a.concluir_corda(inicio, pos);
                assert_eq!(a.board().cords[0].to, esperado);
                a.undo();
                assert!(a.board().cords.is_empty());
            }
        }
        // Em 1%, as duas áreas de clique cobrem as duas pontas.
        a.editor.board.image_mut(inicio).unwrap().position = p(-2000., -2000.);
        a.camera.zoom = 0.01;
        for id in [dono,extra] {
            let pos = a.screen(a.board().pin_position(id).unwrap());
            assert_eq!(a.alvo_corda(pos),Some(id));
        }
    })
}

#[test]
#[ignore = "requer desktop Windows"]
fn config_inicial_200() -> Result<()> {
    with_window(|a| {
        let p=Point::new;
        a.nav_click(p(40.,38.),false);
        wait_for_io(a);
        assert!(a.home());
        assert_eq!(a.settings.categorias,[true;3]);
        let abrir = |a:&mut App| {
            let b = a.botao_inicio(0);
            assert!(a.nav_click(p((b.left+22.) as _,56.),false));
            assert!(a.library.configurando);
            a.frame();
        };
        let linha = |a:&App, n, x:f32| {
            let r=a.painel_inicio();
            p((r.left+x-80.) as _,(r.top+24.+a.linha_menu(n).unwrap() as f32*36.-a.menu_scroll) as _)
        };
        abrir(a);
        for n in [3,6,7,16] {assert_eq!(a.linha_menu(n),None)}
        for n in [1,8,12] {
            let titulo = linha(a,n,145.);
            assert_eq!(a.hint_at(titulo).map(|(_, texto)| texto), Some(""));
            a.move_cursor(titulo, false);
            assert!(!a.tip.visible && a.tip.delay() == u32::MAX);
        }
        for (n,i) in [(2,11),(4,1),(5,7),(9,2),(10,10),(11,12),(13,3),(14,4),(15,5)] {
            let xy=linha(a,n,365.);
            assert_eq!(a.opcao_em(a.local_config(xy)), Some(i));
            if n!=14 { assert!(a.hint_at(xy).is_some(), "Dica ausente na linha {n}"); }
        }
        let fisica = a.settings.physics;
        let dicas = a.settings.tips;
        a.nav_click(linha(a,10,358.),false);
        assert_ne!(a.settings.tips,dicas);
        assert_eq!(a.settings.physics,fisica);
        a.nav_click(linha(a,10,358.),false);
        a.nav_click(linha(a,5,365.),false);
        assert_eq!(a.settings.ui_percent,110);
        a.frame();
        a.nav_click(linha(a,5,317.),false);
        assert_eq!(a.settings.ui_percent,100);
        a.nav_click(linha(a,8,130.),false);
        assert_eq!(a.settings.categorias,[true,false,true]);
        a.input_char(27);
        abrir(a);
        assert_eq!(a.linha_menu(9),None);
        assert_eq!(a.linha_menu(13),Some(7));
        assert_eq!(a.hint_at(linha(a,8,145.)).map(|(_, texto)| texto), Some(""));
        assert_eq!(read_settings(&a.library.folder).categorias,[true,false,true]);
        assert_eq!(a.settings.physics,fisica);
    })
}

#[test]
#[ignore = "requer desktop Windows"]
fn pino_sequencia_200() -> Result<()> {
    with_window(|a| {
        let p = Point::new;
        a.create_note(p(250., 260.));
        a.finish_edit();
        a.escape();
        let id = a.board().images[0].id;
        a.editor.board.image_mut(id).unwrap().rotation = 45.;
        let f = a.board().image(id).unwrap().frame();
        let centro = a.screen(f.center);
        let outro = a.screen(f.project(f.center + f.half * 0.63));
        a.tool_key(80);
        a.move_cursor(centro, false);
        assert!(!a.start_left(centro, false, false));
        a.move_cursor(outro, false);
        assert!(a.tool == Tool::Pin);
        assert!(!a.start_left(outro, false, false));
        assert_eq!(a.board().image(id).unwrap().pinos().count(), 2);
        // Este ponto fica dentro da caixa horizontal, mas fora da nota girada.
        let fora = a.screen(f.center + f.half * 0.85);
        a.move_cursor(fora, false);
        assert!(a.tool == Tool::Select);
        a.move_cursor(centro, false);
        assert!(a.tool == Tool::Select);
        a.tool_key(80);
        assert!(!a.start_left(centro, false, false));
        a.leave_cursor();
        assert!(a.tool == Tool::Select);
        a.tool_key(80);
        a.move_cursor(fora, false);
        assert!(a.tool == Tool::Pin);
        a.start_left(centro + p(34., 0.), false, false);
        a.tool_key(72);
        a.move_cursor(fora, false);
        assert!(a.tool == Tool::Hand);
    })
}

#[test]
#[ignore = "requer Direct2D em uma janela de teste"]
fn lateral_papel_200() -> Result<()> {
    use windows::Win32::Graphics::Direct2D::D2D1_MAP_OPTIONS_READ;
    with_window(|a| unsafe {
        let g = &a.graphics;
        let c = &g.context;
        let anterior = c.GetTarget().unwrap();
        let (alvo, leitor) = superficie_ui(c);
        c.SetTarget(&alvo);
        let mut texto = crate::rich::RichText::new("");
        texto.note = 3;
        texto.background = crate::model::Ink { rgb: 0xffffff, alpha: 1. };
        for (zoom, escala) in [(1.,1.), (1.5,1.), (4.,1.), (1.,2.), (4.,0.5)] {
            // O furo deve revelar o azul de trás. O papel entre furos é contínuo.
            let zoom_folha = zoom * escala;
            let r = rect(36., 30., 220. * zoom_folha, 275. * zoom_folha);
            let f = Frame::new(Point::new(36., 30.), Point::new(220., 275.) * zoom_folha as f64, 0.);
            g.begin();
            c.Clear(Some(&color(0.07, 0.4, 0.65, 1.)));
            a.draw_note_paper(&texto, r, f, zoom, 0.);
            c.EndDraw(None, None).unwrap();
            leitor.CopyFromBitmap(None, &alvo, None).unwrap();
            let m = leitor.Map(D2D1_MAP_OPTIONS_READ).unwrap();
            let amostra = |dx: f32, dy: f32| {
                let zoom = zoom_folha;
                let x = ((r.left + zoom * dx) * g.scale) as usize;
                let y = ((r.top + zoom * dy) * g.scale) as usize;
                assert!(x < 1184 && y < 761);
                let ptr = m.bits.add(y * m.pitch as usize + x * 4);
                [*ptr, *ptr.add(1), *ptr.add(2)]
            };
            for n in 0..4 {
                let y = (n as f32 + 0.5) * 14. * 16. / 15.;
                assert_eq!(amostra(7., y), amostra(-5., y));
                for x in [0.9, 5., 7., 12., 14., 17.] {
                    assert!(amostra(x, y + 7.).iter().all(|&v| v > 235));
                }
            }
            leitor.Unmap().unwrap();
        }
        c.SetTarget(&anterior);
    })
}

#[test]
#[ignore = "requer desktop Windows"]
fn ajustes204_contorno_cor() -> Result<()> {
    use windows::Win32::Graphics::Direct2D::D2D1_MAP_OPTIONS_READ;
    with_window(|a| unsafe {
        a.open_picker(rect(70.,300.,40.,40.),crate::model::Ink{rgb:0xffffff,alpha:1.},picker::Target::Note);
        let r=a.picker.as_ref().unwrap().r;
        let g = &a.graphics;
        let c = &g.context;
        let anterior = c.GetTarget().unwrap();
        let (alvo, leitor) = superficie_ui(c);
        c.SetTarget(&alvo);
        let tema = g.claro.get();
        for claro in [false, true] {
            g.begin();
            g.claro.set(claro);
            c.Clear(Some(&color(1., 1., 1., 1.)));
            g.amostra_cor(40., 40., 9., 0xffffff);
            a.draw_picker();
            c.EndDraw(None, None).unwrap();
            leitor.CopyFromBitmap(None, &alvo, None).unwrap();
            let m = leitor.Map(D2D1_MAP_OPTIONS_READ).unwrap();
            let pixel = |x: usize| *m.bits.add((40. * g.scale) as usize * m.pitch as usize + x * 4);
            let x=((r.left+80.)*g.scale) as usize;
            let y=((r.top+0.5)*g.scale) as usize;
            let tom=*m.bits.add(y*m.pitch as usize+x*4);
            assert!(if claro {(210..=240).contains(&tom)}else{(34..=60).contains(&tom)}, "separador {tom}");
            assert_eq!(pixel((40. * g.scale) as usize), 255);
            assert_eq!(((47. * g.scale) as usize..(52. * g.scale) as usize).any(|x| pixel(x) < 240), claro);
            leitor.Unmap().unwrap();
        }
        g.claro.set(tema);
        c.SetTarget(&anterior);
    })
}

// O campo curto deve aceitar o valor inteiro, sem deslocar cursor, cliques ou dicas.
#[test]
#[ignore = "requer desktop Windows"]
fn tamanho_compacto_200() -> Result<()> {
    with_window(|a| {
        let p = Point::new;
        let meio = a.view() / 2.;
        a.create_text(p(360., 280.), "Amostra", true);
        a.edit_key(65, true, false);
        let id = a.writing.as_ref().unwrap().id;
        a.format_action(2);
        let campo = meio - p(0., 13.);
        assert!(a.name_field_at(campo + p(82., 0.)));
        assert!(!a.name_field_at(campo + p(86., 0.)));
        a.nav_click(campo, true);
        assert!(!a.name_selection().is_empty());
        a.name_insert(&"2048".encode_utf16().collect::<Vec<_>>());
        a.nav_click(campo - p(50., 0.), false);
        a.name_motion(campo + p(50., 0.));
        a.name_release();
        assert_eq!(String::from_utf16(&a.name_selection()).unwrap(), "2048");
        a.name_insert(&"38".encode_utf16().collect::<Vec<_>>());
        a.frame();
        for (x, dica) in [(-45., "Cancelar"), (45., "Confirmar")] {
            assert_eq!(a.library_hint(meio + p(x, 51.)).unwrap().1, dica);
        }
        a.nav_click(meio + p(45., 51.), false);
        assert!(!a.modal());
        a.format_action(2);
        a.name_insert(&[57]);
        a.nav_click(meio + p(-45., 51.), false);
        assert!(!a.modal());
        assert_eq!(a.board().image(id).unwrap().text.as_ref().unwrap().runs[0].style.size, 38);
    })
}

// Mede o desenho da marca na biblioteca, inclusive após reutilizar o cache de cada tema.
#[test]
#[ignore = "requer Direct2D em uma janela de teste"]
fn contraste_logo_200() -> Result<()> {
    use windows::Win32::Graphics::Direct2D::D2D1_MAP_OPTIONS_READ;
    with_window(|a| unsafe {
        a.nav_click(Point::new(40., 38.), false);
        wait_for_io(a);
        assert!(a.home());
        let c = a.graphics.context.clone();
        let anterior = c.GetTarget().unwrap();
        let (alvo, leitor) = superficie_ui(&c);
        c.SetTarget(&alvo);
        for claro in [false, true, false, true] {
            a.settings.claro = claro;
            a.frame();
            leitor.CopyFromBitmap(None, &alvo, None).unwrap();
            let mapa = leitor.Map(D2D1_MAP_OPTIONS_READ).unwrap();
            let z = a.graphics.scale;
            let mut tinta = 0;
            let dx = a.isqueiro().left - 94.;
            for y in 29..69 {
                for x in 53..91 {
                    let u = ((x as f32 + dx) * z) as usize;
                    let v = (y as f32 * z) as usize;
                    let valor = *mapa.bits.add(v * mapa.pitch as usize + u * 4);
                    if (claro && valor < 20) || (!claro && valor > 190) { tinta += 1; }
                }
            }
            leitor.Unmap().unwrap();
            println!("Logo em tema claro={claro}, amostras de alto contraste={tinta}");
            assert!(tinta > 100 && tinta < 800);
        }
        c.SetTarget(&anterior);
    })
}

// Compara no mesmo painel uma chave desligada com suas dependentes indisponíveis.
#[test]
#[ignore = "requer Direct2D em uma janela de teste"]
fn subopcoes_claras_200() -> Result<()> {
    use windows::Win32::Graphics::Direct2D::D2D1_MAP_OPTIONS_READ;
    with_window(|a| unsafe {
        let p = Point::new;
        a.nav_click(p(40., 38.), false);
        wait_for_io(a);
        a.settings.claro = true;
        a.settings.tips = false;
        a.settings.dicas_animadas = true;
        a.settings.discord = false;
        a.settings.discord_title = false;
        let b = a.botao_inicio(0);
        a.nav_click(p((b.left + 22.) as _, 56.), false);
        let c = a.graphics.context.clone();
        let anterior = c.GetTarget().unwrap();
        let (alvo, leitor) = superficie_ui(&c);
        c.SetTarget(&alvo);
        let linha = |a: &App, n, x: f32| {
            let r = a.painel_inicio();
            p((r.left+x-80.) as _, (r.top+24.+36.*a.linha_menu(n).unwrap() as f32-a.menu_scroll) as _)
        };
        for n in [11, 14] {
            let ponto = linha(a, n, 360.);
            assert!(a.hint_at(ponto).is_none());
            a.nav_click(ponto, false);
        }
        assert!(a.settings.dicas_animadas && !a.settings.discord_title);
        a.frame();
        leitor.CopyFromBitmap(None, &alvo, None).unwrap();
        let mapa = leitor.Map(D2D1_MAP_OPTIONS_READ).unwrap();
        let pixel = |n, x| {
            let xy = linha(a, n, x) * a.graphics.scale as f64;
            *mapa.bits.add(xy.y as usize * mapa.pitch as usize + xy.x as usize * 4)
        };
        let cores = [pixel(10,360.),pixel(11,360.),pixel(13,360.),pixel(14,360.),pixel(11,369.),pixel(14,351.)];
        leitor.Unmap().unwrap();
        c.SetTarget(&anterior);
        assert_eq!(cores, [194, 228, 194, 228, 250, 250]);
        a.nav_click(linha(a,10,360.), false);
        assert!(a.settings.tips && a.settings.dicas_animadas);
        a.nav_click(linha(a,11,360.), false);
        assert!(!a.settings.dicas_animadas);
    })
}

#[test]
#[ignore = "requer Direct2D em uma janela de teste"]
fn contraste_201() -> Result<()> {
    use windows::Win32::Graphics::Direct2D::D2D1_MAP_OPTIONS_READ;
    with_window(|a| unsafe {
        let c = a.graphics.context.clone();
        let anterior = c.GetTarget().unwrap();
        let (alvo, leitor) = superficie_ui(&c);
        c.SetTarget(&alvo);
        // Conta pixels de texto, sem depender da família instalada.
        let contar = |x:f32,y:f32,w:usize,h:usize,claro:bool| {
            leitor.CopyFromBitmap(None, &alvo, None).unwrap();
            let mapa = leitor.Map(D2D1_MAP_OPTIONS_READ).unwrap();
            let mut n=0;
            for v in y as usize..y as usize+h {
                for u in x as usize..x as usize+w {
                    let p=mapa.bits.add(v*mapa.pitch as usize+u*4);
                    if if claro { *p<110 && *p.add(2)<110 } else { *p>180 } { n+=1; }
                }
            }
            leitor.Unmap().unwrap();
            n
        };
        a.create_text(Point::new(400.,160.), "Teste", true);
        a.writing.as_mut().unwrap().font_search=Some(String::new());
        for claro in [false,true] {
            a.settings.claro=claro;
            a.frame();
            let b=a.buttons()[0];
            let x=b.left+14.;
            let y=(b.bottom+10.).min(a.view().y as f32-288.);
            // Um clique no campo mantém o foco e a consulta comprida rola até o cursor.
            assert!(a.toolbar_click(Point::new((x+20.) as _,(y+22.) as _)));
            assert_eq!(a.writing.as_ref().unwrap().font_search.as_deref(),Some(""));
            for _ in 0..40 { a.search_char(87); }
            a.frame();
            assert!(contar(x+214.,y+14.,2,14,claro)>=14);
            for _ in 0..40 { a.search_char(8); }
            a.frame();
            for dy in [4.,42.,71.] {
                assert!(contar(x,y+dy,215,29,claro)>10,"tema {claro}, linha {dy}");
            }
        }
        a.writing.as_mut().unwrap().font_search=None;
        a.finish_edit();
        a.nav_click(Point::new(40.,38.),false);
        wait_for_io(a);
        assert!(a.home());
        // Abre a confirmação do quadro temporário sem efetuar a exclusão.
        let direita=30.+(a.view().x-80.)/((a.view().x-76.)/300.).floor();
        a.nav_click(Point::new(direita-20.,340.),false);
        a.nav_click(Point::new(direita-70.,583.),false);
        assert!(a.modal());
        for claro in [false,true] {
            a.settings.claro=claro;
            a.frame();
            let preto=contar(a.view().x as f32/2.+95.,a.view().y as f32/2.+42.,20,14,true);
            assert_eq!(preto==280,claro);
        }
        c.SetTarget(&anterior);
    })
}

#[test]
#[ignore = "requer desktop Windows"]
fn ajustes_202() -> Result<()> {
    with_window(|a|{
        assert_eq!(library::contraste_capa(0x00ff00),0);
        assert_ne!(library::contraste_capa(0x0000ff),0);
        let p=Point::new;
        a.settings.categorias=[true;3];
        a.menu=true;
        let y=a.settings_rect().top as f64;
        let inicial=a.cor_quadro(0);
        for n in 0..6 {
            a.start_left(p(190.,y+132.),false,false);
            assert!(a.picker.is_some());
            a.picker_char(1);
            a.picker_char(8);
            for _ in 0..n {a.picker_char(65);}
            a.frame();
            if n%2==0 {a.picker_char(13)} else {a.picker_click(p(5.,5.))}
            assert!(a.picker.is_none());
            assert_eq!(a.cor_quadro(0).rgb,inicial.rgb);
        }
        // Compara centro e extremo da transição nos dois temas.
        a.menu=false;
        a.create_text(p(420.,230.),"☐ Conferir\n☑ Salvar",true);
        a.frame();
        a.finish_edit();
        a.escape();
        let ids=[(300.,380.),(700.,380.),(520.,620.)].map(|(x,y)| a.editor.board.add_pin(a.world(p(x,y))));
        a.select_group([ids[0],ids[1]].into_iter().collect());
        a.tool_key(67);
        let alvo=p(520.,620.);
        a.start_left(alvo,false,false);
        a.finish_gesture(alvo);
        a.move_cursor(p(800.,600.),false);
        a.escape();
        for c in &mut a.editor.board.cords {c.rope=false;}
        a.frame();
        let pts:Vec<_>=a.board().cords.iter().map(|c|{let (u,v)=a.endpoints(c.id).unwrap();u+(v-u)*0.35}).collect();
        assert_eq!(pts.len(),2);
        for (k,shift) in [(0,false),(1,true),(0,true),(0,true)] {
            a.start_left(pts[k],shift,false);
            a.finish_gesture(pts[k]);
        }
        assert_eq!(a.cordas_extras.len(),1);
        a.set_style(Some(0x115599),1.);
        assert!(a.board().cords.iter().all(|c|c.color==0x115599));
        a.delete();
        assert!(a.board().cords.is_empty());
        a.undo();
        assert_eq!(a.board().cords.len(),2);
    })
}

#[test]
#[ignore = "requer Direct2D"]
fn ajustes_202_revelacao() -> Result<()> {
    use windows::Win32::Graphics::Direct2D::D2D1_MAP_OPTIONS_READ;
    with_window(|a|unsafe{
        let g=&a.graphics;
        let c=&g.context;
        let anterior=c.GetTarget().unwrap();
        let (alvo,leitor)=superficie_ui(c);
        c.SetTarget(&alvo);
        for (antigo,novo) in [(0,0xffffff),(0xffffff,0)] {
            g.capturar_tema(Point::new(240.,240.),||{
                g.begin();
                g.fill(rect(0.,0.,1184.,761.),rgb(antigo));
                g.finish().unwrap();
            }).unwrap();
            for t in [0.3,1.] {
                g.begin();
                g.fill(rect(0.,0.,1184.,761.),rgb(novo));
                g.revelar(t);
                g.finish().unwrap();
                leitor.CopyFromBitmap(None,&alvo,None).unwrap();
                let m=leitor.Map(D2D1_MAP_OPTIONS_READ).unwrap();
                let pixel=|x:usize|*m.bits.add(240*m.pitch as usize+4*x);
                assert_eq!(pixel(240),novo as u8);
                assert_eq!(pixel(1100),if t<1. {antigo}else{novo} as u8);
                leitor.Unmap().unwrap();
            }
        }
        c.SetTarget(&anterior);
    })
}

#[test]
#[ignore = "requer Direct2D"]
fn ajustes_202_ponta_comum() -> Result<()> {
    with_window(|a|{
        let p=Point::new;
        let [u,v,d,novo,extra]=[(320.,220.),(320.,470.),(640.,350.),(900.,350.),(620.,620.)]
            .map(|(x,y)|a.editor.board.add_pin(a.world(p(x,y))));
        let b=&mut a.editor.board;
        let primeiro=b.connect(u,d).unwrap();
        let segundo=b.connect(d,v).unwrap();
        b.connect(d,extra).unwrap();
        a.selection=Some(Selection::Cord(primeiro));
        a.cordas_extras.push(segundo);
        let barra=a.bar().unwrap().0;
        for x in [barra.left+22.,barra.right-22.] {
            let (area,_)=a.hint_at(p(x as _,(barra.top+20.) as _)).unwrap();
            assert_eq!(area.top-barra.top,4.);
            assert_eq!(area.right-area.left,36.);
            assert!(((area.left+area.right)*0.5-x).abs()<0.01);
        }
        let antes=a.board().clone();
        let ponto=a.screen(a.board().pin_position(d).unwrap());
        let destino=a.screen(a.board().pin_position(novo).unwrap());
        assert!(a.start_left(ponto,false,false));
        assert!(matches!(a.gesture,Some(Gesture::Relink{..})));
        a.move_cursor(destino,false);
        a.frame();
        a.finish_gesture(destino);
        assert_eq!(a.board().cords[0].to,novo);
        assert_eq!(a.board().cords[1].from,novo);
        assert_eq!(a.board().cords[2].from,d);
        a.undo();
        assert_eq!(a.board().cords,antes.cords);
        let b=&mut a.editor.board;
        assert!(!b.religar_selecao(primeiro,false,&[segundo],v));
        assert_eq!(b.cords,antes.cords);
        b.connect(novo,v).unwrap();
        let original=b.cords.clone();
        assert!(!b.religar_selecao(primeiro,false,&[segundo],novo));
        assert_eq!(b.cords,original);
    })
}

#[test]
#[ignore = "requer Direct2D"]
fn ajustes_202_sem_emoji_roxo() -> Result<()> {
    use windows::Win32::Graphics::Direct2D::D2D1_MAP_OPTIONS_READ;
    with_window(|a|unsafe{
        let c=a.graphics.context.clone();
        let anterior=c.GetTarget().unwrap();
        let (alvo,leitor)=superficie_ui(&c);
        c.SetTarget(&alvo);
        a.create_text(Point::new(320.,230.),"☑ Feito\n☐ Pendente",true);
        a.text_slide.flip();
        std::thread::sleep(std::time::Duration::from_millis(300));
        a.frame();
        leitor.CopyFromBitmap(None,&alvo,None).unwrap();
        let m=leitor.Map(D2D1_MAP_OPTIONS_READ).unwrap();
        // Examina o conteúdo e a barra de edição, excluindo o zoom do quadro.
        let mut roxos=0;
        for y in 100..380 {
            for x in 250..810 {
                let q=m.bits.add(y*m.pitch as usize+4*x);
                let (b,g,r)=(*q as i32,*q.add(1) as i32,*q.add(2) as i32);
                if b>150 && b-r>30 && r-g>15 {roxos+=1;}
            }
        }
        leitor.Unmap().unwrap();
        c.SetTarget(&anterior);
        assert_eq!(roxos,0);
    })
}

#[test]
#[ignore]
fn ajustes_202_icones_tema() -> Result<()> {
    with_window(|a| {
        let g=&a.graphics;
        for claro in [false,true,false,true] {
            g.begin();
            g.claro.set(claro);
            let inicio=std::time::Instant::now();
            for id in 0..18 {assert!(g.chalk_scaled(60.,60.,id,0xffffff,1.,1.));}
            for id in 0..18 {
                assert!(g.chalk_cache.borrow().contains_key(&(id,if claro {0xffffff} else {0x191919})));
            }
            println!("tema {claro} {:?}",inicio.elapsed());
            g.finish().unwrap();
        }
    })
}

#[test]
#[ignore]
fn hover_pino_203() -> Result<()> {
    use windows::Win32::Graphics::Direct2D::D2D1_MAP_OPTIONS_READ;
    with_window(|a| unsafe {
        a.create_note(Point::new(470.,340.));
        let id=a.writing.as_ref().unwrap().id;
        a.input_char(65);
        a.input_char(27);
        a.switch_pin(id);
        a.context_at(a.screen(a.board().pin_position(id).unwrap()));
        assert_eq!(a.popup,1);
        let c=a.graphics.context.clone();
        let anterior=c.GetTarget().unwrap();
        let (alvo,leitor)=superficie_ui(&c);
        c.SetTarget(&alvo);
        let b=a.pins_box();
        for claro in [false,true] {
            a.settings.claro=claro;
            let tons=[0.,189.].map(|dx|{
                a.cursor=Point::new((b.left+dx) as _,(b.top+22.) as _);
                a.frame();
                leitor.CopyFromBitmap(None,&alvo,None).unwrap();
                let m=leitor.Map(D2D1_MAP_OPTIONS_READ).unwrap();
                let tom=*m.bits.add((b.top as usize+22)*m.pitch as usize+4*(b.left as usize+175));
                leitor.Unmap().unwrap();
                tom
            });
            assert!(if claro {tons[1]<tons[0]} else {tons[1]>tons[0]}, "{tons:?}");
        }
        c.SetTarget(&anterior);
    })
}

#[test]
#[ignore]
fn ajustes204_area_e_nota() -> Result<()> {
    with_window(|a| {
        let p=Point::new;
        a.tool_key(78);
        a.start_left(p(600.,450.),false,false);
        a.finish_gesture(p(300.,250.));
        a.input_char(65);
        a.finish_edit();
        a.escape();
        let i=&a.board().images[0];
        assert_eq!(i.size,p(300.,200.));
        let dono=i.id;
        a.editor.board.toggle_pin(dono);
        let ids=[0.25,0.75].map(|x|a.editor.board.adicionar_pino(dono,crate::model::Pin{offset:p(x,1.),..Default::default()}).unwrap());
        let alvo=a.editor.board.add_pin(a.world(p(820.,320.)));
        a.tool_key(67);
        a.start_left(p(260.,410.),false,false);
        a.move_cursor(p(640.,490.),false);
        a.finish_gesture(p(640.,490.));
        assert_eq!(a.pinos_area,ids);
        let fim=a.screen(a.board().pin_position(alvo).unwrap());
        a.start_left(fim,false,false);
        a.finish_gesture(fim);
        assert_eq!(a.board().cords.len(),2);
        for c in &a.board().cords {assert!(ids.contains(&c.from)&&c.to==alvo);}
        a.undo();
        assert!(a.board().cords.is_empty());
    })
}

#[test]
#[ignore]
fn ajustes204_minimos() -> Result<()> {
    with_window(|a| {
        let p=Point::new(320.,230.);
        let fim=p+Point::new(11.,3.);
        for tool in [Tool::Line, Tool::Arrow] {
            a.tool=tool;
            a.start_left(p,false,false);
            a.move_cursor(fim,false);
            a.finish_gesture(fim);
            assert!(a.board().images.is_empty());
        }
        a.tool=Tool::Note;
        a.start_left(p,false,false);
        a.finish_gesture(fim);
        assert_eq!(a.board().images[0].size,Point::new(220.,220.));
        for claro in [false,true] {
            a.graphics.begin();
            a.graphics.claro.set(claro);
            for id in 37..60 {assert!(a.graphics.chalk(60.,60.,id,0xffffff));}
            a.graphics.finish().unwrap();
        }
    })
}

#[test]
#[ignore]
fn ajustes204_previa() -> Result<()> {
    use windows::Win32::Graphics::Direct2D::D2D1_MAP_OPTIONS_READ;
    with_window(|a|unsafe {
        let c=a.graphics.context.clone();
        let anterior=c.GetTarget().unwrap();
        let (alvo,leitor)=superficie_ui(&c);
        c.SetTarget(&alvo);
        let mut texto=crate::rich::RichText::new("Referência\nConteúdo");
        texto.note=1;
        texto.background=crate::model::Ink{rgb:0xffee99,alpha:1.};
        texto.runs[0].style.ink.rgb=0x191919;
        texto.runs[0].style.size=22;
        a.camera.zoom=0.3;
        let id=a.editor.board.add_text(a.world(Point::new(400.,300.)),texto);
        a.editor.board.image_mut(id).unwrap().size=Point::new(240.,240.);
        a.frame();
        leitor.CopyFromBitmap(None,&alvo,None).unwrap();
        let m=leitor.Map(D2D1_MAP_OPTIONS_READ).unwrap();
        let mut faixas=0;
        let mut escuro=false;
        for y in 300..370 {
            let marca=*m.bits.add(y*m.pitch as usize+4*416+2)<190;
            if marca && !escuro {faixas+=1;}
            escuro=marca;
        }
        leitor.Unmap().unwrap();
        c.SetTarget(&anterior);
        assert_eq!(faixas,2);
    })
}

#[test]
#[ignore]
fn ajustes204_proporcoes() -> Result<()> {
    with_window(|a|{
        let p=Point::new;
        a.nota_com_tamanho(p(240.,160.),p(440.,330.));
        for c in "Teste".encode_utf16(){a.input_char(c);}
        let id=a.writing.as_ref().unwrap().id;
        assert_eq!(a.writing.as_ref().unwrap().doc.selected_style().size,33);
        a.mark(|mut s|{s.size=45;s});
        let doc=&mut a.writing.as_mut().unwrap().doc;
        assert!(doc.range().is_empty() && doc.styles.iter().all(|s|s.size==45));
        doc.anchor=0;doc.caret=2;
        a.mark(|mut s|{s.size=32;s});
        let doc=&a.writing.as_ref().unwrap().doc;
        assert_eq!((doc.styles[0].size,doc.styles[3].size),(32,45));
        a.finish_edit();
        a.select_only(id);
        a.switch_pin(id);
        let i=a.board().image(id).unwrap();
        assert!(i.pin.as_ref().unwrap().size>36.);
        let f=a.screen_frame(i);
        let canto=f.center+f.half;
        assert!(a.start_left(canto,false,false));
        a.move_cursor(canto+p(90.,15.),true);
        let s=a.board().image(id).unwrap().size;
        assert!(s.x>440. && (s.x/s.y-4./3.).abs()<0.001);
    })
}

#[test]
#[ignore]
fn ajustes204_arraste_conectado() -> Result<()> {
    with_window(|a| {
        let p = Point::new;
        let inicio=p(260.,230.);
        let id=a.editor.board.add_pin(a.world(inicio));
        let outro=a.editor.board.add_pin(a.world(p(720.,280.)));
        a.editor.board.connect(id,outro).unwrap();
        a.editor.board.cords[0].rope=true;
        let pos=a.board().image(id).unwrap().position;
        let fixo=a.board().image(outro).unwrap().position;
        a.frame();
        assert!(a.start_left(inicio,false,false));
        for n in 1..=120 {
            let delta=p(n as f64,n as f64*0.5);
            a.move_cursor(inicio+delta,false);
            a.frame();
            assert_eq!(a.board().cords.len(),1);
            assert_eq!(a.board().image(outro).unwrap().position,fixo);
            if n>8 {assert!((a.board().image(id).unwrap().position-pos-delta).length()<0.1);}
        }
        a.finish_gesture(inicio+p(120.,60.));
        assert_eq!(a.board().cords[0].from,id);
        assert_eq!(a.board().cords[0].to,outro);
    })
}
