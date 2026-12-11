//! Gráfico de aderência (preços observados × valores estimados) como PNG determinístico.
//!
//! Sem dependência externa: paleta indexada, zlib em blocos armazenados e as mesmas escalas nos
//! dois eixos, para que a reta de referência (estimado = observado) seja a diagonal do quadro.
//! Os mesmos pontos produzem sempre os mesmos bytes.

use super::docx::crc32;

/// Lado do quadro em pixels; a 96 ppp equivale a 5 polegadas.
pub const SIDE: usize = 480;
/// Lado do quadro em EMU (914400 por polegada) para o `wp:extent` do DOCX.
pub const SIDE_EMU: u64 = 4_572_000;
pub const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

const MARGIN: usize = 24;
const BACKGROUND: u8 = 0;
const FRAME: u8 = 1;
const REFERENCE: u8 = 2;
const POINT: u8 = 3;
const PALETTE: [[u8; 3]; 4] = [[255, 255, 255], [160, 160, 160], [64, 64, 64], [31, 95, 170]];

struct Canvas {
    pixels: Vec<u8>,
}

impl Canvas {
    fn new() -> Self {
        Self { pixels: vec![BACKGROUND; SIDE * SIDE] }
    }
    fn set(&mut self, x: i64, y: i64, color: u8) {
        if (0..SIDE as i64).contains(&x) && (0..SIDE as i64).contains(&y) {
            self.pixels[y as usize * SIDE + x as usize] = color;
        }
    }
    fn line(&mut self, from: (i64, i64), to: (i64, i64), color: u8) {
        let (mut x, mut y) = from;
        let (dx, dy) = ((to.0 - x).abs(), -(to.1 - y).abs());
        let (sx, sy) = ((to.0 - x).signum(), (to.1 - y).signum());
        let mut error = dx + dy;
        loop {
            self.set(x, y, color);
            if (x, y) == to {
                break;
            }
            let doubled = 2 * error;
            if doubled >= dy {
                error += dy;
                x += sx;
            }
            if doubled <= dx {
                error += dx;
                y += sy;
            }
        }
    }
    fn dot(&mut self, (cx, cy): (i64, i64)) {
        for dy in -3..=3_i64 {
            for dx in -3..=3_i64 {
                if dx * dx + dy * dy <= 10 {
                    self.set(cx + dx, cy + dy, POINT);
                }
            }
        }
    }
}

/// Faixa comum aos dois eixos, com folga de 5 % para os pontos não tocarem a moldura.
pub fn axis_range(points: &[(f64, f64)]) -> (f64, f64) {
    let values = points.iter().flat_map(|(x, y)| [*x, *y]).filter(|v| v.is_finite());
    let (low, high) =
        values.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
    if !low.is_finite() {
        return (0.0, 1.0);
    }
    let span = if high > low { high - low } else { low.abs().max(1.0) };
    (low - span * 0.05, high + span * 0.05)
}

/// Rasteriza os pares (observado, estimado) e devolve o PNG.
pub fn scatter_png(points: &[(f64, f64)]) -> Vec<u8> {
    let (low, high) = axis_range(points);
    let inner = (SIDE - 2 * MARGIN - 1) as f64;
    let to_x = |v: f64| MARGIN as i64 + ((v - low) / (high - low) * inner).round() as i64;
    let to_y =
        |v: f64| (SIDE - MARGIN - 1) as i64 - ((v - low) / (high - low) * inner).round() as i64;
    let mut canvas = Canvas::new();
    let (first, last) = (MARGIN as i64, (SIDE - MARGIN - 1) as i64);
    for (from, to) in [
        ((first, first), (last, first)),
        ((last, first), (last, last)),
        ((last, last), (first, last)),
        ((first, last), (first, first)),
    ] {
        canvas.line(from, to, FRAME);
    }
    canvas.line((first, last), (last, first), REFERENCE);
    for (x, y) in points.iter().filter(|(x, y)| x.is_finite() && y.is_finite()) {
        canvas.dot((to_x(*x), to_y(*y)));
    }
    encode_png(&canvas.pixels)
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let mut tagged = kind.to_vec();
    tagged.extend_from_slice(data);
    out.extend_from_slice(&tagged);
    out.extend_from_slice(&crc32(&tagged).to_be_bytes());
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for byte in data {
        a = (a + *byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

/// zlib com blocos deflate armazenados (sem compressão): simples e estável byte a byte.
fn zlib_stored(raw: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(65_535).collect();
    for (index, block) in blocks.iter().enumerate() {
        out.push(u8::from(index + 1 == blocks.len()));
        let len = block.len() as u16;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(block);
    }
    out.extend_from_slice(&adler32(raw).to_be_bytes());
    out
}

fn encode_png(pixels: &[u8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity(SIDE * (SIDE + 1));
    for row in pixels.chunks(SIDE) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut header = Vec::new();
    header.extend_from_slice(&(SIDE as u32).to_be_bytes());
    header.extend_from_slice(&(SIDE as u32).to_be_bytes());
    header.extend_from_slice(&[8, 3, 0, 0, 0]);
    let mut out = PNG_SIGNATURE.to_vec();
    chunk(&mut out, b"IHDR", &header);
    chunk(&mut out, b"PLTE", &PALETTE.concat());
    chunk(&mut out, b"IDAT", &zlib_stored(&raw));
    chunk(&mut out, b"IEND", &[]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mesmos_pontos_geram_os_mesmos_bytes() {
        let points = [(100.0, 104.0), (120.0, 118.5), (140.0, 139.0)];
        let png = scatter_png(&points);
        assert_eq!(png, scatter_png(&points));
        assert_eq!(&png[..8], &PNG_SIGNATURE);
        assert_eq!(&png[png.len() - 8..png.len() - 4], b"IEND");
        assert_ne!(png, scatter_png(&[(100.0, 104.0), (120.0, 118.5)]));
    }

    #[test]
    fn faixa_e_comum_aos_eixos_e_tolera_ponto_unico() {
        let (low, high) = axis_range(&[(10.0, 30.0), (20.0, 12.0)]);
        assert!(low < 10.0 && high > 30.0);
        let (low, high) = axis_range(&[(5.0, 5.0)]);
        assert!(low < 5.0 && high > 5.0);
    }

    #[test]
    fn zlib_armazenado_preserva_o_conteudo() {
        let raw: Vec<u8> = (0..70_000).map(|i| (i % 251) as u8).collect();
        let encoded = zlib_stored(&raw);
        let mut decoded = Vec::new();
        let mut cursor = 2;
        loop {
            let last = encoded[cursor] == 1;
            let len = u16::from_le_bytes([encoded[cursor + 1], encoded[cursor + 2]]) as usize;
            decoded.extend_from_slice(&encoded[cursor + 5..cursor + 5 + len]);
            cursor += 5 + len;
            if last {
                break;
            }
        }
        assert_eq!(decoded, raw);
        assert_eq!(&encoded[cursor..], &adler32(&raw).to_be_bytes());
    }
}
