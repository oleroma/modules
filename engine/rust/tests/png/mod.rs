//! PNG files as any tool writes them, 8-bit RGBA: read whole ([`decode`]), written plain ([`encode`]).

use engine::look::golden::png;

pub fn encode(w: usize, rgba: &[u8]) -> Vec<u8> {
    png::encode(w, rgba.len() / (w * 4), rgba)
}

/// A picture's width and its pixels.
pub fn decode(file: &[u8]) -> (usize, Vec<u8>) {
    let (mut at, mut w, mut packed) = (8, 0, Vec::new());
    while at + 8 <= file.len() {
        let len = u32::from_be_bytes(file[at..at + 4].try_into().unwrap()) as usize;
        let data = &file[at + 8..at + 8 + len];
        match &file[at + 4..at + 8] {
            b"IHDR" => {
                w = u32::from_be_bytes(data[..4].try_into().unwrap()) as usize;
                assert_eq!(data[8..], [8, 6, 0, 0, 0], "8-bit RGBA");
            }
            b"IDAT" => packed.extend(data),
            _ => {}
        }
        at += 12 + len;
    }
    let raw = Bits {
        data: &packed[2..],
        at: 0,
    }
    .inflate();
    (w, unfilter(&raw, w * 4))
}

/// The rows as they were before each was filtered.
fn unfilter(raw: &[u8], row: usize) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    for r in raw.chunks(row + 1) {
        let start = out.len();
        for (k, v) in r[1..].iter().enumerate() {
            let left = if k >= 4 { out[start + k - 4] } else { 0 };
            let up = if start > 0 { out[start + k - row] } else { 0 };
            let corner = if k >= 4 && start > 0 {
                out[start + k - row - 4]
            } else {
                0
            };
            let guess = match r[0] {
                0 => 0,
                1 => left,
                2 => up,
                3 => ((left as u16 + up as u16) / 2) as u8,
                _ => paeth(left, up, corner),
            };
            out.push(v.wrapping_add(guess));
        }
    }
    out
}

fn paeth(left: u8, up: u8, corner: u8) -> u8 {
    let p = left as i32 + up as i32 - corner as i32;
    let far = |v: u8| (p - v as i32).abs();
    if far(left) <= far(up) && far(left) <= far(corner) {
        left
    } else if far(up) <= far(corner) {
        up
    } else {
        corner
    }
}

/// Deflate's bits, from the lowest of each byte.
struct Bits<'a> {
    data: &'a [u8],
    at: usize,
}

/// A Huffman code: how many symbols each length has, and the symbols by length.
struct Code {
    counts: [usize; 16],
    symbols: Vec<usize>,
}

impl Code {
    fn new(lengths: &[usize]) -> Code {
        let mut counts = [0; 16];
        for l in lengths.iter().filter(|l| **l > 0) {
            counts[*l] += 1;
        }
        let mut symbols: Vec<usize> = (0..lengths.len()).filter(|s| lengths[*s] > 0).collect();
        symbols.sort_by_key(|s| lengths[*s]);
        Code { counts, symbols }
    }
}

const ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];
/// A block's end; symbols past it are lengths to copy.
const END: usize = 256;

impl Bits<'_> {
    fn take(&mut self, n: usize) -> usize {
        let bit = |k: usize| (self.data[(self.at + k) / 8] >> ((self.at + k) % 8) & 1) as usize;
        let v = (0..n).map(|k| bit(k) << k).sum();
        self.at += n;
        v
    }

    fn symbol(&mut self, code: &Code) -> usize {
        let (mut v, mut first, mut index) = (0, 0, 0);
        for count in &code.counts[1..] {
            v |= self.take(1);
            if v < first + count {
                return code.symbols[index + v - first];
            }
            index += count;
            first = (first + count) << 1;
            v <<= 1;
        }
        panic!("no such symbol");
    }

    fn inflate(mut self) -> Vec<u8> {
        let mut out = Vec::new();
        loop {
            let last = self.take(1) == 1;
            match self.take(2) {
                0 => {
                    let from = self.at.div_ceil(8);
                    let n = u16::from_le_bytes([self.data[from], self.data[from + 1]]) as usize;
                    out.extend(&self.data[from + 4..from + 4 + n]);
                    self.at = (from + 4 + n) * 8;
                }
                1 => {
                    let of = |s| match s {
                        0..=143 => 8,
                        144..=255 => 9,
                        256..=279 => 7,
                        _ => 8,
                    };
                    let symbols: Vec<usize> = (0..288).map(of).collect();
                    self.copies(&Code::new(&symbols), &Code::new(&[5; 30]), &mut out);
                }
                _ => {
                    let (symbols, distances) = self.codes();
                    self.copies(&symbols, &distances, &mut out);
                }
            }
            if last {
                return out;
            }
        }
    }

    /// A block's own two codes.
    fn codes(&mut self) -> (Code, Code) {
        let (symbols, distances, n) = (self.take(5) + 257, self.take(5) + 1, self.take(4) + 4);
        let mut lengths = [0; 19];
        for place in &ORDER[..n] {
            lengths[*place] = self.take(3);
        }
        let code = Code::new(&lengths);
        let mut all: Vec<usize> = Vec::new();
        while all.len() < symbols + distances {
            let (value, times) = match self.symbol(&code) {
                16 => (all[all.len() - 1], self.take(2) + 3),
                17 => (0, self.take(3) + 3),
                18 => (0, self.take(7) + 11),
                v => (v, 1),
            };
            all.extend(std::iter::repeat_n(value, times));
        }
        (Code::new(&all[..symbols]), Code::new(&all[symbols..]))
    }

    fn copies(&mut self, symbols: &Code, distances: &Code, out: &mut Vec<u8>) {
        loop {
            let s = self.symbol(symbols);
            if s == END {
                return;
            }
            if s < END {
                out.push(s as u8);
                continue;
            }
            // Lengths from 3 up, each four symbols a bit more apart; 258 on its own.
            let k = s - END - 1;
            let len = match k {
                0..=7 => k + 3,
                28 => 258,
                _ => {
                    let more = k / 4 - 1;
                    ((4 + k % 4) << more) + 3 + self.take(more)
                }
            };
            let k = self.symbol(distances);
            let far = if k < 4 {
                k + 1
            } else {
                let more = k / 2 - 1;
                ((2 + k % 2) << more) + 1 + self.take(more)
            };
            for _ in 0..len {
                out.push(out[out.len() - far]);
            }
        }
    }
}
