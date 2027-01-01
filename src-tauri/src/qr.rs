//! QR codes for short texts, such as the address of the companion app.
//!
//! Only what that needs: bytes, the lowest level of error correction, and the five
//! smallest sizes, which take up to 106 bytes and keep their data in one block.

/// How many codewords each version holds, and how many of them correct errors.
const VERSIONS: [(usize, usize); 5] = [(26, 7), (44, 10), (70, 15), (100, 20), (134, 26)];
/// The bits for the lowest level of error correction, as the format information names it.
const LOW: u32 = 0b01;

/// The code's modules, row by row. `true` is dark. `None` if the text is too long.
pub fn encode(text: &str) -> Option<Vec<Vec<bool>>> {
    let bytes = text.as_bytes();
    let (version, &(total, correcting)) = VERSIONS
        .iter()
        .enumerate()
        // The mode and the length take two more bytes.
        .find(|(_, (total, correcting))| bytes.len() + 2 <= total - correcting)?;
    let mut codewords = data_codewords(bytes, total - correcting);
    codewords.extend(error_correction(&codewords, correcting));

    let blank = Code::blank(version + 1);
    (0..8)
        .map(|mask| blank.filled(&codewords, mask))
        .min_by_key(Code::penalty)
        .map(|code| code.dark)
}

/// The text with its mode and length in front, padded to fill the code.
fn data_codewords(bytes: &[u8], count: usize) -> Vec<u8> {
    const BYTE_MODE: u8 = 0b0100;
    // Everything after the mode is shifted by half a byte.
    let mut codewords = vec![BYTE_MODE << 4 | (bytes.len() >> 4) as u8];
    let mut last = (bytes.len() << 4) as u8;
    for byte in bytes {
        codewords.push(last | byte >> 4);
        last = byte << 4;
    }
    // The other half of the last one is the mark for the end.
    codewords.push(last);
    codewords.extend([0xEC, 0x11].iter().cycle().take(count - codewords.len()));
    codewords
}

/// Multiplies two numbers of the field that Reed-Solomon codes work in.
fn multiply(a: u8, b: u8) -> u8 {
    (0..8).rev().fold(0, |product, bit| {
        let doubled = (product << 1) ^ ((product >> 7) * 0x1D);
        doubled ^ (((b >> bit) & 1) * a)
    })
}

/// The codewords that let a reader repair `data`: what's left after dividing it by a
/// polynomial with `count` roots.
fn error_correction(data: &[u8], count: usize) -> Vec<u8> {
    let mut divisor = vec![0; count];
    divisor[count - 1] = 1;
    let mut root = 1;
    for _ in 0..count {
        for at in 0..count {
            divisor[at] = multiply(divisor[at], root);
            if at + 1 < count {
                divisor[at] ^= divisor[at + 1];
            }
        }
        root = multiply(root, 2);
    }

    let mut rest = vec![0; count];
    for byte in data {
        let factor = byte ^ rest.remove(0);
        rest.push(0);
        for (rest, divisor) in rest.iter_mut().zip(&divisor) {
            *rest ^= multiply(*divisor, factor);
        }
    }
    rest
}

/// The 15 bits that tell a reader the level of error correction and the mask.
fn format_bits(mask: u32) -> u32 {
    let data = LOW << 3 | mask;
    let rest = (0..10).fold(data, |rest, _| (rest << 1) ^ ((rest >> 9) * 0x537));
    (data << 10 | rest) ^ 0x5412
}

#[derive(Clone)]
struct Code {
    size: usize,
    dark: Vec<Vec<bool>>,
    /// The modules that are part of the pattern, so they hold no data.
    fixed: Vec<Vec<bool>>,
}

impl Code {
    /// A code with everything that every code of this version has.
    fn blank(version: usize) -> Self {
        let size = 17 + 4 * version;
        let mut code = Self {
            size,
            dark: vec![vec![false; size]; size],
            fixed: vec![vec![false; size]; size],
        };
        for at in 0..size {
            code.set(at, 6, at % 2 == 0);
            code.set(6, at, at % 2 == 0);
        }
        // The three big squares in the corners, with a light line around each.
        for (left, top) in [(0, 0), (size - 7, 0), (0, size - 7)] {
            for y in -1..=7 {
                for x in -1..=7 {
                    let ring = (x - 3_i32).abs().max((y - 3_i32).abs());
                    code.set_if_inside(left as i32 + x, top as i32 + y, ring != 2 && ring != 4);
                }
            }
        }
        // The small square near the fourth corner.
        if version > 1 {
            let middle = size - 7;
            for y in middle - 2..=middle + 2 {
                for x in middle - 2..=middle + 2 {
                    let ring = x.abs_diff(middle).max(y.abs_diff(middle));
                    code.set(x, y, ring != 1);
                }
            }
        }
        // Keeps the place of the format information, which depends on the mask.
        code.draw_format(0);
        code
    }

