mod sys;

use std::ffi::{CStr, c_void};
use std::mem::zeroed;
use std::ptr::null_mut;
use std::sync::OnceLock;

use anyhow::{Result, anyhow, bail};
use lance_ipc::{RateControl, RateControlMode, VideoCodec};
use libloading::os::windows::{LOAD_LIBRARY_SEARCH_SYSTEM32, Library};
use windows::Win32::Graphics::Direct3D11::{D3D11_TEXTURE2D_DESC, ID3D11Device, ID3D11Texture2D};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_NV12;
use windows::core::Interface;

use sys::*;

#[derive(Debug, Clone, PartialEq)]
pub struct EncoderSettings { pub codec: VideoCodec, pub width: u32, pub height: u32, pub fpsNum: u32, pub fpsDen: u32, pub rateControl: RateControl, pub preset: u8, pub gopFrames: u32 }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodedPacket { pub data: Vec<u8>, pub ptsHns: i64, pub keyframe: bool }

const bitstreamRing: usize = 4;
const maxRegistrations: usize = 16;
const seqHeaderCapacity: usize = 1024;

struct Api { fns: NV_ENCODE_API_FUNCTION_LIST, maxVersion: u32, _lib: Library }

unsafe impl Send for Api {}
unsafe impl Sync for Api {}

static apiCell: OnceLock<std::result::Result<Api, String>> = OnceLock::new();

macro_rules! nv {
    ($api:expr, $f:ident $(, $arg:expr)*) => { unsafe { ($api.fns.$f.unwrap_unchecked())($($arg),*) } };
}

fn api() -> Result<&'static Api> {
    match apiCell.get_or_init(loadApi) {
        Ok(a) => Ok(a),
        Err(e) => Err(anyhow!("{e}")),
    }
}

fn loadApi() -> std::result::Result<Api, String> {
    let lib = unsafe { Library::load_with_flags("nvEncodeAPI64.dll", LOAD_LIBRARY_SEARCH_SYSTEM32) }.map_err(|e| format!("cannot load nvEncodeAPI64.dll (NVIDIA driver missing?): {e}"))?;
    let getMax: PNVENCODEAPIGETMAXSUPPORTEDVERSION = unsafe { lib.get::<PNVENCODEAPIGETMAXSUPPORTEDVERSION>(b"NvEncodeAPIGetMaxSupportedVersion\0").map(|s| *s) }.map_err(|e| format!("NvEncodeAPIGetMaxSupportedVersion: {e}"))?;
    let create: PNVENCODEAPICREATEINSTANCE = unsafe { lib.get::<PNVENCODEAPICREATEINSTANCE>(b"NvEncodeAPICreateInstance\0").map(|s| *s) }.map_err(|e| format!("NvEncodeAPICreateInstance: {e}"))?;
    let mut maxVersion = 0u32;
    let status = unsafe { getMax(&mut maxVersion) };
    if status != NV_ENC_SUCCESS {
        return Err(format!("NvEncodeAPIGetMaxSupportedVersion failed: {}", statusName(status)));
    }
    let required = (NVENCAPI_MAJOR_VERSION << 4) | NVENCAPI_MINOR_VERSION;
    if maxVersion < required {
        return Err(format!("driver supports NVENC API {}.{}, Lance needs {}.{} (update the NVIDIA driver to 610 or newer)", maxVersion >> 4, maxVersion & 0xF, NVENCAPI_MAJOR_VERSION, NVENCAPI_MINOR_VERSION));
    }
    let mut fns: NV_ENCODE_API_FUNCTION_LIST = unsafe { zeroed() };
    fns.version = NV_ENCODE_API_FUNCTION_LIST_VER;
    let status = unsafe { create(&mut fns) };
    if status != NV_ENC_SUCCESS {
        return Err(format!("NvEncodeAPICreateInstance failed: {}", statusName(status)));
    }
    let required = [
        fns.nvEncOpenEncodeSessionEx.is_some(),
        fns.nvEncGetEncodeGUIDCount.is_some(),
        fns.nvEncGetEncodeGUIDs.is_some(),
        fns.nvEncGetInputFormatCount.is_some(),
        fns.nvEncGetInputFormats.is_some(),
        fns.nvEncGetEncodeCaps.is_some(),
        fns.nvEncGetEncodePresetConfigEx.is_some(),
        fns.nvEncInitializeEncoder.is_some(),
        fns.nvEncCreateBitstreamBuffer.is_some(),
        fns.nvEncDestroyBitstreamBuffer.is_some(),
        fns.nvEncEncodePicture.is_some(),
        fns.nvEncLockBitstream.is_some(),
        fns.nvEncUnlockBitstream.is_some(),
        fns.nvEncGetSequenceParams.is_some(),
        fns.nvEncMapInputResource.is_some(),
        fns.nvEncUnmapInputResource.is_some(),
        fns.nvEncDestroyEncoder.is_some(),
        fns.nvEncRegisterResource.is_some(),
        fns.nvEncUnregisterResource.is_some(),
        fns.nvEncGetLastErrorString.is_some(),
    ];
    if required.iter().any(|ok| !ok) {
        return Err("NVENC function list is incomplete".into());
    }
    Ok(Api { fns, maxVersion, _lib: lib })
}

