// Medição de simulação de cordas.
#[allow(dead_code)]
#[path = "../quadro/quadro_camera.rs"]
mod camera;
#[allow(dead_code)]
#[path = "../conexoes/corda_fisica.rs"]
mod rope;
use camera::Point;
use rope::Rope;
use std::{hint::black_box, time::Instant};
// Inicia o executável e encaminha falhas ao usuário.
fn main() {
    for (count, n) in [(100, 18), (500, 18), (1000, 18), (1000, 4)] {
        let mut set: Vec<_> = (0..count)
            .map(|_| Rope::new(Point::default(), Point::new(380., 0.), n))
            .collect();
        let mut samples = Vec::new();
        for frame in 0..330 {
            let start = Instant::now();
            for (j, r) in set.iter_mut().enumerate() {
                let k = frame as f64 * 0.09 + j as f64 * 0.031;
                r.anchor(
                    Point::new(0., 40. * k.sin()),
                    Point::new(380., 70. * k.cos()),
                );
                r.step();
                black_box(&r.points);
            }
            if frame >= 30 {
                samples.push(start.elapsed().as_secs_f64() * 1000.);
            }
        }
        samples.sort_by(f64::total_cmp);
        for _ in 0..240 {
            for r in &mut set {
                r.step();
            }
        }
        let idle = set.iter().filter(|r| r.asleep).count();
        let start = Instant::now();
        for _ in 0..300 {
            for r in &mut set {
                black_box(&mut *r).step();
            }
        }
        println!(
            "{count} x {n} | p50 {:.3} ms | p95 {:.3} ms | em repouso {idle} | média ociosa {:.4} ms",
            samples[150],
            samples[284],
            start.elapsed().as_secs_f64() * 1000. / 300.
        );
    }
}
