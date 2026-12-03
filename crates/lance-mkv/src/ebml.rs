pub const idEbml: u32 = 0x1A45DFA3;
pub const idEbmlVersion: u32 = 0x4286;
pub const idEbmlReadVersion: u32 = 0x42F7;
pub const idEbmlMaxIdLength: u32 = 0x42F2;
pub const idEbmlMaxSizeLength: u32 = 0x42F3;
pub const idDocType: u32 = 0x4282;
pub const idDocTypeVersion: u32 = 0x4287;
pub const idDocTypeReadVersion: u32 = 0x4285;
pub const idVoid: u32 = 0xEC;
pub const idSegment: u32 = 0x18538067;
pub const idSeekHead: u32 = 0x114D9B74;
pub const idSeek: u32 = 0x4DBB;
pub const idSeekId: u32 = 0x53AB;
pub const idSeekPosition: u32 = 0x53AC;
pub const idInfo: u32 = 0x1549A966;
pub const idTimestampScale: u32 = 0x2AD7B1;
pub const idDuration: u32 = 0x4489;
pub const idTitle: u32 = 0x7BA9;
pub const idMuxingApp: u32 = 0x4D80;
pub const idWritingApp: u32 = 0x5741;
pub const idTracks: u32 = 0x1654AE6B;
pub const idTrackEntry: u32 = 0xAE;
pub const idTrackNumber: u32 = 0xD7;
pub const idTrackUid: u32 = 0x73C5;
pub const idTrackType: u32 = 0x83;
pub const idFlagEnabled: u32 = 0xB9;
pub const idFlagDefault: u32 = 0x88;
pub const idFlagLacing: u32 = 0x9C;
pub const idDefaultDuration: u32 = 0x23E383;
pub const idName: u32 = 0x536E;
pub const idLanguage: u32 = 0x22B59C;
pub const idCodecId: u32 = 0x86;
pub const idCodecPrivate: u32 = 0x63A2;
pub const idCodecDelay: u32 = 0x56AA;
pub const idSeekPreRoll: u32 = 0x56BB;
pub const idVideo: u32 = 0xE0;
pub const idPixelWidth: u32 = 0xB0;
pub const idPixelHeight: u32 = 0xBA;
pub const idAudio: u32 = 0xE1;
pub const idSamplingFrequency: u32 = 0xB5;
pub const idChannels: u32 = 0x9F;
pub const idCluster: u32 = 0x1F43B675;
pub const idTimestamp: u32 = 0xE7;
pub const idSimpleBlock: u32 = 0xA3;
pub const idCues: u32 = 0x1C53BB6B;
pub const idCuePoint: u32 = 0xBB;
pub const idCueTime: u32 = 0xB3;
pub const idCueTrackPositions: u32 = 0xB7;
pub const idCueTrack: u32 = 0xF7;
pub const idCueClusterPosition: u32 = 0xF1;
pub const idCueRelativePosition: u32 = 0xF0;
pub const idTags: u32 = 0x1254C367;
pub const idTag: u32 = 0x7373;
pub const idTargets: u32 = 0x63C0;
pub const idTagTrackUid: u32 = 0x63C5;
pub const idSimpleTag: u32 = 0x67C8;
pub const idTagName: u32 = 0x45A3;
pub const idTagString: u32 = 0x4487;

pub const unknownSize: [u8; 8] = [0x01, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF];

pub fn idLen(id: u32) -> usize {
    if id >= 0x100_0000 { 4 } else if id >= 0x1_0000 { 3 } else if id >= 0x100 { 2 } else { 1 }
}

pub fn putId(buf: &mut Vec<u8>, id: u32) {
    let len = idLen(id);
    buf.extend_from_slice(&id.to_be_bytes()[4 - len..]);
}

pub fn vintLen(value: u64) -> usize {
    let mut len = 1;
    while len < 8 && value >= (1u64 << (7 * len)) - 1 {
        len += 1;
    }
    len
}