fn statusName(s: NVENCSTATUS) -> &'static str {
    match s {
        NV_ENC_SUCCESS => "NV_ENC_SUCCESS",
        NV_ENC_ERR_NO_ENCODE_DEVICE => "NV_ENC_ERR_NO_ENCODE_DEVICE",
        NV_ENC_ERR_UNSUPPORTED_DEVICE => "NV_ENC_ERR_UNSUPPORTED_DEVICE",
        NV_ENC_ERR_INVALID_ENCODERDEVICE => "NV_ENC_ERR_INVALID_ENCODERDEVICE",
        NV_ENC_ERR_INVALID_DEVICE => "NV_ENC_ERR_INVALID_DEVICE",
        NV_ENC_ERR_DEVICE_NOT_EXIST => "NV_ENC_ERR_DEVICE_NOT_EXIST",
        NV_ENC_ERR_INVALID_PTR => "NV_ENC_ERR_INVALID_PTR",
        NV_ENC_ERR_INVALID_EVENT => "NV_ENC_ERR_INVALID_EVENT",
        NV_ENC_ERR_INVALID_PARAM => "NV_ENC_ERR_INVALID_PARAM",
        NV_ENC_ERR_INVALID_CALL => "NV_ENC_ERR_INVALID_CALL",
        NV_ENC_ERR_OUT_OF_MEMORY => "NV_ENC_ERR_OUT_OF_MEMORY",
        NV_ENC_ERR_ENCODER_NOT_INITIALIZED => "NV_ENC_ERR_ENCODER_NOT_INITIALIZED",
        NV_ENC_ERR_UNSUPPORTED_PARAM => "NV_ENC_ERR_UNSUPPORTED_PARAM",
        NV_ENC_ERR_LOCK_BUSY => "NV_ENC_ERR_LOCK_BUSY",
        NV_ENC_ERR_NOT_ENOUGH_BUFFER => "NV_ENC_ERR_NOT_ENOUGH_BUFFER",
        NV_ENC_ERR_INVALID_VERSION => "NV_ENC_ERR_INVALID_VERSION",
        NV_ENC_ERR_MAP_FAILED => "NV_ENC_ERR_MAP_FAILED",
        NV_ENC_ERR_NEED_MORE_INPUT => "NV_ENC_ERR_NEED_MORE_INPUT",
        NV_ENC_ERR_ENCODER_BUSY => "NV_ENC_ERR_ENCODER_BUSY",
        NV_ENC_ERR_EVENT_NOT_REGISTERD => "NV_ENC_ERR_EVENT_NOT_REGISTERD",
        NV_ENC_ERR_GENERIC => "NV_ENC_ERR_GENERIC",
        NV_ENC_ERR_INCOMPATIBLE_CLIENT_KEY => "NV_ENC_ERR_INCOMPATIBLE_CLIENT_KEY",
        NV_ENC_ERR_UNIMPLEMENTED => "NV_ENC_ERR_UNIMPLEMENTED",
        NV_ENC_ERR_RESOURCE_REGISTER_FAILED => "NV_ENC_ERR_RESOURCE_REGISTER_FAILED",
        NV_ENC_ERR_RESOURCE_NOT_REGISTERED => "NV_ENC_ERR_RESOURCE_NOT_REGISTERED",
        NV_ENC_ERR_RESOURCE_NOT_MAPPED => "NV_ENC_ERR_RESOURCE_NOT_MAPPED",
        NV_ENC_ERR_NEED_MORE_OUTPUT => "NV_ENC_ERR_NEED_MORE_OUTPUT",
        _ => "NV_ENC_ERR_UNKNOWN",
    }
}

