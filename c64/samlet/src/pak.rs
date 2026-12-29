//! Pakkeren til `../expand.s` (formatet står dér): et stykke af `data`, hvor det,
//! der ligger der i forvejen (`base`), kan blive stående. Den korteste kode
//! findes ved at følge de billigste veje frem fra hvert sted.

/// Største pakkede stykke; bufferen på $5800-$77FF.
const PIECE: usize = 8192;
/// Veje, der huskes pr. sted.
const PATHS: usize = 4;
/// Så lange gentagelser tages hele.
const LONG: usize = 256;
/// Så langt ses der frem ad gangen.
const WINDOW: usize = 32768;
const MAX_OFFSET: usize = 0xfeff;

/// Bit i et tal (Elias-gamma).
fn bits(n: usize) -> u32 {
    2 * n.ilog2() + 1
}

#[derive(Clone, Copy)]
struct Path {
    cost: u32,
    /// Afstanden sidst.
    offset: u32,
    /// Længden af litteralerne, vejen ender med; 0 = den ender med en kopi.
    literals: u32,
    /// Hvor den kom fra: længde (0 = begyndelsen) og nummer på vejen dér.
    len: u32,
    from: u8,
}

const NONE: Path = Path { cost: u32::MAX, offset: 0, literals: 0, len: 0, from: 0 };

/// Lægger en vej ind blandt de bedste på stedet. Samme afstand og samme slags
/// slutning: kun den billigste.
fn add(at: &mut [Path; PATHS], p: Path) {
    if p.cost >= at[PATHS - 1].cost {
        return;
    }
    let same = |q: &Path| q.cost != u32::MAX && q.offset == p.offset && (q.literals == 0) == (p.literals == 0);
    let end = match at.iter().position(same) {
        Some(i) if at[i].cost <= p.cost => return,
        Some(i) => i,
        None => PATHS - 1,
    };
    let start = at.iter().position(|q| q.cost > p.cost).unwrap();
    at[start..=end].rotate_right(1);
    at[start] = p;
}

/// Finder tidligere steder med samme tre byte.
struct Finder {
    head: Vec<i32>,
    prev: Vec<i32>,
}

impl Finder {
    fn hash(d: &[u8]) -> usize {
        let v = u32::from_le_bytes([d[0], d[1], d[2], 0]);
        (v.wrapping_mul(0x9e37_79b1) >> 14) as usize
    }
    fn insert(&mut self, data: &[u8], at: usize) {
        if at + 3 <= data.len() {
            let h = Self::hash(&data[at..]);
            self.prev[at] = self.head[h];
            self.head[h] = at as i32;
        }
    }
    /// (længde, afstand) med voksende længde.
    fn find(&self, data: &[u8], at: usize, found: &mut Vec<(usize, usize)>) {
        found.clear();
        if at + 3 > data.len() {
            return;
        }
        let (mut p, mut best) = (self.prev[at], 2);
        for _ in 0..200 {
            if p < 0 || at - p as usize > MAX_OFFSET {
                break;
            }
            let q = p as usize;
            if at + best < data.len() && data[q + best] == data[at + best] {
                let n = same(data, q, at);
                if n > best {
                    found.push((n, at - q));
                    best = n;
                    if n >= LONG {
                        break;
                    }
                }
            }
            p = self.prev[q];
        }
    }
}

fn same(data: &[u8], a: usize, b: usize) -> usize {
    data[b..].iter().zip(&data[a..]).take_while(|(x, y)| x == y).count().min(65535)
}

enum Step {
    Literals(usize),
    /// Længde, afstand.
    Copy(usize, usize),
}

struct Writer {
    out: Vec<u8>,
    at: usize,
    mask: u8,
}

impl Writer {
    fn bit(&mut self, b: bool) {
        if self.mask == 0 {
            self.at = self.out.len();
            self.out.push(0);
            self.mask = 0x80;
        }
        if b {
            self.out[self.at] |= self.mask;
        }
        self.mask >>= 1;
    }
    fn number(&mut self, n: usize) {
        for i in (0..n.ilog2()).rev() {
            self.bit(false);
            self.bit(n >> i & 1 != 0);
        }
        self.bit(true);
    }
}

