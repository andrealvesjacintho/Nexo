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