struct Session { api: &'static Api, encoder: *mut c_void }

impl Session {
    fn open(device: &ID3D11Device) -> Result<Self> {
        let api = api()?;
        let mut params: NV_ENC_OPEN_ENCODE_SESSION_EX_PARAMS = unsafe { zeroed() };
        params.version = NV_ENC_OPEN_ENCODE_SESSION_EX_PARAMS_VER;
        params.deviceType = NV_ENC_DEVICE_TYPE_DIRECTX;
        params.device = device.as_raw();
        params.apiVersion = NVENCAPI_VERSION;
        let mut encoder = null_mut();
        let status = nv!(api, nvEncOpenEncodeSessionEx, &mut params, &mut encoder);
        if status != NV_ENC_SUCCESS {
            if !encoder.is_null() {
                nv!(api, nvEncDestroyEncoder, encoder);
            }
            bail!("nvEncOpenEncodeSessionEx failed: {} (is the D3D11 device on an NVIDIA GPU?)", statusName(status));
        }
        Ok(Self { api, encoder })
    }

    fn check(&self, status: NVENCSTATUS, what: &str) -> Result<()> {
        if status == NV_ENC_SUCCESS {
            return Ok(());
        }
        let detail = unsafe {
            let p = (self.api.fns.nvEncGetLastErrorString.unwrap_unchecked())(self.encoder);
            if p.is_null() { String::new() } else { CStr::from_ptr(p).to_string_lossy().into_owned() }
        };
        if detail.is_empty() { bail!("{what} failed: {}", statusName(status)) } else { bail!("{what} failed: {} ({detail})", statusName(status)) }
    }

    fn encodeGuids(&self) -> Result<Vec<GUID>> {
        let mut count = 0u32;
        self.check(nv!(self.api, nvEncGetEncodeGUIDCount, self.encoder, &mut count), "nvEncGetEncodeGUIDCount")?;
        let mut guids: Vec<GUID> = vec![unsafe { zeroed() }; count as usize];
        let mut got = 0u32;
        self.check(nv!(self.api, nvEncGetEncodeGUIDs, self.encoder, guids.as_mut_ptr(), count, &mut got), "nvEncGetEncodeGUIDs")?;
        guids.truncate(got as usize);
        Ok(guids)
    }

    fn inputFormats(&self, codec: GUID) -> Result<Vec<NV_ENC_BUFFER_FORMAT>> {
        let mut count = 0u32;
        self.check(nv!(self.api, nvEncGetInputFormatCount, self.encoder, codec, &mut count), "nvEncGetInputFormatCount")?;
        let mut formats: Vec<NV_ENC_BUFFER_FORMAT> = vec![0; count as usize];
        let mut got = 0u32;
        self.check(nv!(self.api, nvEncGetInputFormats, self.encoder, codec, formats.as_mut_ptr(), count, &mut got), "nvEncGetInputFormats")?;
        formats.truncate(got as usize);
        Ok(formats)
    }

    fn caps(&self, codec: GUID, cap: NV_ENC_CAPS) -> i32 {
        let mut params: NV_ENC_CAPS_PARAM = unsafe { zeroed() };
        params.version = NV_ENC_CAPS_PARAM_VER;
        params.capsToQuery = cap;
        let mut value = 0i32;
        let status = nv!(self.api, nvEncGetEncodeCaps, self.encoder, codec, &mut params, &mut value);
        if status == NV_ENC_SUCCESS { value } else { 0 }
    }

    fn supports(&self, codec: GUID) -> Result<bool> {
        if !self.encodeGuids()?.iter().any(|g| guidEq(g, &codec)) {
            return Ok(false);
        }
        Ok(self.inputFormats(codec)?.contains(&NV_ENC_BUFFER_FORMAT_NV12))
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if !self.encoder.is_null() {
            nv!(self.api, nvEncDestroyEncoder, self.encoder);
        }
    }
}

fn guidEq(a: &GUID, b: &GUID) -> bool {
    a.Data1 == b.Data1 && a.Data2 == b.Data2 && a.Data3 == b.Data3 && a.Data4 == b.Data4
}

fn codecGuid(codec: VideoCodec) -> GUID {
    match codec {
        VideoCodec::H264 => NV_ENC_CODEC_H264_GUID,
        VideoCodec::Hevc => NV_ENC_CODEC_HEVC_GUID,
        VideoCodec::Av1 => NV_ENC_CODEC_AV1_GUID,
    }
}

fn codecName(codec: VideoCodec) -> &'static str {
    match codec {
        VideoCodec::H264 => "H.264",
        VideoCodec::Hevc => "HEVC",
        VideoCodec::Av1 => "AV1",
    }
}

