//! Percorre a fila Win32 real sem mover o cursor do usuário.
use super::*;
use crate::storage::{Assets, State, Storage};
use std::{
    cell::Cell,
    sync::{Arc, atomic::{AtomicBool, Ordering}},
    time::{Duration, Instant},
};
thread_local! {
    static BOARD:RefCell<Option<PathBuf>>=const{RefCell::new(None)};
    static PRONTA:Arc<AtomicBool>=Arc::new(AtomicBool::new(false));
    static POINT_ON_ROPE:Cell<Option<(Point,Point)>>=const{Cell::new(None)};
    static TIMES:RefCell<Vec<(Instant,(Point,Point))>>=const{RefCell::new(vec![])};
}
// Obtém o quadro em uso.
pub fn board() -> Option<PathBuf> {
    BOARD.with(|b| b.borrow().clone())
}
// Obtém uma amostra para a etapa atual.
pub fn sample(p: Point, a: Point, dragging: bool) {
    // A primeira conexão desenhável confirma que o documento de ensaio foi carregado.
    PRONTA.with(|pronta| pronta.store(true, Ordering::Release));
    POINT_ON_ROPE.set(dragging.then_some((p, a)));
}
// Registra a apresentação concluída.
pub fn presented() {
    if let Some(p) = POINT_ON_ROPE.take() {
        TIMES.with(|v| v.borrow_mut().push((Instant::now(), p)));
    }
}
// Inicia a coleta na janela de ensaio.
pub fn start(hwnd: HWND) {
    if board().is_none() {
        return;
    }
    let pronta = PRONTA.with(Arc::clone);
    let hwnd = hwnd.0 as usize;
    std::thread::spawn(move || unsafe {
        let hwnd = HWND(hwnd as _);
        let send = |m, x: i32, y: i32| {
            let _ = PostMessageW(
                Some(hwnd),
                m,
                WPARAM(usize::from(m != WM_LBUTTONUP)),
                LPARAM((x | (y << 16)) as isize),
            );
        };
        // Em tela cheia o editor suspende a apresentação sem foco. Não tome o foco do usuário.
        let espera = Instant::now();
        while !pronta.load(Ordering::Acquire) || GetForegroundWindow() != hwnd {
            if espera.elapsed() > Duration::from_secs(8) {
                eprintln!("Ensaio sem início: conexão pronta={}, em primeiro plano={}",
                          pronta.load(Ordering::Acquire), GetForegroundWindow() == hwnd);
                send(WM_CLOSE, 0, 0);
                return;
            }
            std::thread::sleep(Duration::from_millis(16));
        }
        std::thread::sleep(Duration::from_millis(200));
        println!("Janela pronta e ativa após {} ms", espera.elapsed().as_millis());
        // Localiza o centro da imagem de teste também em tela cheia e em outros DPIs.
        let mut bounds = RECT::default();
        GetClientRect(hwnd, &mut bounds).unwrap();
        let scale = GetDpiForWindow(hwnd) as f64 / 96.;
        let x = bounds.right / 2 - (272. * scale).round() as i32;
        let y = bounds.bottom / 2;
        send(WM_LBUTTONDOWN, x, y);
        let t = Instant::now();
        let mut perdeu_foco = false;
        while t.elapsed().as_secs_f64() < 4.5 {
            perdeu_foco |= GetForegroundWindow() != hwnd;
            let phase = t.elapsed().as_secs_f64() * 5.;
            send(
                WM_MOUSEMOVE,
                x + (128. * phase.sin()) as i32,
                y + (107. * (phase * 1.6).sin()) as i32,
            );
            std::thread::sleep(Duration::from_millis(2));
        }
        send(WM_LBUTTONUP, x, y);
        println!("Perdeu foco durante a medição: {perdeu_foco}");
        std::thread::sleep(Duration::from_millis(120));
        send(WM_CLOSE, 0, 0);
    });
}
#[test]
#[ignore = "janela real, executar individualmente em release"]
// Teste de regressão de medição de arraste em janela com verificação das condições esperadas.
fn drag_frame_times() -> Result<()> {
    let count = std::env::var("NEXO_DRAG_COUNT")
        .unwrap_or("1".into())
        .parse::<usize>()?;
    let dir = tempfile::tempdir_in("target")?;
    let path = dir.path().join("Arraste.nexo");
    let (mut db, _, _) = Storage::open(&path)?;
    let mut s = State::default();
    let b = &mut s.board;
    let id = b.add_image(Point::new(-352., -60.), Point::new(160., 120.));
    b.toggle_pin(id);
    for i in 0..count {
        let y = ((i * 37) % count) as f64 / count as f64 * 500. - 250.;
        let other = b.add_pin(Point::new(225. + (i % 6) as f64 * 33., y));
        b.connect(id, other).unwrap();
        let c = b.cords.last_mut().unwrap();
        c.rope = true;
        c.width = 7.;
    }
    let mut assets = Assets::new();
    assets.insert(
        id,
        Arc::new(include_bytes!("../recursos/nexo_pino.png").to_vec()),
    );
    db.save(s, assets)?;
    db.flush(true)?;
    PRONTA.with(|pronta| pronta.store(false, Ordering::Release));
    BOARD.with(|b| *b.borrow_mut() = Some(path));
    run()?;
    let samples = TIMES.take();
    assert!(samples.len() > 50, "Amostras: {}", samples.len());
    let mut times = vec![];
    let mut repeated = 0;
    let mut moved = 0;
    let mut raw = String::from("interval_ms,anchor_x,anchor_y,mid_x,mid_y\n");
    for pair in samples
        .windows(2)
        .filter(|p| (p[0].0 - samples[0].0).as_secs_f64() >= 0.5)
    {
        let ms = (pair[1].0 - pair[0].0).as_secs_f64() * 1000.;
        let (p, a) = pair[1].1;
        if a != pair[0].1.1 {
            moved += 1;
        }
        if p == pair[0].1.0 {
            repeated += 1;
        }
        times.push(ms);
        raw.push_str(&format!(
            "{ms:.5},{:.3},{:.3},{:.4},{:.4}\n",
            a.x, a.y, p.x, p.y
        ));
    }
    if std::env::var_os("NEXO_CSV").is_some() {
        std::fs::write(format!("../logs/arraste-{count}.csv"), raw)?;
    }
    times.sort_by(f64::total_cmp);
    let n = times.len();
    println!("âncora mudou {moved}/{n}");
    assert!(moved > n / 2);
    let p = |q: usize| times[(q * n).div_ceil(100) - 1];
    println!(
        "arraste {count} | {n} intervalos | p50 {:.3} p95 {:.3} p99 {:.3} ms | meio repetido {:.1}% | >8.33ms {}",
        p(50),
        p(95),
        p(99),
        100. * repeated as f64 / n as f64,
        times.iter().filter(|&&t| t > 8.33).count()
    );
    Ok(())
}
