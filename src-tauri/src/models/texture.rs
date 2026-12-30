//! Pictures in the Wii's compressed format, which takes half a byte for each pixel.

/// Goes through a picture. It's made of squares of 8 by 8 pixels, each with four of 4 by 4
/// inside. Those have two colors and two mixes of them. Pictures of any other size also
/// have the pixels that complete their last squares.
pub fn each_pixel(data: &[u8], width: usize, mut pixel: impl FnMut(usize, usize, [u8; 3])) {
    let across = width.div_ceil(8).max(1);
    for (at, part) in data.as_chunks::<8>().0.iter().enumerate() {
        let (square, corner) = (at / 4, at % 4);
        let left = square % across * 8 + corner % 2 * 4;
        let top = square / across * 8 + corner / 2 * 4;
        let first = u16::from_be_bytes([part[0], part[1]]);
        let second = u16::from_be_bytes([part[2], part[3]]);
        let (a, b) = (color(first), color(second));
        let mix = |of_a: u16, of_b: u16| {
            std::array::from_fn(|i| {
                ((u16::from(a[i]) * of_a + u16::from(b[i]) * of_b) / (of_a + of_b)) as u8
            })
        };
        let colors = if first > second {
            [a, b, mix(2, 1), mix(1, 2)]
        } else {
            [a, b, mix(1, 1), mix(1, 1)]
        };
        for (y, row) in part[4..].iter().enumerate() {
            for x in 0..4 {
                pixel(
                    left + x,
                    top + y,
                    colors[usize::from(row >> (6 - 2 * x) & 3)],
                );
            }
        }
    }
}

/// From five bits of red, six of green and five of blue.
fn color(packed: u16) -> [u8; 3] {
    let part = |shift: u32, most: u16| ((packed >> shift & most) * 255 / most) as u8;
    [part(11, 31), part(5, 63), part(0, 31)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixes_the_two_colors_of_a_part() {
        let mut pixels = Vec::new();
        // Four parts, the first with one row of each color.
        let mut data = vec![0; 32];
        data[..8].copy_from_slice(&[0xF8, 0, 0, 0x1F, 0b00_01_10_11, 0, 0, 0]);
        each_pixel(&data, 8, |x, y, color| {
            if y == 0 && x < 4 {
                pixels.push(color);
            }
        });
        assert_eq!(
            pixels,
            [[255, 0, 0], [0, 0, 255], [170, 0, 85], [85, 0, 170]]
        );
    }
}