fn presetGuid(preset: u8) -> GUID {
    match preset.clamp(1, 7) {
        1 => NV_ENC_PRESET_P1_GUID,
        2 => NV_ENC_PRESET_P2_GUID,
        3 => NV_ENC_PRESET_P3_GUID,
        4 => NV_ENC_PRESET_P4_GUID,
        5 => NV_ENC_PRESET_P5_GUID,
        6 => NV_ENC_PRESET_P6_GUID,
        _ => NV_ENC_PRESET_P7_GUID,
    }
}

pub fn qualityToCodecScale(codec: VideoCodec, quality: u8, constQp: bool) -> u32 {
    let q = quality.clamp(1, 51) as u32;
    match (codec, constQp) {
        (VideoCodec::Av1, true) => ((q * 255 + 25) / 51).clamp(1, 255),
        (VideoCodec::Av1, false) => ((q * 63 + 25) / 51).clamp(1, 63),
        _ => q,
    }
}

fn applyRateControl(rc: &mut NV_ENC_RC_PARAMS, codec: VideoCodec, settings: &RateControl) {
    let kbps = |v: u32| v.saturating_mul(1000);
    rc.set_enableLookahead(0);
    rc.lookaheadDepth = 0;
    match settings.mode {
        RateControlMode::Vbr => {
            let avg = kbps(settings.bitrateKbps.max(100));
            let max = kbps(settings.maxBitrateKbps.max(settings.bitrateKbps).max(100));
            rc.rateControlMode = NV_ENC_PARAMS_RC_VBR;
            rc.averageBitRate = avg;
            rc.maxBitRate = max;
            rc.vbvBufferSize = max;
            rc.vbvInitialDelay = max / 10 * 9;
            rc.targetQuality = 0;
            rc.targetQualityLSB = 0;
        }
        RateControlMode::Cqp => {
            let qp = qualityToCodecScale(codec, settings.quality, true);
            rc.rateControlMode = NV_ENC_PARAMS_RC_CONSTQP;
            rc.constQP = NV_ENC_QP { qpInterP: qp, qpInterB: qp, qpIntra: qp };
            rc.averageBitRate = 0;
            rc.maxBitRate = 0;
            rc.vbvBufferSize = 0;
            rc.vbvInitialDelay = 0;
            rc.multiPass = NV_ENC_MULTI_PASS_DISABLED;
        }
        RateControlMode::ConstQuality => {
            let max = if settings.maxBitrateKbps > 0 { kbps(settings.maxBitrateKbps) } else { 0 };
            rc.rateControlMode = NV_ENC_PARAMS_RC_VBR;
            rc.averageBitRate = 0;
            rc.maxBitRate = max;
            rc.vbvBufferSize = max;
            rc.vbvInitialDelay = max / 10 * 9;
            rc.targetQuality = qualityToCodecScale(codec, settings.quality, false) as u8;
            rc.targetQualityLSB = 0;
        }
    }
}

fn setVui(vui: &mut NV_ENC_CONFIG_H264_VUI_PARAMETERS) {
    vui.videoSignalTypePresentFlag = 1;
    vui.videoFormat = NV_ENC_VUI_VIDEO_FORMAT_UNSPECIFIED;
    vui.videoFullRangeFlag = 0;
    vui.colourDescriptionPresentFlag = 1;
    vui.colourPrimaries = NV_ENC_VUI_COLOR_PRIMARIES_BT709;
    vui.transferCharacteristics = NV_ENC_VUI_TRANSFER_CHARACTERISTIC_BT709;
    vui.colourMatrix = NV_ENC_VUI_MATRIX_COEFFS_BT709;
}

fn describeRateControl(codec: VideoCodec, rc: &RateControl) -> String {
    match rc.mode {
        RateControlMode::Vbr => format!("VBR {}/{} kbps", rc.bitrateKbps, rc.maxBitrateKbps.max(rc.bitrateKbps)),
        RateControlMode::Cqp => format!("CQP {}", qualityToCodecScale(codec, rc.quality, true)),
        RateControlMode::ConstQuality => format!("CQ {} max {} kbps", qualityToCodecScale(codec, rc.quality, false), rc.maxBitrateKbps),
    }
}

