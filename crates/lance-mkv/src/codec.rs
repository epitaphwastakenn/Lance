use anyhow::{Context, Result, bail};

pub fn isAnnexB(data: &[u8]) -> bool {
    data.starts_with(&[0, 0, 1]) || data.starts_with(&[0, 0, 0, 1])
}

pub struct NalIter<'a> {
    data: &'a [u8],
    pos: usize
}

fn findStartCode(data: &[u8], from: usize) -> Option<(usize, usize)> {
    let mut p = from + 2;
    while p < data.len() {
        let idx = memchr::memchr(1, &data[p..])?;
        let abs = p + idx;
        if data[abs - 1] == 0 && data[abs - 2] == 0 {
            return Some((abs - 2, abs + 1));
        }
        p = abs + 1;
    }
    None
}

impl<'a> Iterator for NalIter<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<&'a [u8]> {
        while self.pos < self.data.len() {
            let start = self.pos;
            let end = match findStartCode(self.data, start) {
                Some((sc, next)) => {
                    self.pos = next;
                    sc
                }
                None => {
                    self.pos = self.data.len();
                    self.data.len()
                }
            };
            let mut nalEnd = end;
            while nalEnd > start && self.data[nalEnd - 1] == 0 {
                nalEnd -= 1;
            }
            if nalEnd > start {
                return Some(&self.data[start..nalEnd]);
            }
        }
        None
    }
}

pub fn nalUnits(data: &[u8]) -> NalIter<'_> {
    let pos = findStartCode(data, 0).map_or(data.len(), |(_, next)| next);
    NalIter { data, pos }
}

pub fn annexBToLengthPrefixed(data: &[u8], out: &mut Vec<u8>) {
    if !isAnnexB(data) {
        out.extend_from_slice(data);
        return;
    }
    out.reserve(data.len() + 16);
    for nal in nalUnits(data) {
        out.extend_from_slice(&(nal.len() as u32).to_be_bytes());
        out.extend_from_slice(nal);
    }
}

pub fn unescapeRbsp(nal: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(nal.len());
    let mut zeros = 0;
    for &b in nal {
        if zeros >= 2 && b == 3 {
            zeros = 0;
            continue;
        }
        if b == 0 { zeros += 1 } else { zeros = 0 }
        out.push(b);
    }
    out
}

pub struct BitReader<'a> {
    data: &'a [u8],
    bit: usize
}

impl<'a> BitReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, bit: 0 }
    }

    pub fn bitPos(&self) -> usize {
        self.bit
    }

    pub fn readBit(&mut self) -> Result<u32> {
        let byte = *self.data.get(self.bit / 8).context("bitstream truncated")?;
        let v = (byte >> (7 - (self.bit % 8))) & 1;
        self.bit += 1;
        Ok(v as u32)
    }

    pub fn readBits(&mut self, n: u32) -> Result<u64> {
        let mut v = 0u64;
        for _ in 0..n {
            v = (v << 1) | self.readBit()? as u64;
        }
        Ok(v)
    }

    pub fn skip(&mut self, n: usize) -> Result<()> {
        if self.bit + n > self.data.len() * 8 {
            bail!("bitstream truncated");
        }
        self.bit += n;
        Ok(())
    }

    pub fn readUe(&mut self) -> Result<u32> {
        let mut zeros = 0;
        while self.readBit()? == 0 {
            zeros += 1;
            if zeros > 31 {
                bail!("invalid exp-golomb code");
            }
        }
        Ok(((1u64 << zeros) - 1 + self.readBits(zeros)?) as u32)
    }

    pub fn readUvlc(&mut self) -> Result<u32> {
        let mut zeros = 0;
        while self.readBit()? == 0 {
            zeros += 1;
            if zeros >= 32 {
                return Ok(u32::MAX);
            }
        }
        Ok(((1u64 << zeros) - 1 + self.readBits(zeros)?) as u32)
    }
}

pub fn h264NalType(nal: &[u8]) -> u8 {
    nal.first().map_or(0, |b| b & 0x1F)
}

pub fn hevcNalType(nal: &[u8]) -> u8 {
    nal.first().map_or(0, |b| (b >> 1) & 0x3F)
}

