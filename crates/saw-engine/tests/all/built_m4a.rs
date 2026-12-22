const BIT_DEPTH: u8 = 16;
const STEADY_HISTORY: u8 = 200;
const SINGLE: u64 = 0;
const PAIR: u64 = 1;
const END: u64 = 7;

#[derive(Clone, Copy)]
pub(crate) struct Alac {
    pub(crate) frame_length: u32,
    pub(crate) channels: u8,
    pub(crate) rate: u32,
}

impl Alac {
    pub(crate) const STEREO: Alac = Alac { frame_length: 4_096, channels: 2, rate: 44_100 };

    fn cookie(self) -> Vec<u8> {
        let mut cookie = self.frame_length.to_be_bytes().to_vec();
        cookie.extend([0, BIT_DEPTH, 40, STEADY_HISTORY, 14, self.channels]);
        cookie.extend(255_u16.to_be_bytes());
        cookie.extend(0_u32.to_be_bytes());
        cookie.extend(0_u32.to_be_bytes());
        cookie.extend(self.rate.to_be_bytes());
        cookie
    }
}

#[derive(Default)]
pub(crate) struct Packet {
    bytes: Vec<u8>,
    used: u32,
}

impl Packet {
    fn put(mut self, value: u64, width: u32) -> Packet {
        for bit in (0..width).rev() {
            if self.used.is_multiple_of(8) {
                self.bytes.push(0);
            }
            let last = self.bytes.last_mut().expect("a byte was pushed");
            *last |= (((value >> bit) & 1) as u8) << (7 - self.used % 8);
            self.used += 1;
        }
        self
    }

    fn element_header(self, tag: u64, partial: Option<u32>, uncompressed: bool) -> Packet {
        let header = self.put(tag, 3).put(0, 4).put(0, 12).put(u64::from(partial.is_some()), 1).put(0, 2).put(u64::from(uncompressed), 1);
        match partial {
            Some(samples) => header.put(u64::from(samples), 32),
            None => header,
        }
    }

    pub(crate) fn silent_pair(self, frames: u32) -> Packet {
        (0..frames * 2).fold(self.element_header(PAIR, None, true), |packet, _| packet.put(0, u32::from(BIT_DEPTH)))
    }

    pub(crate) fn silent_single(self, frames: u32) -> Packet {
        let header = self.element_header(SINGLE, None, false).put(0, 8).put(0, 8);
        let channel = header.put(0, 4).put(0, 4).put(0, 3).put(0, 5);
        (0..frames).fold(channel, |packet, _| packet.put(0, 1))
    }

    pub(crate) fn partial_pair(self, samples: u32) -> Packet {
        self.element_header(PAIR, Some(samples), true)
    }

    pub(crate) fn partial_single(self, samples: u32) -> Packet {
        self.element_header(SINGLE, Some(samples), true)
    }

    pub(crate) fn predicted_single(self, samples: u32, order: u32) -> Packet {
        let header = self.element_header(SINGLE, Some(samples), false).put(0, 8).put(0, 8);
        let channel = (0..order).fold(header.put(0, 4).put(0, 4).put(0, 3).put(u64::from(order), 5), |packet, _| packet.put(0, 16));
        (0..samples).fold(channel, |packet, _| packet.put(0, 1))
    }

    pub(crate) fn ended(self) -> Vec<u8> {
        self.put(END, 3).bytes
    }
}

fn boxed(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut atom = u32::try_from(8 + body.len()).expect("a small atom").to_be_bytes().to_vec();
    atom.extend(kind);
    atom.extend(body);
    atom
}

fn full(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    boxed(kind, &[&[0, 0, 0, 0], body].concat())
}

fn words(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|value| value.to_be_bytes()).collect()
}

const IDENTITY: [u32; 9] = [0x0001_0000, 0, 0, 0, 0x0001_0000, 0, 0, 0, 0x4000_0000];

fn sample_entry(alac: Alac, entry_rate: u32) -> Vec<u8> {
    let mut entry = vec![0, 0, 0, 0, 0, 0, 0, 1];
    entry.extend([0; 8]);
    entry.extend(u16::from(alac.channels).to_be_bytes());
    entry.extend(u16::from(BIT_DEPTH).to_be_bytes());
    entry.extend([0; 4]);
    entry.extend((entry_rate << 16).to_be_bytes());
    entry.extend(full(b"alac", &alac.cookie()));
    boxed(b"alac", &entry)
}

fn sample_table(alac: Alac, entry_rate: u32, packets: &[Vec<u8>], data_at: u32) -> Vec<u8> {
    let count = u32::try_from(packets.len()).expect("a few packets");
    let sizes: Vec<u32> = packets.iter().map(|packet| u32::try_from(packet.len()).expect("a small packet")).collect();
    let table = [
        full(b"stsd", &[words(&[1]), sample_entry(alac, entry_rate)].concat()),
        full(b"stts", &words(&[1, count, alac.frame_length])),
        full(b"stsc", &words(&[1, 1, count, 1])),
        full(b"stsz", &words(&[[0, count].as_slice(), &sizes].concat())),
        full(b"stco", &words(&[1, data_at])),
    ];
    boxed(b"stbl", &table.concat())
}

fn movie(alac: Alac, entry_rate: u32, packets: &[Vec<u8>], data_at: u32) -> Vec<u8> {
    let duration = alac.frame_length * u32::try_from(packets.len()).expect("a few packets");
    let header = full(b"mvhd", &[words(&[0, 0, alac.rate, duration, 0x0001_0000]), vec![1, 0], vec![0; 10], words(&IDENTITY), vec![0; 24], words(&[2])].concat());
    let track_header = full(b"tkhd", &[words(&[0, 0, 1, 0, duration, 0, 0]), vec![0, 0, 0, 0, 1, 0, 0, 0], words(&IDENTITY), words(&[0, 0])].concat());
    let media_header = full(b"mdhd", &[words(&[0, 0, alac.rate, duration]), vec![0x55, 0xc4, 0, 0]].concat());
    let handler = full(b"hdlr", &[words(&[0]), b"soun".to_vec(), vec![0; 13]].concat());
    let information = boxed(b"minf", &[full(b"smhd", &[0, 0, 0, 0]), sample_table(alac, entry_rate, packets, data_at)].concat());
    let media = boxed(b"mdia", &[media_header, handler, information].concat());
    boxed(b"moov", &[header, boxed(b"trak", &[track_header, media].concat())].concat())
}

pub(crate) fn alac_m4a(alac: Alac, entry_rate: u32, packets: &[Vec<u8>]) -> Vec<u8> {
    let kind = boxed(b"ftyp", b"M4A \0\0\0\0M4A isom");
    let before_data = kind.len() + movie(alac, entry_rate, packets, 0).len() + 8;
    let data_at = u32::try_from(before_data).expect("a small file");
    [kind, movie(alac, entry_rate, packets, data_at), boxed(b"mdat", &packets.concat())].concat()
}