struct Registration { key: usize, texture: ID3D11Texture2D, registered: *mut c_void, mapped: *mut c_void, mapCount: u32, lastUse: u64 }

struct Pending { bitstream: *mut c_void, key: usize, ptsHns: i64 }

pub struct NvencEncoder {
    session: Session,
    settings: EncoderSettings,
    bitstreams: Vec<*mut c_void>,
    nextBitstream: usize,
    registrations: Vec<Registration>,
    pending: Option<Pending>,
    frameIndex: u64,
    name: String,
    _device: ID3D11Device,
}

unsafe impl Send for NvencEncoder {}

impl NvencEncoder {
    pub fn isAvailable() -> bool {
        match api() {
            Ok(_) => true,
            Err(e) => {
                log::info!("NVENC unavailable: {e:#}");
                false
            }
        }
    }

    pub fn maxSupportedApiVersion() -> Option<(u32, u32)> {
        api().ok().map(|a| (a.maxVersion >> 4, a.maxVersion & 0xF))
    }

    pub fn supportedCodecs(device: &ID3D11Device) -> Result<Vec<VideoCodec>> {
        let session = Session::open(device)?;
        let mut out = Vec::new();
        for codec in [VideoCodec::H264, VideoCodec::Hevc, VideoCodec::Av1] {
            if session.supports(codecGuid(codec))? {
                out.push(codec);
            }
        }
        Ok(out)
    }