pub fn putVintFixed(buf: &mut Vec<u8>, value: u64, len: usize) {
    let marked = value | (1u64 << (7 * len));
    buf.extend_from_slice(&marked.to_be_bytes()[8 - len..]);
}

pub fn putVint(buf: &mut Vec<u8>, value: u64) {
    putVintFixed(buf, value, vintLen(value));
}

pub fn uintLen(value: u64) -> usize {
    let bits = 64 - value.leading_zeros() as usize;
    bits.div_ceil(8).max(1)
}

pub fn putUint(buf: &mut Vec<u8>, id: u32, value: u64) {
    let len = uintLen(value);
    putId(buf, id);
    putVint(buf, len as u64);
    buf.extend_from_slice(&value.to_be_bytes()[8 - len..]);
}

pub fn putFloat(buf: &mut Vec<u8>, id: u32, value: f64) {
    putId(buf, id);
    putVint(buf, 8);
    buf.extend_from_slice(&value.to_be_bytes());
}

pub fn putBinary(buf: &mut Vec<u8>, id: u32, data: &[u8]) {
    putId(buf, id);
    putVint(buf, data.len() as u64);
    buf.extend_from_slice(data);
}

pub fn putString(buf: &mut Vec<u8>, id: u32, text: &str) {
    putBinary(buf, id, text.as_bytes());
}

pub fn putMaster(buf: &mut Vec<u8>, id: u32, content: &[u8]) {
    putBinary(buf, id, content);
}

pub fn putVoid(buf: &mut Vec<u8>, total: usize) {
    assert!(total >= 2, "void needs at least 2 bytes");
    buf.push(idVoid as u8);
    let payload = if total - 2 < 127 {
        putVintFixed(buf, (total - 2) as u64, 1);
        total - 2
    } else {
        putVintFixed(buf, (total - 9) as u64, 8);
        total - 9
    };
    buf.resize(buf.len() + payload, 0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vintEncoding() {
        let mut b = Vec::new();
        putVint(&mut b, 0);
        assert_eq!(b, [0x80]);
        b.clear();
        putVint(&mut b, 126);
        assert_eq!(b, [0xFE]);
        b.clear();
        putVint(&mut b, 127);
        assert_eq!(b, [0x40, 0x7F]);
        b.clear();
        putVint(&mut b, 16382);
        assert_eq!(b, [0x7F, 0xFE]);
        b.clear();
        putVint(&mut b, 16383);
        assert_eq!(b, [0x20, 0x3F, 0xFF]);
        b.clear();
        putVintFixed(&mut b, 5, 8);
        assert_eq!(b, [0x01, 0, 0, 0, 0, 0, 0, 5]);
        assert_eq!(vintLen((1u64 << 56) - 2), 8);
    }

    #[test]
    fn idAndUint() {
        let mut b = Vec::new();
        putId(&mut b, idSegment);
        putId(&mut b, idTimestampScale);
        putId(&mut b, idSeek);
        putId(&mut b, idSimpleBlock);
        assert_eq!(b, [0x18, 0x53, 0x80, 0x67, 0x2A, 0xD7, 0xB1, 0x4D, 0xBB, 0xA3]);
        b.clear();
        putUint(&mut b, idTimestampScale, 1_000_000);
        assert_eq!(b, [0x2A, 0xD7, 0xB1, 0x83, 0x0F, 0x42, 0x40]);
        b.clear();
        putUint(&mut b, idTrackNumber, 0);
        assert_eq!(b, [0xD7, 0x81, 0x00]);
        b.clear();
        putFloat(&mut b, idDuration, 1.0);
        assert_eq!(b, [0x44, 0x89, 0x88, 0x3F, 0xF0, 0, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn voidSizes() {
        for total in 2..400 {
            let mut b = Vec::new();
            putVoid(&mut b, total);
            assert_eq!(b.len(), total);
            assert_eq!(b[0], 0xEC);
        }
    }
}
