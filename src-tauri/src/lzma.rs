//! Unpacking LZMA data, which the games compress their files with.
//!
//! This is only the decoder, for data that says up front how long it is.

/// How many bits of a chance are kept.
const CHANCE_BITS: u32 = 11;
const EVEN: u16 = 1 << (CHANCE_BITS - 1);
const LENGTH_STATES: usize = 4;
const SHORTEST_MATCH: usize = 2;

/// `properties` is the usual five-byte header. `None` if the data is damaged.
pub fn unpack(properties: &[u8], data: &[u8], size: usize) -> Option<Vec<u8>> {
    let settings = *properties.first()?;
    if settings >= 9 * 5 * 5 {
        return None;
    }
    let literal_context = u32::from(settings % 9);
    let literal_position = u32::from(settings / 9 % 5);
    let position_bits = u32::from(settings / 45);

    let mut input = Bits::new(data)?;
    let mut out: Vec<u8> = Vec::with_capacity(size);
    let mut literals = vec![[EVEN; 0x300]; 1 << (literal_context + literal_position)];
    let mut is_match = [[EVEN; 16]; 12];
    let mut is_repeat = [EVEN; 12];
    let mut is_older = [EVEN; 12];
    let mut is_long = [[EVEN; 16]; 12];
    let mut is_third = [EVEN; 12];
    let mut is_fourth = [EVEN; 12];
    let mut slots = [[EVEN; 64]; LENGTH_STATES];
    let mut distances = [EVEN; 128];
    let mut align = [EVEN; 16];
    let mut lengths = Lengths::new();
    let mut repeat_lengths = Lengths::new();
    // How far back the last four matches were, counted from one.
    let mut last = [1usize; 4];
    let mut state = 0usize;

    while out.len() < size {
        let position = out.len() & ((1 << position_bits) - 1);
        if !input.bit(&mut is_match[state][position])? {
            let before = usize::from(out.last().copied().unwrap_or(0));
            let context = ((out.len() & ((1 << literal_position) - 1)) << literal_context)
                | (before >> (8 - literal_context));
            let chances = &mut literals[context];
            let mut symbol = 1usize;
            if state >= 7 {
                // After a match, the byte that would have come next helps to guess.
                let mut guess = usize::from(*out.get(out.len().checked_sub(last[0])?)?);
                while symbol < 0x100 {
                    let guessed = (guess >> 7) & 1;
                    guess <<= 1;
                    let bit = usize::from(input.bit(&mut chances[((1 + guessed) << 8) + symbol])?);
                    symbol = (symbol << 1) | bit;
                    if bit != guessed {
                        break;
                    }
                }
            }
            while symbol < 0x100 {
                symbol = (symbol << 1) | usize::from(input.bit(&mut chances[symbol])?);
            }
            out.push(symbol as u8);
            state = match state {
                0..4 => 0,
                4..10 => state - 3,
                _ => state - 6,
            };
            continue;
        }

        let length = if input.bit(&mut is_repeat[state])? {
            if !input.bit(&mut is_older[state])? {
                if !input.bit(&mut is_long[state][position])? {
                    let byte = *out.get(out.len().checked_sub(last[0])?)?;
                    out.push(byte);
                    state = if state < 7 { 9 } else { 11 };
                    continue;
                }
            } else {
                let which = if !input.bit(&mut is_third[state])? {
                    1
                } else if !input.bit(&mut is_fourth[state])? {
                    2
                } else {
                    3
                };
                last[..=which].rotate_right(1);
            }
            state = if state < 7 { 8 } else { 11 };
            repeat_lengths.read(&mut input, position)?
        } else {
            let length = lengths.read(&mut input, position)?;
            let slot = input.tree(&mut slots[(length - SHORTEST_MATCH).min(LENGTH_STATES - 1)])?;
            let distance = if slot < 4 {
                slot
            } else {
                let extra = (slot >> 1) as u32 - 1;
                let base = (2 | (slot & 1)) << extra;
                if slot < 14 {
                    base + input.reverse_tree(&mut distances[base - slot..], extra)?
                } else {
                    let high = input.even_bits(extra - 4)?;
                    base + (high << 4) + input.reverse_tree(&mut align, 4)?
                }
            };
            last.rotate_right(1);
            last[0] = distance + 1;
            state = if state < 7 { 7 } else { 10 };
            length
        };

        let from = out.len().checked_sub(last[0])?;
        // Matches may run into what they're writing, so this goes one byte at a time.
        for at in from..from + length.min(size - out.len()) {
            out.push(out[at]);
        }
    }
    Some(out)
}

/// Reads bits, each with a chance that adapts to what came before.
struct Bits<'a> {
    data: std::slice::Iter<'a, u8>,
    range: u32,
    code: u32,
}

impl<'a> Bits<'a> {
    fn new(data: &'a [u8]) -> Option<Self> {
        let (start, rest) = data.split_first_chunk::<5>()?;
        let [0, code @ ..] = *start else {
            return None;
        };
        Some(Self {
            data: rest.iter(),
            range: u32::MAX,
            code: u32::from_be_bytes(code),
        })
    }

    fn refill(&mut self) -> Option<()> {
        if self.range < 1 << 24 {
            self.range <<= 8;
            self.code = (self.code << 8) | u32::from(*self.data.next()?);
        }
        Some(())
    }