    fn set(&mut self, x: usize, y: usize, dark: bool) {
        self.dark[y][x] = dark;
        self.fixed[y][x] = true;
    }

    fn set_if_inside(&mut self, x: i32, y: i32, dark: bool) {
        let inside = |at: i32| (0..self.size as i32).contains(&at);
        if inside(x) && inside(y) {
            self.set(x as usize, y as usize, dark);
        }
    }

    /// Writes the format information, twice, around the big squares.
    fn draw_format(&mut self, mask: u32) {
        let bits = format_bits(mask);
        let bit = |at: usize| bits >> at & 1 == 1;
        let size = self.size;
        for at in 0..6 {
            self.set(8, at, bit(at));
        }
        self.set(8, 7, bit(6));
        self.set(8, 8, bit(7));
        self.set(7, 8, bit(8));
        for at in 9..15 {
            self.set(14 - at, 8, bit(at));
        }
        for at in 0..8 {
            self.set(size - 1 - at, 8, bit(at));
        }
        for at in 8..15 {
            self.set(8, size - 15 + at, bit(at));
        }
        // Always dark.
        self.set(8, size - 8, true);
    }

    /// Puts the codewords in, going up and down in columns of two from the right.
    fn filled(&self, codewords: &[u8], mask: u32) -> Self {
        let mut code = self.clone();
        code.draw_format(mask);
        let size = self.size;
        let mut bits = codewords
            .iter()
            .flat_map(|byte| (0..8).rev().map(move |bit| byte >> bit & 1 == 1));
        let mut right = size - 1;
        loop {
            for step in 0..size {
                for x in [right, right - 1] {
                    let upward = (right + 1) & 2 == 0;
                    let y = if upward { size - 1 - step } else { step };
                    if !self.fixed[y][x] {
                        // A few modules are left over at the end, and stay light.
                        let bit = bits.next().unwrap_or(false);
                        code.dark[y][x] = bit ^ is_masked(mask, x, y);
                    }
                }
            }
            // The line of alternating modules takes up a whole column.
            right = match right {
                1 => break,
                8 => 5,
                _ => right - 2,
            };
        }
        code
    }

    /// How hard the code is to read. Readers struggle with long runs, big patches,
    /// shapes that look like the corner squares, and codes that are mostly one color.
    fn penalty(&self) -> usize {
        let size = self.size;
        let rows = self.dark.clone();
        let columns = (0..size).map(|x| (0..size).map(|y| self.dark[y][x]).collect());
        let lines: Vec<Vec<bool>> = rows.into_iter().chain(columns).collect();

        let mut penalty = 0;
        for line in &lines {
            for run in line.chunk_by(|a, b| a == b) {
                if run.len() >= 5 {
                    penalty += run.len() - 2;
                }
            }
            const SQUARE: [bool; 7] = [true, false, true, true, true, false, true];
            for window in line.windows(11) {
                let light = |part: &[bool]| part.iter().all(|dark| !dark);
                if (window[..7] == SQUARE && light(&window[7..]))
                    || (window[4..] == SQUARE && light(&window[..4]))
                {
                    penalty += 40;
                }
            }
        }
        for y in 0..size - 1 {
            for x in 0..size - 1 {
                let color = self.dark[y][x];
                if [(x + 1, y), (x, y + 1), (x + 1, y + 1)]
                    .iter()
                    .all(|&(x, y)| self.dark[y][x] == color)
                {
                    penalty += 3;
                }
            }
        }
        let dark = self.dark.iter().flatten().filter(|dark| **dark).count();
        penalty + (dark * 20).abs_diff(size * size * 10) / (size * size) * 10
    }
}

