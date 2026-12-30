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

/// A picture that's wrapped around a model.
#[derive(Clone)]
pub struct Texture {
    width: usize,
    height: usize,
    /// Red, green, blue and opacity.
    pixels: Vec<[u8; 4]>,
}

impl Texture {
    /// `data` can go on after the end of the picture.
    pub fn new(data: &[u8], width: usize, height: usize) -> Option<Self> {
        // The biggest that the Wii has.
        if !(1..=1024).contains(&width) || !(1..=1024).contains(&height) {
            return None;
        }
        let data = data.get(..width.next_multiple_of(8) * height.next_multiple_of(8) / 2)?;
        let mut pixels = vec![[0, 0, 0, 255]; width * height];
        each_pixel(data, width, |x, y, [red, green, blue]| {
            if x < width && y < height {
                pixels[y * width + x] = [red, green, blue, 255];
            }
        });
        Some(Self {
            width,
            height,
            pixels,
        })
    }

    /// Takes the opacity from another picture, which has it as shades of gray and may be
    /// smaller.
    pub fn set_opacity(&mut self, opacity: &Self) {
        for (at, pixel) in self.pixels.iter_mut().enumerate() {
            let x = at % self.width * opacity.width / self.width;
            let y = at / self.width * opacity.height / self.height;
            pixel[3] = opacity.pixels[y * opacity.width + x][1];
        }
    }

    /// As a PNG file.
    pub fn png(&self) -> Option<Vec<u8>> {
        super::png(self.width, self.height, self.pixels.as_flattened())
    }

    /// The color at a place on the texture, which repeats. It's mixed from the four
    /// closest pixels, each part from 0 to 1.
    pub fn at(&self, u: f32, v: f32) -> [f32; 4] {
        let place = |at: f32, size: usize| {
            let at = at.rem_euclid(1.0) * size as f32 - 0.5;
            let first = at.floor();
            let index = |at: f32| (at as i64).rem_euclid(size as i64) as usize;
            (index(first), index(first + 1.0), at - first)
        };
        let (left, right, x) = place(u, self.width);
        let (top, bottom, y) = place(v, self.height);
        let mut color = [0.0; 4];
        for (row, column, share) in [
            (top, left, (1.0 - x) * (1.0 - y)),
            (top, right, x * (1.0 - y)),
            (bottom, left, (1.0 - x) * y),
            (bottom, right, x * y),
        ] {
            for (sum, part) in color.iter_mut().zip(self.pixels[row * self.width + column]) {
                *sum += f32::from(part) / 255.0 * share;
            }
        }
        color
    }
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

    #[test]
    fn textures_repeat_and_can_be_see_through() {
        // Red above blue, twice as wide as high.
        let half = |color: u16| [&color.to_be_bytes()[..], &[0; 6]].concat().repeat(2);
        let square = [half(0xF800), half(0x001F)].concat();
        let mut texture = Texture::new(&square.repeat(2), 16, 8).unwrap();
        assert_eq!(texture.at(0.5, 0.25), [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(texture.at(-3.5, 1.75), [0.0, 0.0, 1.0, 1.0]);
        assert_eq!(texture.at(0.5, 0.5), [0.5, 0.0, 0.5, 1.0]);

        let opacity = [vec![0xFF; 4], vec![0; 4]].concat().repeat(4);
        texture.set_opacity(&Texture::new(&opacity, 4, 4).unwrap());
        assert_eq!(texture.at(0.5, 0.25), [1.0, 0.0, 0.0, 1.0]);

        assert!(Texture::new(&square, 16, 8).is_none());
        assert!(Texture::new(&square, 0, 8).is_none());
        assert!(Texture::new(&square, 4096, 8).is_none());
    }
}