    fn bit(&mut self, chance: &mut u16) -> Option<bool> {
        self.refill()?;
        let bound = (self.range >> CHANCE_BITS) * u32::from(*chance);
        let bit = self.code >= bound;
        if bit {
            self.range -= bound;
            self.code -= bound;
            *chance -= *chance >> 5;
        } else {
            self.range = bound;
            *chance += ((1 << CHANCE_BITS) - *chance) >> 5;
        }
        Some(bit)
    }

    fn even_bits(&mut self, count: u32) -> Option<usize> {
        let mut value = 0;
        for _ in 0..count {
            self.refill()?;
            self.range >>= 1;
            let bit = self.code >= self.range;
            if bit {
                self.code -= self.range;
            }
            value = (value << 1) | usize::from(bit);
        }
        Some(value)
    }

    /// A number with as many bits as it takes to count the chances.
    fn tree(&mut self, chances: &mut [u16]) -> Option<usize> {
        let mut at = 1;
        while at < chances.len() {
            at = (at << 1) | usize::from(self.bit(&mut chances[at])?);
        }
        Some(at - chances.len())
    }

    /// The same, but with the lowest bit first.
    fn reverse_tree(&mut self, chances: &mut [u16], count: u32) -> Option<usize> {
        let (mut at, mut value) = (1, 0);
        for shift in 0..count {
            let bit = usize::from(self.bit(&mut chances[at])?);
            at = (at << 1) | bit;
            value |= bit << shift;
        }
        Some(value)
    }
}

struct Lengths {
    is_medium: u16,
    is_long: u16,
    short: [[u16; 8]; 16],
    medium: [[u16; 8]; 16],
    long: [u16; 256],
}

impl Lengths {
    fn new() -> Self {
        Self {
            is_medium: EVEN,
            is_long: EVEN,
            short: [[EVEN; 8]; 16],
            medium: [[EVEN; 8]; 16],
            long: [EVEN; 256],
        }
    }

    fn read(&mut self, input: &mut Bits, position: usize) -> Option<usize> {
        let more = if !input.bit(&mut self.is_medium)? {
            input.tree(&mut self.short[position])?
        } else if !input.bit(&mut self.is_long)? {
            8 + input.tree(&mut self.medium[position])?
        } else {
            16 + input.tree(&mut self.long)?
        };
        Some(SHORTEST_MATCH + more)
    }
}

#[cfg(test)]
mod tests {
    use base64::{Engine, engine::general_purpose::STANDARD};

    use super::*;

    const PROPERTIES: [u8; 5] = [0x5D, 0x00, 0x80, 0x00, 0x00];
    /// `text()`, compressed by Python's `lzma` module.
    const PACKED: &str = "\
        ADMaSRreNCzqLzJDlLIRp9Y69s5LGNwKFAAc4hGX7Khdy70IqtMVsEKWDGYnKp8HarLQLtQmxuj4/dY3o++winIQ\
        rmhWmiGN1lg+xim67FURYoVY1b9zWkXbOZwt9c7N0dV+ueqo1jLpyvj8VGyCepw3I7EWdZ1k5YbeEw51xHEvp3jD\
        /mpJf5ycF7ngWbhQHUtdqu0EIOsf5B8Fim0kZtQnVfbZM2aRaSL95lQi0HAIOEOepyzsKKsw2NljXhmB2MJ3oIVF\
        IPdw89xSyIlLI+o7xHm6NZrTirUIfRkSJ/2EuskOcVd5TFVptYcLDLVkEJ9Rs1QQCaFbIu3QFepfStmGRDSkpvAV\
        LR6mjpoQ78AoASqmXtACs38mQNqyiZLcYUmoizTsccI84O87rE2xUnxhywfPpgqKhyEvlRTy0wzENaPZhCi3OkYr\
        aI74XJz2bKsuRg+AWa9DoroxjguPRxz2aw8/lwIrrShrJhFuhlb7jGn1stvytjethkY12ywebSd6WeBm7DYLCock\
        BBqLXaAkRK6Sp2Ios9y38Ssihf/97K6J";

    fn text() -> Vec<u8> {
        let mut text: Vec<u8> = (0..120)
            .flat_map(|i| format!("figure {} on slot {}. ", i * i * 31 % 977, i % 16).into_bytes())
            .collect();
        text.extend([b'='; 400]);
        text.extend_from_within(..900);
        text
    }

    #[test]
    fn unpacks_what_another_program_packed() {
        let packed = STANDARD.decode(PACKED).unwrap();
        assert_eq!(unpack(&PROPERTIES, &packed, text().len()), Some(text()));
        assert_eq!(unpack(&PROPERTIES, &packed, 0), Some(Vec::new()));
        assert_eq!(unpack(&PROPERTIES, &packed, 100).unwrap(), text()[..100]);
    }

    #[test]
    fn damaged_data_never_crashes() {
        let packed = STANDARD.decode(PACKED).unwrap();
        assert_eq!(unpack(&[], &packed, 10), None);
        assert_eq!(unpack(&[0xFF; 5], &packed, 10), None);
        assert_eq!(unpack(&PROPERTIES, &packed[..200], text().len()), None);
        for at in 0..packed.len() {
            let mut damaged = packed.clone();
            damaged[at] ^= 0x55;
            let _ = unpack(&PROPERTIES, &damaged, text().len());
        }
        for settings in 0..=u8::MAX {
            let _ = unpack(&[settings, 0, 0, 0, 0], &packed, text().len());
        }
    }
}