/// Whether the mask turns this module around. Masks keep the data from making patterns
/// that are hard to read.
fn is_masked(mask: u32, x: usize, y: usize) -> bool {
    match mask {
        0 => (x + y) % 2 == 0,
        1 => y % 2 == 0,
        2 => x % 3 == 0,
        3 => (x + y) % 3 == 0,
        4 => (x / 3 + y / 2) % 2 == 0,
        5 => x * y % 2 + x * y % 3 == 0,
        6 => (x * y % 2 + x * y % 3) % 2 == 0,
        _ => ((x + y) % 2 + x * y % 3) % 2 == 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_correction_matches_a_published_example() {
        // "HELLO WORLD" at version 1-M, as worked out in Thonky's QR code tutorial.
        let data = [
            32, 91, 11, 120, 209, 114, 220, 77, 67, 64, 236, 17, 236, 17, 236, 17,
        ];
        assert_eq!(
            error_correction(&data, 10),
            [196, 35, 39, 119, 235, 215, 231, 226, 93, 23]
        );
    }

    #[test]
    fn format_bits_match_the_table_in_the_standard() {
        assert_eq!(format_bits(0), 0b111011111000100);
        assert_eq!(format_bits(1), 0b111001011110011);
        assert_eq!(format_bits(7), 0b110100101110110);
    }

    #[test]
    fn data_starts_with_the_mode_and_length_and_is_padded() {
        assert_eq!(
            data_codewords(b"hi", 8),
            [0x40, 0x26, 0x86, 0x90, 0xEC, 0x11, 0xEC, 0x11]
        );
        // Filled to the last byte, where only the end mark still fits.
        let full = data_codewords(&[0xFF; 17], 19);
        assert_eq!(full.len(), 19);
        assert_eq!(full[17..], [0xFF, 0xF0]);
    }

    #[test]
    fn codes_grow_with_the_text_and_refuse_what_doesn_t_fit() {
        let size = |length: usize| encode(&"a".repeat(length)).map(|code| code.len());
        assert_eq!(size(17), Some(21));
        assert_eq!(size(18), Some(25));
        assert_eq!(size(64), Some(33));
        assert_eq!(size(106), Some(37));
        assert_eq!(size(107), None);
    }

    #[test]
    fn every_code_has_the_squares_that_readers_look_for() {
        let code = encode("http://192.168.1.23:51234/?k=0123456789abcdef0123456789abcdef").unwrap();
        let size = code.len();
        assert!(code.iter().all(|row| row.len() == size));
        let square = |left: usize, top: usize| {
            (0..7usize).all(|y| {
                (0..7usize).all(|x| {
                    let ring = x.abs_diff(3).max(y.abs_diff(3));
                    code[top + y][left + x] == (ring != 2)
                })
            })
        };
        assert!(square(0, 0) && square(size - 7, 0) && square(0, size - 7));
        // The lines between them alternate, and the small square is in its corner.
        assert!((8..size - 8).all(|at| code[6][at] == (at % 2 == 0)));
        assert!((8..size - 8).all(|at| code[at][6] == (at % 2 == 0)));
        assert!(code[size - 7][size - 7] && !code[size - 8][size - 7]);
        assert!(code[size - 8][8]);
    }

    #[test]
    fn the_codewords_can_be_read_back_out() {
        let text = "http://10.0.0.5:8000/?k=abc";
        let code = encode(text).unwrap();
        let size = code.len();
        let blank = Code::blank((size - 17) / 4);
        // A reader finds the mask in the format information, left of the top left square.
        let scrambled = [code[8][2], code[8][3], code[8][4]]
            .iter()
            .fold(0, |bits, &bit| bits << 1 | bit as u32);
        let mask = scrambled ^ 0b101;

        let mut bits = Vec::new();
        let mut right = size - 1;
        loop {
            for step in 0..size {
                for x in [right, right - 1] {
                    let y = if (right + 1) & 2 == 0 {
                        size - 1 - step
                    } else {
                        step
                    };
                    if !blank.fixed[y][x] {
                        bits.push(code[y][x] ^ is_masked(mask, x, y));
                    }
                }
            }
            right = match right {
                1 => break,
                8 => 5,
                _ => right - 2,
            };
        }
        let bytes: Vec<u8> = bits
            .as_chunks::<8>()
            .0
            .iter()
            .map(|byte| byte.iter().fold(0, |byte, &bit| byte << 1 | bit as u8))
            .collect();
        let (total, correcting) = VERSIONS[(size - 17) / 4 - 1];
        assert_eq!(bytes.len(), total);
        assert_eq!(bytes[0] >> 4, 0b0100);
        let length = (bytes[0] << 4 | bytes[1] >> 4) as usize;
        let read: Vec<u8> = (0..length)
            .map(|at| bytes[at + 1] << 4 | bytes[at + 2] >> 4)
            .collect();
        assert_eq!(read, text.as_bytes());
        assert_eq!(
            bytes[total - correcting..],
            error_correction(&bytes[..total - correcting], correcting)
        );
    }
}