pub fn buildAvcC(sequenceHeader: &[u8]) -> Result<Vec<u8>> {
    let mut spsList: Vec<&[u8]> = Vec::new();
    let mut ppsList: Vec<&[u8]> = Vec::new();
    let mut spsExtList: Vec<&[u8]> = Vec::new();
    for nal in nalUnits(sequenceHeader) {
        match h264NalType(nal) {
            7 => spsList.push(nal),
            8 => ppsList.push(nal),
            13 => spsExtList.push(nal),
            _ => {}
        }
    }
    let sps = *spsList.first().context("H.264 sequence header has no SPS")?;
    if ppsList.is_empty() {
        bail!("H.264 sequence header has no PPS");
    }
    if sps.len() < 4 {
        bail!("H.264 SPS too short");
    }
    let profile = sps[1];
    let mut out = vec![1, profile, sps[2], sps[3], 0xFF, 0xE0 | spsList.len() as u8];
    for s in &spsList {
        out.extend_from_slice(&(s.len() as u16).to_be_bytes());
        out.extend_from_slice(s);
    }
    out.push(ppsList.len() as u8);
    for p in &ppsList {
        out.extend_from_slice(&(p.len() as u16).to_be_bytes());
        out.extend_from_slice(p);
    }
    if matches!(profile, 100 | 110 | 122 | 144) {
        let rbsp = unescapeRbsp(sps);
        let mut r = BitReader::new(&rbsp[4..]);
        r.readUe()?;
        let chroma = r.readUe()?;
        if chroma == 3 {
            r.readBit()?;
        }
        let depthLuma = r.readUe()?;
        let depthChroma = r.readUe()?;
        out.push(0xFC | (chroma as u8 & 3));
        out.push(0xF8 | (depthLuma as u8 & 7));
        out.push(0xF8 | (depthChroma as u8 & 7));
        out.push(spsExtList.len() as u8);
        for e in &spsExtList {
            out.extend_from_slice(&(e.len() as u16).to_be_bytes());
            out.extend_from_slice(e);
        }
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq)]
pub struct HevcSpsInfo {
    pub profileSpace: u8,
    pub tierFlag: u8,
    pub profileIdc: u8,
    pub compatibilityFlags: u32,
    pub constraintFlags: u64,
    pub levelIdc: u8,
    pub maxSubLayersMinus1: u8,
    pub temporalIdNesting: u8,
    pub chromaFormatIdc: u8,
    pub width: u32,
    pub height: u32,
    pub bitDepthLumaMinus8: u8,
    pub bitDepthChromaMinus8: u8
}

pub fn parseHevcSps(nal: &[u8]) -> Result<HevcSpsInfo> {
    let rbsp = unescapeRbsp(nal);
    let mut r = BitReader::new(&rbsp);
    r.skip(16)?;
    r.skip(4)?;
    let maxSubLayersMinus1 = r.readBits(3)? as u8;
    let temporalIdNesting = r.readBits(1)? as u8;
    let profileSpace = r.readBits(2)? as u8;
    let tierFlag = r.readBits(1)? as u8;
    let profileIdc = r.readBits(5)? as u8;
    let compatibilityFlags = r.readBits(32)? as u32;
    let constraintFlags = r.readBits(48)?;
    let levelIdc = r.readBits(8)? as u8;
    let mut profilePresent = [false; 8];
    let mut levelPresent = [false; 8];
    for i in 0..maxSubLayersMinus1 as usize {
        profilePresent[i] = r.readBit()? == 1;
        levelPresent[i] = r.readBit()? == 1;
    }
    if maxSubLayersMinus1 > 0 {
        for _ in maxSubLayersMinus1..8 {
            r.skip(2)?;
        }
    }
    for i in 0..maxSubLayersMinus1 as usize {
        if profilePresent[i] {
            r.skip(88)?;
        }
        if levelPresent[i] {
            r.skip(8)?;
        }
    }
    r.readUe()?;
    let chromaFormatIdc = r.readUe()? as u8;
    if chromaFormatIdc == 3 {
        r.readBit()?;
    }
    let mut width = r.readUe()?;
    let mut height = r.readUe()?;
    if r.readBit()? == 1 {
        let left = r.readUe()?;
        let right = r.readUe()?;
        let top = r.readUe()?;
        let bottom = r.readUe()?;
        let subW = if chromaFormatIdc == 1 || chromaFormatIdc == 2 { 2 } else { 1 };
        let subH = if chromaFormatIdc == 1 { 2 } else { 1 };
        width = width.saturating_sub(subW * (left + right));
        height = height.saturating_sub(subH * (top + bottom));
    }
    let bitDepthLumaMinus8 = r.readUe()? as u8;
    let bitDepthChromaMinus8 = r.readUe()? as u8;
    Ok(HevcSpsInfo { profileSpace, tierFlag, profileIdc, compatibilityFlags, constraintFlags, levelIdc, maxSubLayersMinus1, temporalIdNesting, chromaFormatIdc, width, height, bitDepthLumaMinus8, bitDepthChromaMinus8 })
}