    pub fn new(device: &ID3D11Device, settings: &EncoderSettings) -> Result<Self> {
        if settings.width == 0 || settings.height == 0 || !settings.width.is_multiple_of(2) || !settings.height.is_multiple_of(2) {
            bail!("invalid encoder size {}x{} (must be non-zero and even)", settings.width, settings.height);
        }
        if settings.fpsNum == 0 || settings.fpsDen == 0 {
            bail!("invalid frame rate {}/{}", settings.fpsNum, settings.fpsDen);
        }
        let session = Session::open(device)?;
        let codec = codecGuid(settings.codec);
        if !session.supports(codec)? {
            bail!("this GPU's NVENC does not support {} with NV12 input", codecName(settings.codec));
        }
        let maxW = session.caps(codec, NV_ENC_CAPS_WIDTH_MAX);
        let maxH = session.caps(codec, NV_ENC_CAPS_HEIGHT_MAX);
        if maxW > 0 && maxH > 0 && (settings.width > maxW as u32 || settings.height > maxH as u32) {
            bail!("{} encoder max size is {maxW}x{maxH}, requested {}x{}", codecName(settings.codec), settings.width, settings.height);
        }
        let minW = session.caps(codec, NV_ENC_CAPS_WIDTH_MIN);
        let minH = session.caps(codec, NV_ENC_CAPS_HEIGHT_MIN);
        if settings.width < minW as u32 || settings.height < minH as u32 {
            bail!("{} encoder min size is {minW}x{minH}, requested {}x{}", codecName(settings.codec), settings.width, settings.height);
        }
        let preset = presetGuid(settings.preset);
        let gop = settings.gopFrames.max(1);

        let mut presetConfig: NV_ENC_PRESET_CONFIG = unsafe { zeroed() };
        presetConfig.version = NV_ENC_PRESET_CONFIG_VER;
        presetConfig.presetCfg.version = NV_ENC_CONFIG_VER;
        session.check(nv!(session.api, nvEncGetEncodePresetConfigEx, session.encoder, codec, preset, NV_ENC_TUNING_INFO_HIGH_QUALITY, &mut presetConfig), "nvEncGetEncodePresetConfigEx")?;
        let mut config = presetConfig.presetCfg;
        config.version = NV_ENC_CONFIG_VER;
        config.gopLength = gop;
        config.frameIntervalP = 1;
        applyRateControl(&mut config.rcParams, settings.codec, &settings.rateControl);
        unsafe {
            match settings.codec {
                VideoCodec::H264 => {
                    config.profileGUID = NV_ENC_H264_PROFILE_HIGH_GUID;
                    let h = &mut config.encodeCodecConfig.h264Config;
                    h.idrPeriod = gop;
                    h.set_repeatSPSPPS(1);
                    h.set_disableSPSPPS(0);
                    h.set_outputAUD(0);
                    h.chromaFormatIDC = 1;
                    h.tfLevel = NV_ENC_TEMPORAL_FILTER_LEVEL_0;
                    setVui(&mut h.h264VUIParameters);
                }
                VideoCodec::Hevc => {
                    config.profileGUID = NV_ENC_HEVC_PROFILE_MAIN_GUID;
                    let h = &mut config.encodeCodecConfig.hevcConfig;
                    h.idrPeriod = gop;
                    h.set_repeatSPSPPS(1);
                    h.set_disableSPSPPS(0);
                    h.set_outputAUD(0);
                    h.set_chromaFormatIDC(1);
                    h.inputBitDepth = NV_ENC_BIT_DEPTH_8;
                    h.outputBitDepth = NV_ENC_BIT_DEPTH_8;
                    h.tfLevel = NV_ENC_TEMPORAL_FILTER_LEVEL_0;
                    setVui(&mut h.hevcVUIParameters);
                }
                VideoCodec::Av1 => {
                    config.profileGUID = NV_ENC_AV1_PROFILE_MAIN_GUID;
                    let a = &mut config.encodeCodecConfig.av1Config;
                    a.idrPeriod = gop;
                    a.set_repeatSeqHdr(1);
                    a.set_disableSeqHdr(0);
                    a.set_outputAnnexBFormat(0);
                    a.set_chromaFormatIDC(1);
                    a.inputBitDepth = NV_ENC_BIT_DEPTH_8;
                    a.outputBitDepth = NV_ENC_BIT_DEPTH_8;
                    a.tfLevel = NV_ENC_TEMPORAL_FILTER_LEVEL_0;
                    a.colorPrimaries = NV_ENC_VUI_COLOR_PRIMARIES_BT709;
                    a.transferCharacteristics = NV_ENC_VUI_TRANSFER_CHARACTERISTIC_BT709;
                    a.matrixCoefficients = NV_ENC_VUI_MATRIX_COEFFS_BT709;
                    a.colorRange = 0;
                }
            }
        }

        let mut init: NV_ENC_INITIALIZE_PARAMS = unsafe { zeroed() };
        init.version = NV_ENC_INITIALIZE_PARAMS_VER;
        init.encodeGUID = codec;
        init.presetGUID = preset;
        init.encodeWidth = settings.width;
        init.encodeHeight = settings.height;
        init.darWidth = settings.width;
        init.darHeight = settings.height;
        init.frameRateNum = settings.fpsNum;
        init.frameRateDen = settings.fpsDen;
        init.enableEncodeAsync = 0;
        init.enablePTD = 1;
        init.encodeConfig = &mut config;
        init.maxEncodeWidth = settings.width;
        init.maxEncodeHeight = settings.height;
        init.tuningInfo = NV_ENC_TUNING_INFO_HIGH_QUALITY;
        init.bufferFormat = NV_ENC_BUFFER_FORMAT_NV12;
        session.check(nv!(session.api, nvEncInitializeEncoder, session.encoder, &mut init), "nvEncInitializeEncoder")?;

        let name = format!("NVENC {} P{} {}", codecName(settings.codec), settings.preset.clamp(1, 7), describeRateControl(settings.codec, &settings.rateControl));
        let mut encoder = Self { session, settings: settings.clone(), bitstreams: Vec::with_capacity(bitstreamRing), nextBitstream: 0, registrations: Vec::with_capacity(maxRegistrations), pending: None, frameIndex: 0, name, _device: device.clone() };
        for _ in 0..bitstreamRing {
            let mut create: NV_ENC_CREATE_BITSTREAM_BUFFER = unsafe { zeroed() };
            create.version = NV_ENC_CREATE_BITSTREAM_BUFFER_VER;
            encoder.session.check(nv!(encoder.session.api, nvEncCreateBitstreamBuffer, encoder.session.encoder, &mut create), "nvEncCreateBitstreamBuffer")?;
            encoder.bitstreams.push(create.bitstreamBuffer);
        }
        log::info!("{} {}x{} @ {}/{} gop {} ready", encoder.name, settings.width, settings.height, settings.fpsNum, settings.fpsDen, gop);
        Ok(encoder)
    }

