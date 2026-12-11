pub(super) struct Member<'a> {
    pub(super) name: &'a str,
    pub(super) mode: u32,
    pub(super) bytes: &'a [u8],
}

const LOCAL_HEADER: u32 = 0x0403_4b50;
const CENTRAL_HEADER: u32 = 0x0201_4b50;
const END_OF_CENTRAL: u32 = 0x0605_4b50;
const VERSION_NEEDED: u16 = 20;
const MADE_ON_UNIX: u16 = (3 << 8) | VERSION_NEEDED;
const STORED: u16 = 0;
const MIDNIGHT: u16 = 0;
const FIRST_OF_JANUARY_1980: u16 = (1 << 5) | 1;

pub(super) fn stored(members: &[Member]) -> Vec<u8> {
    let mut archive = Vec::new();
    let mut central = Vec::new();
    for member in members {
        let offset = archive.len();
        let common = common_fields(member);
        put32(&mut archive, LOCAL_HEADER);
        archive.extend_from_slice(&common);
        archive.extend_from_slice(member.name.as_bytes());
        archive.extend_from_slice(member.bytes);

        put32(&mut central, CENTRAL_HEADER);
        put16(&mut central, MADE_ON_UNIX);
        central.extend_from_slice(&common);
        put16(&mut central, 0);
        put16(&mut central, 0);
        put16(&mut central, 0);
        put32(&mut central, member.mode << 16);
        put32(&mut central, size(offset));
        central.extend_from_slice(member.name.as_bytes());
    }
    let central_at = archive.len();
    archive.extend_from_slice(&central);
    put32(&mut archive, END_OF_CENTRAL);
    put16(&mut archive, 0);
    put16(&mut archive, 0);
    put16(&mut archive, count(members.len()));
    put16(&mut archive, count(members.len()));
    put32(&mut archive, size(central.len()));
    put32(&mut archive, size(central_at));
    put16(&mut archive, 0);
    archive
}

fn common_fields(member: &Member) -> Vec<u8> {
    let mut fields = Vec::new();
    put16(&mut fields, VERSION_NEEDED);
    put16(&mut fields, 0);
    put16(&mut fields, STORED);
    put16(&mut fields, MIDNIGHT);
    put16(&mut fields, FIRST_OF_JANUARY_1980);
    put32(&mut fields, crc_32(member.bytes));
    put32(&mut fields, size(member.bytes.len()));
    put32(&mut fields, size(member.bytes.len()));
    put16(&mut fields, count(member.name.len()));
    put16(&mut fields, 0);
    fields
}

pub(super) fn crc_32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(u32::MAX, |crc, &byte| {
        (0..8).fold(crc ^ u32::from(byte), |crc, _| if crc & 1 == 1 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 })
    })
}

fn size(length: usize) -> u32 {
    u32::try_from(length).expect("a bundle far under 4 GB")
}

fn count(length: usize) -> u16 {
    u16::try_from(length).expect("a handful of members with short names")
}

fn put16(into: &mut Vec<u8>, value: u16) {
    into.extend_from_slice(&value.to_le_bytes());
}

fn put32(into: &mut Vec<u8>, value: u32) {
    into.extend_from_slice(&value.to_le_bytes());
}