/// Alle stykker af `data`: (sted, pakket).
///
/// `time` er, hvor mange bit en del af koden må koste ekstra: hver tager 200-400
/// cyklusser at pakke ud, så et højere tal giver en større, men hurtigere fil.
pub fn pack(data: &[u8], base: &[u8], time: u32) -> Vec<(usize, Vec<u8>)> {
    let n = data.len();
    let mut finder = Finder { head: vec![-1; 1 << 18], prev: vec![-1; n] };
    for at in 0..n {
        finder.insert(data, at);
    }
    // hvor langt det, der ligger der, passer
    let mut keep = vec![0u32; n + 1];
    for at in (0..n).rev() {
        keep[at] = if data[at] == base[at] { (keep[at + 1] + 1).min(65535) } else { 0 };
    }
    let mut pieces = Vec::new();
    let mut start = 0;
    let mut found = Vec::new();
    while start < n {
        // et stykke kan højst nå så langt, som vejene er fulgt
        let mut paths = vec![[NONE; PATHS]; WINDOW + 65536 + 1];
        paths[0][0] = Path { cost: 0, ..NONE };
        let limit = ((PIECE - 8) * 8) as u32;
        let mut at = 0;
        while at < WINDOW && start + at < n {
            let here = paths[at];
            let pos = start + at;
            at += 1;
            if here[0].cost == u32::MAX {
                continue;
            }
            if here[0].cost > limit {
                break;
            }
            finder.find(data, pos, &mut found);
            for (i, p) in here.iter().enumerate().take_while(|(_, p)| p.cost != u32::MAX) {
                // en litteral mere
                let extra = if p.literals == 0 { u32::from(at != 1) + 1 + time } else { bits(p.literals as usize + 1) - bits(p.literals as usize) };
                add(&mut paths[at], Path { cost: p.cost + 8 + extra, literals: p.literals + 1, len: 1, from: i as u8, ..*p });
                if at == 1 {
                    continue; // et stykke begynder med litteraler
                }
                if p.literals != 0 {
                    let off = p.offset as usize;
                    let len = if off == 0 { keep[pos] as usize } else if off <= pos { same(data, pos - off, pos) } else { 0 };
                    let new = |k: usize| Path { cost: p.cost + 1 + time + bits(k), offset: p.offset, literals: 0, len: k as u32, from: i as u8 };
                    for k in lengths(len, 1) {
                        add(&mut paths[at - 1 + k], new(k));
                    }
                }
                let kept = keep[pos] as usize;
                let mut done = 1;
                for (len, off) in [(kept, 0)].into_iter().chain(found.iter().copied()) {
                    let first = if off == 0 { 2 } else { done + 1 };
                    let price = p.cost + 9 + time + bits((off >> 8) + 1);
                    for k in lengths(len, first) {
                        add(&mut paths[at - 1 + k], Path { cost: price + bits(k - 1), offset: off as u32, literals: 0, len: k as u32, from: i as u8 });
                    }
                    if off != 0 {
                        done = len;
                    }
                }
            }
            // midt i en lang gentagelse er der intet at vinde
            if here[0].cost != u32::MAX && (keep[pos] as usize >= LONG || found.last().is_some_and(|f| f.0 >= LONG)) {
                let k = (keep[pos] as usize).max(found.last().map_or(0, |f| f.0));
                if at > 1 {
                    at += k - 1;
                }
            }
        }
        // slut: det fjerneste sted, der er en vej til, inden for pladsen
        let mut last = (paths.len() - 1).min(n - start);
        while paths[last][0].cost > limit {
            last -= 1;
        }
        let mut steps = Vec::new();
        let (mut p, mut i) = (last, 0);
        while p > 0 {
            let q = paths[p][i];
            if q.literals != 0 {
                // litteralerne kom een ad gangen
                steps.push(Step::Literals(q.literals as usize));
                for _ in 1..q.literals {
                    i = paths[p][i].from as usize;
                    p -= 1;
                }
                i = paths[p][i].from as usize;
                p -= 1;
                continue;
            } else {
                steps.push(Step::Copy(q.len as usize, q.offset as usize));
            }
            p -= q.len as usize;
            i = q.from as usize;
        }
        steps.reverse();
        let body = write(data, start, &steps);
        assert!(body.len() <= PIECE, "stykket er for stort");
        pieces.push((start, body));
        start += last;
    }
    pieces
}

/// Længderne, der prøves, op til `len`.
fn lengths(len: usize, first: usize) -> impl Iterator<Item = usize> {
    let whole = len >= LONG;
    let short = if whole { 0..0 } else { first..len + 1 };
    short.chain(whole.then_some(len))
}

fn write(data: &[u8], start: usize, steps: &[Step]) -> Vec<u8> {
    let mut w = Writer { out: Vec::new(), at: 0, mask: 0 };
    let (mut at, mut offset, mut after_copy) = (start, 0, true);
    for (i, step) in steps.iter().enumerate() {
        match *step {
            Step::Literals(k) => {
                assert!(after_copy);
                if i > 0 {
                    w.bit(false);
                }
                w.number(k);
                w.out.extend(&data[at..at + k]);
                at += k;
                after_copy = false;
            }
            Step::Copy(k, off) => {
                if !after_copy && off == offset {
                    w.bit(false);
                    w.number(k);
                } else {
                    w.bit(true);
                    w.number((off >> 8) + 1);
                    w.out.push(off as u8);
                    w.number(k - 1);
                }
                offset = off;
                at += k;
                after_copy = true;
            }
        }
    }
    w.bit(true);
    w.number(256);
    w.out
}

/// Som `expand.s`.
pub fn unpack(src: &[u8], out: &mut [u8], mut at: usize) {
    struct Reader<'a> {
        src: &'a [u8],
        at: usize,
        bits: u8,
        left: u8,
    }
    impl Reader<'_> {
        fn byte(&mut self) -> u8 {
            self.at += 1;
            self.src[self.at - 1]
        }
        fn bit(&mut self) -> bool {
            if self.left == 0 {
                self.bits = self.byte();
                self.left = 8;
            }
            self.left -= 1;
            self.bits >> self.left & 1 != 0
        }
        fn number(&mut self) -> usize {
            let mut n = 1;
            while !self.bit() {
                n = n << 1 | usize::from(self.bit());
            }
            n
        }
    }
    let mut r = Reader { src, at: 0, bits: 0, left: 0 };
    let mut offset = 0;
    loop {
        let mut len = r.number();
        for _ in 0..len {
            out[at] = r.byte();
            at += 1;
        }
        let mut new = r.bit();
        if !new {
            len = r.number();
        }
        loop {
            if new {
                let high = r.number();
                if high == 256 {
                    assert_eq!(r.at, src.len());
                    return;
                }
                offset = (high - 1) << 8 | r.byte() as usize;
                len = r.number() + 1;
            }
            for _ in 0..len {
                out[at] = out[at - offset];
                at += 1;
            }
            new = r.bit();
            if !new {
                break;
            }
        }
    }
}