    pub fn encode(&mut self, nv12: &ID3D11Texture2D, ptsHns: i64, forceIdr: bool) -> Result<Vec<EncodedPacket>> {
        let key = nv12.as_raw() as usize;
        let mapped = self.acquire(nv12, key)?;
        let bitstream = self.bitstreams[self.nextBitstream];
        let mut pic: NV_ENC_PIC_PARAMS = unsafe { zeroed() };
        pic.version = NV_ENC_PIC_PARAMS_VER;
        pic.inputWidth = self.settings.width;
        pic.inputHeight = self.settings.height;
        pic.inputPitch = self.settings.width;
        pic.encodePicFlags = if forceIdr { (NV_ENC_PIC_FLAG_FORCEIDR | NV_ENC_PIC_FLAG_OUTPUT_SPSPPS) as u32 } else { 0 };
        pic.frameIdx = self.frameIndex as u32;
        pic.inputTimeStamp = self.frameIndex;
        pic.inputBuffer = mapped;
        pic.outputBitstream = bitstream;
        pic.bufferFmt = NV_ENC_BUFFER_FORMAT_NV12;
        pic.pictureStruct = NV_ENC_PIC_STRUCT_FRAME;
        let status = nv!(self.session.api, nvEncEncodePicture, self.session.encoder, &mut pic);
        if status != NV_ENC_SUCCESS && status != NV_ENC_ERR_NEED_MORE_INPUT {
            self.release(key);
            self.session.check(status, "nvEncEncodePicture")?;
        }
        self.nextBitstream = (self.nextBitstream + 1) % bitstreamRing;
        self.frameIndex += 1;
        let previous = self.pending.replace(Pending { bitstream, key, ptsHns });
        match previous {
            Some(p) => Ok(vec![self.retrieve(p)?]),
            None => Ok(Vec::new()),
        }
    }

    pub fn flush(&mut self) -> Result<Vec<EncodedPacket>> {
        match self.pending.take() {
            Some(p) => Ok(vec![self.retrieve(p)?]),
            None => Ok(Vec::new()),
        }
    }

    pub fn sequenceHeader(&self) -> Result<Vec<u8>> {
        let mut buffer = vec![0u8; seqHeaderCapacity];
        let mut size = 0u32;
        let mut payload: NV_ENC_SEQUENCE_PARAM_PAYLOAD = unsafe { zeroed() };
        payload.version = NV_ENC_SEQUENCE_PARAM_PAYLOAD_VER;
        payload.inBufferSize = seqHeaderCapacity as u32;
        payload.spsppsBuffer = buffer.as_mut_ptr() as *mut c_void;
        payload.outSPSPPSPayloadSize = &mut size;
        self.session.check(nv!(self.session.api, nvEncGetSequenceParams, self.session.encoder, &mut payload), "nvEncGetSequenceParams")?;
        buffer.truncate((size as usize).min(seqHeaderCapacity));
        Ok(buffer)
    }

    pub fn name(&self) -> String {
        self.name.clone()
    }

    pub fn settings(&self) -> &EncoderSettings {
        &self.settings
    }

    fn acquire(&mut self, texture: &ID3D11Texture2D, key: usize) -> Result<*mut c_void> {
        let index = match self.registrations.iter().position(|r| r.key == key) {
            Some(i) => i,
            None => self.register(texture, key)?,
        };
        let frameIndex = self.frameIndex;
        let session = &self.session;
        let r = &mut self.registrations[index];
        r.lastUse = frameIndex;
        if r.mapCount == 0 {
            let mut map: NV_ENC_MAP_INPUT_RESOURCE = unsafe { zeroed() };
            map.version = NV_ENC_MAP_INPUT_RESOURCE_VER;
            map.registeredResource = r.registered;
            session.check(nv!(session.api, nvEncMapInputResource, session.encoder, &mut map), "nvEncMapInputResource")?;
            r.mapped = map.mappedResource;
        }
        r.mapCount += 1;
        Ok(r.mapped)
    }

    fn release(&mut self, key: usize) {
        let session = &self.session;
        if let Some(r) = self.registrations.iter_mut().find(|r| r.key == key && r.mapCount > 0) {
            r.mapCount -= 1;
            if r.mapCount == 0 {
                let status = nv!(session.api, nvEncUnmapInputResource, session.encoder, r.mapped);
                if status != NV_ENC_SUCCESS {
                    log::warn!("nvEncUnmapInputResource failed: {}", statusName(status));
                }
                r.mapped = null_mut();
            }
        }
    }