pub fn buildHvcC(sequenceHeader: &[u8]) -> Result<Vec<u8>> {
    let mut vps: Vec<&[u8]> = Vec::new();
    let mut sps: Vec<&[u8]> = Vec::new();
    let mut pps: Vec<&[u8]> = Vec::new();
    for nal in nalUnits(sequenceHeader) {
        match hevcNalType(nal) {
            32 => vps.push(nal),
            33 => sps.push(nal),
            34 => pps.push(nal),
            _ => {}
        }
    }
    let first = *sps.first().context("HEVC sequence header has no SPS")?;
    if vps.is_empty() || pps.is_empty() {
        bail!("HEVC sequence header needs VPS, SPS and PPS");
    }
    let info = parseHevcSps(first)?;
    let mut out = Vec::with_capacity(64 + sequenceHeader.len());
    out.push(1);
    out.push((info.profileSpace << 6) | (info.tierFlag << 5) | info.profileIdc);
    out.extend_from_slice(&info.compatibilityFlags.to_be_bytes());
    out.extend_from_slice(&info.constraintFlags.to_be_bytes()[2..]);
    out.push(info.levelIdc);
    out.extend_from_slice(&0xF000u16.to_be_bytes());
    out.push(0xFC);
    out.push(0xFC | info.chromaFormatIdc);
    out.push(0xF8 | info.bitDepthLumaMinus8);
    out.push(0xF8 | info.bitDepthChromaMinus8);
    out.extend_from_slice(&0u16.to_be_bytes());
    out.push(((info.maxSubLayersMinus1 + 1) << 3) | (info.temporalIdNesting << 2) | 3);
    out.push(3);
    for (nalType, list) in [(32u8, &vps), (33, &sps), (34, &pps)] {
        out.push(nalType);
        out.extend_from_slice(&(list.len() as u16).to_be_bytes());
        for nal in list.iter() {
            out.extend_from_slice(&(nal.len() as u16).to_be_bytes());
            out.extend_from_slice(nal);
        }
    }
    Ok(out)
}

pub const obuSequenceHeader: u8 = 1;
pub const obuTemporalDelimiter: u8 = 2;
pub const obuFrameHeader: u8 = 3;
pub const obuFrame: u8 = 6;
pub const obuPadding: u8 = 15;

#[derive(Debug, Clone, Copy)]
pub struct Obu {
    pub obuType: u8,
    pub start: usize,
    pub payloadStart: usize,
    pub end: usize
}

fn readLeb128(data: &[u8], pos: &mut usize) -> Result<u64> {
    let mut value = 0u64;
    for i in 0..8 {
        let b = *data.get(*pos).context("truncated leb128")?;
        *pos += 1;
        value |= ((b & 0x7F) as u64) << (7 * i);
        if b & 0x80 == 0 {
            return Ok(value);
        }
    }
    bail!("leb128 too long")
}

pub fn parseObus(data: &[u8], mut visit: impl FnMut(Obu)) -> Result<()> {
    let mut pos = 0;
    while pos < data.len() {
        let start = pos;
        let header = data[pos];
        let obuType = (header >> 3) & 0xF;
        let hasExtension = header & 0x04 != 0;
        let hasSize = header & 0x02 != 0;
        pos += 1 + hasExtension as usize;
        let size = if hasSize { readLeb128(data, &mut pos)? as usize } else { data.len().saturating_sub(pos) };
        let payloadStart = pos;
        let end = payloadStart.checked_add(size).filter(|&e| e <= data.len()).context("OBU exceeds buffer")?;
        visit(Obu { obuType, start, payloadStart, end });
        pos = end;
    }
    Ok(())
}

