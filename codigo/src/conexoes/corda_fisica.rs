// Simulação do barbante em passos fixos.
use crate::camera::Point;
pub const STEP: f64 = 1. / 120.;
// Ajusta a amostragem à extensão visível.
pub fn detail(a: Point, b: Point, zoom: f64) -> usize {
    (((a - b).length() * zoom / 17.).ceil() as usize)
        .clamp(4, 64)
        .next_multiple_of(2)
}
// Calcula a flecha da corda pela distância entre pinos.
pub fn sag(a: Point, b: Point) -> f64 {
    ((b - a).length() * 0.14).min(164.)
}
// Calcula o arco da corda em repouso.
pub fn rest(a: Point, b: Point, n: usize) -> Vec<Point> {
    let depth = sag(a, b);
    (0..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            a + (b - a) * t + Point::new(0., depth * 4. * t * (1. - t))
        })
        .collect()
}
pub struct Rope {
    pub points: Vec<Point>,
    last: Vec<Point>,
    target: Vec<Point>,
    lengths: Vec<f64>,
    quiet: u32,
    age: u32,
    pub asleep: bool,
    pub visible: bool,
}
impl Rope {
    // Inicializa o tipo com os parâmetros de origem.
    pub fn new(a: Point, b: Point, n: usize) -> Self {
        let points = rest(a, b, n);
        let lengths = points.windows(2).map(|w| (w[1] - w[0]).length()).collect();
        Self {
            last: points.clone(),
            target: points.clone(),
            points,
            lengths,
            quiet: 0,
            age: 0,
            asleep: true,
            visible: true,
        }
    }
    // Calcula a posição da ponta do pino no elemento.
    pub fn anchor(&mut self, a: Point, b: Point) {
        let n = self.points.len() - 1;
        if self.points[0] == a && self.points[n] == b {
            return;
        }
        self.asleep = false;
        self.quiet = 0;
        self.age = 0;
        // As duas amostras acompanham as pontas preservando a inércia central.
        let span = b - a;
        let depth = sag(a, b);
        let length = span.length();
        let shift =
            ((a - self.points[0]).length() + (b - self.points[n]).length()) / length.max(1.);
        for i in 0..=n {
            let t = i as f64 / n as f64;
            let weight = 4. * t * (1. - t);
            let target = a + span * t + Point::new(0., depth * 4. * t * (1. - t));
            let delta = target - self.target[i];
            let transported = delta * (1. - 0.58 * weight / (1. + shift * 6.));
            self.target[i] = target;
            self.points[i] = self.points[i] + transported;
            self.last[i] = self.last[i] + transported;
            if shift > 1. || length < 0.0001 {
                self.points[i] = target;
                self.last[i] = target;
            }
        }
        self.points[0] = a;
        self.points[n] = b;
        self.last[0] = a;
        self.last[n] = b;
        for (j, w) in self.target.windows(2).enumerate() {
            self.lengths[j] = (w[1] - w[0]).length();
        }
    }
    // Obtém uma amostra para a etapa atual.
    pub fn sample(&self, i: usize, alpha: f64) -> Point {
        if i == 0 || i + 1 == self.points.len() || self.asleep {
            return self.points[i];
        }
        let offset =
            |j: usize| (self.last[j] - self.target[j]) + (self.points[j] - self.last[j]) * alpha;
        self.target[i] + (offset(i - 1) + offset(i) * 2. + offset(i + 1)) * 0.25
    }
    // Avança uma etapa da simulação física.
    pub fn step(&mut self) {
        if self.asleep {
            return;
        }
        let n = self.points.len() - 1;
        for i in 1..n {
            let p = self.points[i];
            let velocity = (p - self.last[i]) * 0.948;
            self.last[i] = p;
            self.points[i] = p + velocity + (self.target[i] - p) * 0.014;
        }
        // Restrições de distância de Gauss–Seidel com extremos fixos.
        for pass in 0..6 {
            for k in 0..n {
                let i = if pass % 2 == 0 { k } else { n - 1 - k };
                let j = i + 1;
                let delta = self.points[j] - self.points[i];
                let len = (delta.x * delta.x + delta.y * delta.y).sqrt();
                if len < 1e-9 {
                    continue;
                }
                let correction = delta * ((len - self.lengths[i]) / len);
                if i == 0 {
                    self.points[j] = self.points[j] - correction;
                } else if j == n {
                    self.points[i] = self.points[i] + correction;
                } else {
                    self.points[i] = self.points[i] + correction * 0.5;
                    self.points[j] = self.points[j] - correction * 0.5;
                }
            }
        }
        // A restrição de curvatura suaviza dobras sem eliminar o balanço.
        let mut left = Point::default();
        for i in 1..n {
            let mid = self.points[i] - self.target[i];
            let right = self.points[i + 1] - self.target[i + 1];
            self.points[i] = self.points[i] + (left + right - mid * 2.) * 0.19;
            left = mid;
        }
        self.age += 1;
        if (1..n).all(|i| {
            let v = self.points[i] - self.last[i];
            v.x.abs() + v.y.abs() < 0.02
        }) {
            self.quiet += 1;
        } else {
            self.quiet = 0;
        }
        if self.quiet >= 15 || self.age > 200 {
            self.asleep = true;
            self.points.clone_from(&self.target);
            self.last.clone_from(&self.target);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    // Teste de regressão de simulação do barbante em passos fixos com verificação das condições esperadas.
    fn inertia_sleep_and_wake() {
        let a = Point::new(0., 0.);
        let b = Point::new(330., 90.);
        let mut r = Rope::new(a, b, 18);
        let next = b + Point::new(40., 60.);
        r.anchor(a, next);
        r.step();
        assert_ne!(r.points, rest(a, next, 18));
        for _ in 0..240 {
            r.step();
            assert_eq!(r.points[0], a);
            assert_eq!(r.points[18], next);
        }
        assert!(r.asleep);
        assert_eq!(r.points, rest(a, next, 18));
        r.anchor(b, b);
        assert!(!r.asleep);
        r.step();
        assert!(r.points.iter().all(|v| v.x.is_finite() && v.y.is_finite()));
        assert!(detail(a, b, 0.01) < detail(a, b, 4.));
    }
}
#[test]
// Teste de regressão de simulação do barbante em passos fixos com verificação das condições esperadas.
fn interpolation_keeps_ends_and_responds_before_next_step() {
    let mut r = Rope::new(Point::default(), Point::new(510., 0.), 30);
    let old = r.points[15];
    let a = Point::new(40., 90.);
    r.anchor(a, Point::new(510., 0.));
    assert_ne!(r.sample(15, 0.), old);
    r.step();
    for f in [0., 0.25, 0.75, 1.] {
        assert_eq!(r.sample(0, f), a);
        assert_eq!(r.sample(30, f), Point::new(510., 0.));
    }
    assert!((r.sample(15, 0.5) - (r.sample(15, 0.) + r.sample(15, 1.)) / 2.).length() < 1e-8);
    assert_ne!(r.sample(15, 0.), r.sample(15, 1.));
}
#[test]
// Teste de regressão de simulação do barbante em passos fixos com verificação das condições esperadas.
fn sudden_reversal_has_no_sharp_fold() {
    let b = Point::new(450., 0.);
    let mut r = Rope::new(Point::default(), b, 28);
    for j in 0..140 {
        let t = j as f64 * 0.12;
        r.anchor(Point::new(100. * t.cos(), 170. * t.sin()), b);
        if j % 3 != 0 {
            r.step();
        }
        for i in 1..28 {
            let u = r.sample(i, 0.7) - r.sample(i - 1, 0.7);
            let v = r.sample(i + 1, 0.7) - r.sample(i, 0.7);
            assert!(u.x * v.x + u.y * v.y > 0., "{j} {i}");
        }
    }
}