    fn register(&mut self, texture: &ID3D11Texture2D, key: usize) -> Result<usize> {
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        unsafe { texture.GetDesc(&mut desc) };
        if desc.Format != DXGI_FORMAT_NV12 {
            bail!("input texture format is {:?}, expected NV12", desc.Format);
        }
        if desc.Width != self.settings.width || desc.Height != self.settings.height {
            bail!("input texture is {}x{}, encoder expects {}x{}", desc.Width, desc.Height, self.settings.width, self.settings.height);
        }
        if self.registrations.len() >= maxRegistrations {
            self.evictOne();
        }
        let mut reg: NV_ENC_REGISTER_RESOURCE = unsafe { zeroed() };
        reg.version = NV_ENC_REGISTER_RESOURCE_VER;
        reg.resourceType = NV_ENC_INPUT_RESOURCE_TYPE_DIRECTX;
        reg.width = desc.Width;
        reg.height = desc.Height;
        reg.pitch = 0;
        reg.subResourceIndex = 0;
        reg.resourceToRegister = texture.as_raw();
        reg.bufferFormat = NV_ENC_BUFFER_FORMAT_NV12;
        reg.bufferUsage = NV_ENC_INPUT_IMAGE;
        self.session.check(nv!(self.session.api, nvEncRegisterResource, self.session.encoder, &mut reg), "nvEncRegisterResource")?;
        log::debug!("registered NV12 texture {key:#x} with NVENC");
        self.registrations.push(Registration { key, texture: texture.clone(), registered: reg.registeredResource, mapped: null_mut(), mapCount: 0, lastUse: self.frameIndex });
        Ok(self.registrations.len() - 1)
    }

    fn evictOne(&mut self) {
        let victim = self.registrations.iter().enumerate().filter(|(_, r)| r.mapCount == 0).min_by_key(|(_, r)| r.lastUse).map(|(i, _)| i);
        if let Some(i) = victim {
            let r = self.registrations.swap_remove(i);
            let status = nv!(self.session.api, nvEncUnregisterResource, self.session.encoder, r.registered);
            if status != NV_ENC_SUCCESS {
                log::warn!("nvEncUnregisterResource failed: {}", statusName(status));
            }
            drop(r.texture);
        }
    }

    fn retrieve(&mut self, p: Pending) -> Result<EncodedPacket> {
        let mut lock: NV_ENC_LOCK_BITSTREAM = unsafe { zeroed() };
        lock.version = NV_ENC_LOCK_BITSTREAM_VER;
        lock.outputBitstream = p.bitstream;
        let status = nv!(self.session.api, nvEncLockBitstream, self.session.encoder, &mut lock);
        if status != NV_ENC_SUCCESS {
            self.release(p.key);
            self.session.check(status, "nvEncLockBitstream")?;
        }
        let size = lock.bitstreamSizeInBytes as usize;
        let data = if size == 0 || lock.bitstreamBufferPtr.is_null() { Vec::new() } else { unsafe { std::slice::from_raw_parts(lock.bitstreamBufferPtr as *const u8, size) }.to_vec() };
        let keyframe = lock.pictureType == NV_ENC_PIC_TYPE_IDR;
        let status = nv!(self.session.api, nvEncUnlockBitstream, self.session.encoder, p.bitstream);
        self.release(p.key);
        self.session.check(status, "nvEncUnlockBitstream")?;
        Ok(EncodedPacket { data, ptsHns: p.ptsHns, keyframe })
    }
}

impl Drop for NvencEncoder {
    fn drop(&mut self) {
        let api = self.session.api;
        let enc = self.session.encoder;
        if let Some(p) = self.pending.take() {
            let mut lock: NV_ENC_LOCK_BITSTREAM = unsafe { zeroed() };
            lock.version = NV_ENC_LOCK_BITSTREAM_VER;
            lock.outputBitstream = p.bitstream;
            if nv!(api, nvEncLockBitstream, enc, &mut lock) == NV_ENC_SUCCESS {
                nv!(api, nvEncUnlockBitstream, enc, p.bitstream);
            }
            self.release(p.key);
        }
        let mut eos: NV_ENC_PIC_PARAMS = unsafe { zeroed() };
        eos.version = NV_ENC_PIC_PARAMS_VER;
        eos.encodePicFlags = NV_ENC_PIC_FLAG_EOS as u32;
        nv!(api, nvEncEncodePicture, enc, &mut eos);
        for r in self.registrations.drain(..) {
            if r.mapCount > 0 && !r.mapped.is_null() {
                nv!(api, nvEncUnmapInputResource, enc, r.mapped);
            }
            nv!(api, nvEncUnregisterResource, enc, r.registered);
        }
        for b in self.bitstreams.drain(..) {
            nv!(api, nvEncDestroyBitstreamBuffer, enc, b);
        }
    }
}
