// Transformações de zoom e posição.
use serde::{Deserialize, Serialize};
use std::ops::{Add, Div, Mul, Sub};

#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    // Inicializa o tipo com os parâmetros de origem.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
    // Calcula o comprimento do vetor.
    pub fn length(self) -> f64 {
        self.x.hypot(self.y)
    }
}
impl Add for Point {
    type Output = Self;
    // Soma os deslocamentos.
    fn add(self, rhs: Self) -> Self {
        Self::new(self.x + rhs.x, self.y + rhs.y)
    }
}
impl Sub for Point {
    type Output = Self;
    // Subtrai as coordenadas do segundo vetor.
    fn sub(self, rhs: Self) -> Self {
        Self::new(self.x - rhs.x, self.y - rhs.y)
    }
}
impl Mul<f64> for Point {
    type Output = Self;
    // Multiplica o vetor pela escala.
    fn mul(self, rhs: f64) -> Self {
        Self::new(self.x * rhs, self.y * rhs)
    }
}
impl Div<f64> for Point {
    type Output = Self;
    // Divide as coordenadas pelo fator informado.
    fn div(self, rhs: f64) -> Self {
        Self::new(self.x / rhs, self.y / rhs)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Camera {
    pub center: Point,
    pub zoom: f64,
}

impl Default for Camera {
    // Define os valores iniciais compatíveis com o formato.
    fn default() -> Self {
        Self {
            center: Point::default(),
            zoom: 1.0,
        }
    }
}

impl Camera {
    pub const MIN_ZOOM: f64 = 0.01;
    pub const MAX_ZOOM: f64 = 4.0;

    // Projeta a posição do quadro na tela.
    pub fn screen(&self, world: Point, viewport: Point) -> Point {
        (world - self.center) * self.zoom + viewport / 2.0
    }

    // Converte o ponto da tela para coordenadas do quadro.
    pub fn world(&self, screen: Point, viewport: Point) -> Point {
        (screen - viewport / 2.0) / self.zoom + self.center
    }

    // Desloca a câmera segundo o movimento na tela.
    pub fn pan(&mut self, pixels: Point) {
        self.center = self.center - pixels / self.zoom;
    }

    // Atualiza a escala mantendo o ponto sob o cursor.
    pub fn zoom_at(&mut self, factor: f64, cursor: Point, viewport: Point) {
        if factor.is_nan()
            || factor <= 0.0
            || (self.zoom * factor).clamp(Self::MIN_ZOOM, Self::MAX_ZOOM) == self.zoom
        {
            return;
        }
        let anchor = self.world(cursor, viewport);
        self.zoom = (self.zoom * factor).clamp(Self::MIN_ZOOM, Self::MAX_ZOOM);
        self.center = anchor - (cursor - viewport / 2.0) / self.zoom;
    }

    // Centraliza a câmera na origem.
    pub fn recenter(&mut self) {
        self.center = Point::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // Compara posições com tolerância numérica.
    fn near(a: Point, b: Point) {
        assert!((a - b).length() < 0.00001, "{a:?} != {b:?}");
    }
    #[test]
    // Teste de regressão de transformações de zoom e posição com verificação das condições esperadas.
    fn roundtrip_and_pan_at_large_coordinates() {
        let mut c = Camera {
            center: Point::new(1e9, -1e9),
            zoom: 3.4,
        };
        let view = Point::new(1200.0, 800.0);
        let world = c.center + Point::new(30.0, -15.0);
        near(c.world(c.screen(world, view), view), world);
        let before = c.screen(world, view);
        c.pan(Point::new(80.0, -60.0));
        near(c.screen(world, view), before + Point::new(80.0, -60.0));
    }
    #[test]
    // Teste de regressão de transformações de zoom e posição com verificação das condições esperadas.
    fn zoom_preserves_cursor_even_at_limits() {
        let mut c = Camera::default();
        let view = Point::new(1200.0, 800.0);
        let cursor = Point::new(777.0, 220.0);
        let anchor = c.world(cursor, view);
        c.zoom_at(1000.0, cursor, view);
        assert_eq!(c.zoom, 4.0);
        near(c.world(cursor, view), anchor);
        c.zoom_at(0.00001, cursor, view);
        assert_eq!(c.zoom, 0.01);
        near(c.world(cursor, view), anchor);
        c.recenter();
        assert_eq!(c.center, Point::default());
    }
}
#[test]
// Teste de regressão de transformações de zoom e posição com verificação das condições esperadas.
fn at_limit_no_drift() {
    let mut c = Camera {
        center: Point::new(1e12, -1e12),
        zoom: 4.,
    };
    let before = c;
    for _ in 0..500 {
        c.zoom_at(1.5, Point::new(12.3, 458.87), Point::new(1280., 900.));
    }
    assert_eq!(c, before);
}