pub fn av1ToBlock(data: &[u8], out: &mut Vec<u8>) {
    out.reserve(data.len());
    let mark = out.len();
    let res = parseObus(data, |obu| {
        if obu.obuType != obuTemporalDelimiter && obu.obuType != obuPadding {
            out.extend_from_slice(&data[obu.start..obu.end]);
        }
    });
    if res.is_err() {
        out.truncate(mark);
        out.extend_from_slice(data);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Av1SequenceInfo {
    pub seqProfile: u8,
    pub seqLevelIdx0: u8,
    pub seqTier0: u8,
    pub highBitdepth: u8,
    pub twelveBit: u8,
    pub monochrome: u8,
    pub subsamplingX: u8,
    pub subsamplingY: u8,
    pub chromaSamplePosition: u8,
    pub maxWidth: u32,
    pub maxHeight: u32,
    pub reducedStillPictureHeader: bool
}

pub fn parseAv1SequenceHeader(payload: &[u8]) -> Result<Av1SequenceInfo> {
    let mut r = BitReader::new(payload);
    let seqProfile = r.readBits(3)? as u8;
    r.readBit()?;
    let reduced = r.readBit()? == 1;
    let mut seqLevelIdx0 = 0u8;
    let mut seqTier0 = 0u8;
    if reduced {
        seqLevelIdx0 = r.readBits(5)? as u8;
    } else {
        let timingInfo = r.readBit()? == 1;
        let mut decoderModelInfo = false;
        let mut bufferDelayLength = 0u32;
        if timingInfo {
            r.skip(64)?;
            if r.readBit()? == 1 {
                r.readUvlc()?;
            }
            decoderModelInfo = r.readBit()? == 1;
            if decoderModelInfo {
                bufferDelayLength = r.readBits(5)? as u32 + 1;
                r.skip(32)?;
                r.skip(10)?;
            }
        }
        let initialDisplayDelay = r.readBit()? == 1;
        let opCount = r.readBits(5)? as usize + 1;
        for i in 0..opCount {
            r.skip(12)?;
            let level = r.readBits(5)? as u8;
            let tier = if level > 7 { r.readBit()? as u8 } else { 0 };
            if i == 0 {
                seqLevelIdx0 = level;
                seqTier0 = tier;
            }
            if decoderModelInfo && r.readBit()? == 1 {
                r.skip(2 * bufferDelayLength as usize + 1)?;
            }
            if initialDisplayDelay && r.readBit()? == 1 {
                r.skip(4)?;
            }
        }
    }
    let widthBits = r.readBits(4)? as u32 + 1;
    let heightBits = r.readBits(4)? as u32 + 1;
    let maxWidth = r.readBits(widthBits)? as u32 + 1;
    let maxHeight = r.readBits(heightBits)? as u32 + 1;
    if !reduced && r.readBit()? == 1 {
        r.skip(7)?;
    }
    r.skip(3)?;
    if !reduced {
        r.skip(4)?;
        let orderHint = r.readBit()? == 1;
        if orderHint {
            r.skip(2)?;
        }
        let forceScreenContent = if r.readBit()? == 1 { 2 } else { r.readBit()? };
        if forceScreenContent > 0 && r.readBit()? == 0 {
            r.readBit()?;
        }
        if orderHint {
            r.skip(3)?;
        }
    }
    r.skip(3)?;
    let highBitdepth = r.readBit()? as u8;
    let mut twelveBit = 0u8;
    if seqProfile == 2 && highBitdepth == 1 {
        twelveBit = r.readBit()? as u8;
    }
    let monochrome = if seqProfile == 1 { 0 } else { r.readBit()? as u8 };
    let (mut cp, mut tc, mut mc) = (2u64, 2u64, 2u64);
    if r.readBit()? == 1 {
        cp = r.readBits(8)?;
        tc = r.readBits(8)?;
        mc = r.readBits(8)?;
    }
    let (mut subsamplingX, mut subsamplingY, mut chromaSamplePosition) = (1u8, 1u8, 0u8);
    if monochrome == 1 {
        r.readBit()?;
    } else if cp == 1 && tc == 13 && mc == 0 {
        subsamplingX = 0;
        subsamplingY = 0;
    } else {
        r.readBit()?;
        match seqProfile {
            0 => {}
            1 => {
                subsamplingX = 0;
                subsamplingY = 0;
            }
            _ => {
                if twelveBit == 1 {
                    subsamplingX = r.readBit()? as u8;
                    subsamplingY = if subsamplingX == 1 { r.readBit()? as u8 } else { 0 };
                } else {
                    subsamplingX = 1;
                    subsamplingY = 0;
                }
            }
        }
        if subsamplingX == 1 && subsamplingY == 1 {
            chromaSamplePosition = r.readBits(2)? as u8;
        }
    }
    Ok(Av1SequenceInfo { seqProfile, seqLevelIdx0, seqTier0, highBitdepth, twelveBit, monochrome, subsamplingX, subsamplingY, chromaSamplePosition, maxWidth, maxHeight, reducedStillPictureHeader: reduced })
}

pub fn buildAv1C(sequenceHeader: &[u8]) -> Result<Vec<u8>> {
    let mut found = None;
    parseObus(sequenceHeader, |obu| {
        if obu.obuType == obuSequenceHeader && found.is_none() {
            found = Some(obu);
        }
    })?;
    let obu = found.context("AV1 sequence header OBU not found")?;
    let info = parseAv1SequenceHeader(&sequenceHeader[obu.payloadStart..obu.end])?;
    let mut out = Vec::with_capacity(4 + obu.end - obu.start + 8);
    out.push(0x81);
    out.push((info.seqProfile << 5) | (info.seqLevelIdx0 & 0x1F));
    out.push((info.seqTier0 << 7) | (info.highBitdepth << 6) | (info.twelveBit << 5) | (info.monochrome << 4) | (info.subsamplingX << 3) | (info.subsamplingY << 2) | info.chromaSamplePosition);
    out.push(0);
    let header = sequenceHeader[obu.start];
    if header & 0x02 != 0 {
        out.extend_from_slice(&sequenceHeader[obu.start..obu.end]);
    } else {
        let headerLen = obu.payloadStart - obu.start;
        out.push(header | 0x02);
        out.extend_from_slice(&sequenceHeader[obu.start + 1..obu.start + headerLen]);
        let mut size = obu.end - obu.payloadStart;
        loop {
            let b = (size & 0x7F) as u8;
            size >>= 7;
            if size == 0 {
                out.push(b);
                break;
            }
            out.push(b | 0x80);
        }
        out.extend_from_slice(&sequenceHeader[obu.payloadStart..obu.end]);
    }
    Ok(out)
}

pub fn opusPreSkip(opusHead: &[u8]) -> Option<u16> {
    if opusHead.len() >= 19 && &opusHead[..8] == b"OpusHead" { Some(u16::from_le_bytes([opusHead[10], opusHead[11]])) } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn annexBMixedStartCodes() {
        let data = [0, 0, 0, 1, 0x67, 1, 2, 0, 0, 1, 0x68, 3, 0, 0, 0, 1, 0x65, 4, 5, 6];
        let mut out = Vec::new();
        annexBToLengthPrefixed(&data, &mut out);
        assert_eq!(out, [0, 0, 0, 3, 0x67, 1, 2, 0, 0, 0, 2, 0x68, 3, 0, 0, 0, 4, 0x65, 4, 5, 6]);
        let nals: Vec<&[u8]> = nalUnits(&data).collect();
        assert_eq!(nals.len(), 3);
    }

    #[test]
    fn annexBKeepsEmulationAndTrailingZeros() {
        let data = [0, 0, 1, 0x41, 0, 0, 3, 1, 9, 0, 0, 0, 0, 1, 0x41, 7];
        let mut out = Vec::new();
        annexBToLengthPrefixed(&data, &mut out);
        assert_eq!(out, [0, 0, 0, 6, 0x41, 0, 0, 3, 1, 9, 0, 0, 0, 2, 0x41, 7]);
    }

    #[test]
    fn notAnnexBPassesThrough() {
        let data = [0, 0, 0, 2, 0x41, 7];
        let mut out = Vec::new();
        annexBToLengthPrefixed(&data, &mut out);
        assert_eq!(out, data);
    }

    #[test]
    fn rbspUnescape() {
        assert_eq!(unescapeRbsp(&[1, 0, 0, 3, 0, 0, 0, 3, 1]), [1, 0, 0, 0, 0, 0, 1]);
        assert_eq!(unescapeRbsp(&[0, 0, 3, 3]), [0, 0, 3]);
    }

    #[test]
    fn expGolomb() {
        let data = [0b1010_0110, 0b0011_1000];
        let mut r = BitReader::new(&data);
        assert_eq!(r.readUe().unwrap(), 0);
        assert_eq!(r.readUe().unwrap(), 1);
        assert_eq!(r.readUe().unwrap(), 2);
        assert_eq!(r.readUe().unwrap(), 13);
    }

    const h264Header: [u8; 34] = [0, 0, 0, 1, 0x67, 0x64, 0x00, 0x28, 0xAC, 0xD9, 0x40, 0x78, 0x02, 0x27, 0xE5, 0xC0, 0x44, 0x00, 0x00, 0x03, 0x00, 0x04, 0x00, 0x00, 0x03, 0x00, 0xF0, 0x3C, 0x60, 0xC6, 0x58, 0, 0, 1];

    #[test]
    fn avcCFromSpsPps() {
        let mut seq = h264Header.to_vec();
        seq.extend_from_slice(&[0x68, 0xEB, 0xE3, 0xCB, 0x22, 0xC0]);
        let avcC = buildAvcC(&seq).unwrap();
        assert_eq!(&avcC[..6], &[1, 0x64, 0x00, 0x28, 0xFF, 0xE1]);
        let spsLen = u16::from_be_bytes([avcC[6], avcC[7]]) as usize;
        assert_eq!(spsLen, 27);
        assert_eq!(avcC[8], 0x67);
        let p = 8 + spsLen;
        assert_eq!(avcC[p], 1);
        assert_eq!(u16::from_be_bytes([avcC[p + 1], avcC[p + 2]]), 6);
        let ext = &avcC[p + 3 + 6..];
        assert_eq!(ext, &[0xFD, 0xF8, 0xF8, 0]);
    }

    #[test]
    fn hvcCFromParameterSets() {
        let vps = [0x40, 0x01, 0x0C, 0x01, 0xFF, 0xFF, 0x01, 0x60, 0x00, 0x00, 0x03, 0x00, 0x90, 0x00, 0x00, 0x03, 0x00, 0x00, 0x03, 0x00, 0x7B, 0x95, 0x98, 0x09];
        let sps = [0x42, 0x01, 0x01, 0x01, 0x60, 0x00, 0x00, 0x03, 0x00, 0x90, 0x00, 0x00, 0x03, 0x00, 0x00, 0x03, 0x00, 0x7B, 0xA0, 0x02, 0x80, 0x80, 0x2D, 0x16, 0x59, 0x59, 0xA4, 0x93, 0x2B, 0xC0, 0x5A, 0x02, 0x00, 0x00, 0x03, 0x00, 0x02, 0x00, 0x00, 0x03, 0x00, 0x3C, 0x10];
        let pps = [0x44, 0x01, 0xC1, 0x72, 0xB4, 0x62, 0x40];
        let mut seq = Vec::new();
        for nal in [&vps[..], &sps[..], &pps[..]] {
            seq.extend_from_slice(&[0, 0, 0, 1]);
            seq.extend_from_slice(nal);
        }
        let info = parseHevcSps(&sps).unwrap();
        assert_eq!(info.profileIdc, 1);
        assert_eq!(info.levelIdc, 123);
        assert_eq!(info.chromaFormatIdc, 1);
        assert_eq!((info.width, info.height), (1280, 720));
        assert_eq!(info.bitDepthLumaMinus8, 0);
        let hvcC = buildHvcC(&seq).unwrap();
        assert_eq!(hvcC[0], 1);
        assert_eq!(hvcC[1], 0x01);
        assert_eq!(&hvcC[2..6], &[0x60, 0, 0, 0]);
        assert_eq!(&hvcC[6..12], &[0x90, 0, 0, 0, 0, 0]);
        assert_eq!(hvcC[12], 123);
        assert_eq!(&hvcC[13..15], &[0xF0, 0x00]);
        assert_eq!(hvcC[15], 0xFC);
        assert_eq!(hvcC[16], 0xFD);
        assert_eq!(hvcC[17], 0xF8);
        assert_eq!(hvcC[18], 0xF8);
        assert_eq!(hvcC[21] & 3, 3);
        assert_eq!(hvcC[22], 3);
        assert_eq!(hvcC[23], 32);
        assert_eq!(u16::from_be_bytes([hvcC[24], hvcC[25]]), 1);
        assert_eq!(u16::from_be_bytes([hvcC[26], hvcC[27]]) as usize, vps.len());
        assert_eq!(hvcC.len(), 23 + 3 * 5 + vps.len() + sps.len() + pps.len());
    }

    #[test]
    fn av1COfSequenceHeader() {
        let seqObu = [0x0A, 0x0B, 0x00, 0x00, 0x00, 0x42, 0xA6, 0x7F, 0xD9, 0xE0, 0x10, 0xCC, 0x02];
        let mut tu = vec![0x12, 0x00];
        tu.extend_from_slice(&seqObu);
        let av1C = buildAv1C(&tu).unwrap();
        assert_eq!(&av1C[..4], &[0x81, 0x08, 0x0C, 0x00]);
        assert_eq!(&av1C[4..], &seqObu);
        let info = parseAv1SequenceHeader(&seqObu[2..]).unwrap();
        assert_eq!((info.seqProfile, info.seqLevelIdx0, info.maxWidth, info.maxHeight), (0, 8, 1280, 720));
    }

    #[test]
    fn av1CAddsSizeField() {
        let seqObu = [0x08, 0x00, 0x00, 0x00, 0x42, 0xA6, 0x7F, 0xD9, 0xE0, 0x10, 0xCC, 0x02];
        let av1C = buildAv1C(&seqObu).unwrap();
        assert_eq!(&av1C[4..6], &[0x0A, 0x0B]);
        assert_eq!(&av1C[6..], &seqObu[1..]);
    }

    #[test]
    fn hvcCFromNvencHeaders() {
        let seq = [0, 0, 0, 1, 0x40, 0x01, 0x0C, 0x01, 0xFF, 0xFF, 0x01, 0x60, 0x00, 0x00, 0x03, 0x00, 0x90, 0x00, 0x00, 0x03, 0x00, 0x00, 0x03, 0x00, 0x78, 0x97, 0x02, 0x40, 0, 0, 0, 1, 0x42, 0x01, 0x01, 0x01, 0x60, 0x00, 0x00, 0x03, 0x00, 0x90, 0x00, 0x00, 0x03, 0x00, 0x00, 0x03, 0x00, 0x78, 0xA0, 0x02, 0x80, 0x80, 0x2E, 0x1F, 0x13, 0x96, 0x5D, 0x29, 0x08, 0x46, 0x45, 0xFD, 0x0C, 0x04, 0x04, 0x00, 0x00, 0x03, 0x00, 0x04, 0x00, 0x00, 0x03, 0x00, 0xF1, 0x80, 0x17, 0x79, 0x44, 0x00, 0x02, 0xDC, 0x6C, 0x00, 0x00, 0xF4, 0x24, 0x04, 0, 0, 0, 1, 0x44, 0x01, 0xC1, 0xAD, 0xF0, 0x33, 0x24, 0, 0, 0, 1, 0x4E, 0x01, 0x03];
        let hvcC = buildHvcC(&seq).unwrap();
        assert_eq!(&hvcC[..13], &[1, 0x01, 0x60, 0, 0, 0, 0x90, 0, 0, 0, 0, 0, 120]);
        assert_eq!(&hvcC[15..19], &[0xFC, 0xFD, 0xF8, 0xF8]);
        assert_eq!(hvcC[21], 0x0F);
        assert_eq!(hvcC[22], 3);
        let sps = nalUnits(&seq).nth(1).unwrap();
        let info = parseHevcSps(sps).unwrap();
        assert_eq!((info.width, info.height, info.levelIdc), (1280, 720, 120));
    }

    #[test]
    fn av1DropsTemporalDelimiter() {
        let tu = [0x12, 0x00, 0x32, 0x02, 0xAA, 0xBB, 0x7A, 0x01, 0x00];
        let mut out = Vec::new();
        av1ToBlock(&tu, &mut out);
        assert_eq!(out, [0x32, 0x02, 0xAA, 0xBB]);
    }
}
