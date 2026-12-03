use std::mem::ManuallyDrop;

use anyhow::{Context, Result, bail};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_TEX2D_VPIV, D3D11_TEX2D_VPOV, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
    D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE, D3D11_VIDEO_PROCESSOR_CAPS, D3D11_VIDEO_PROCESSOR_CONTENT_DESC, D3D11_VIDEO_PROCESSOR_FEATURE_CAPS_ROTATION,
    D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_INPUT, D3D11_VIDEO_PROCESSOR_ROTATION, D3D11_VIDEO_PROCESSOR_ROTATION_90, D3D11_VIDEO_PROCESSOR_ROTATION_180,
    D3D11_VIDEO_PROCESSOR_ROTATION_270, D3D11_VIDEO_PROCESSOR_ROTATION_IDENTITY,
    D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_OUTPUT, D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC, D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC_0,
    D3D11_VIDEO_PROCESSOR_OUTPUT_RATE_NORMAL, D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC, D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC_0,
    D3D11_VIDEO_PROCESSOR_STREAM, D3D11_VIDEO_USAGE_OPTIMAL_SPEED, D3D11_VPIV_DIMENSION_TEXTURE2D, D3D11_VPOV_DIMENSION_TEXTURE2D, ID3D11Device,
    ID3D11DeviceContext, ID3D11RenderTargetView, ID3D11Texture2D, ID3D11VideoContext1, ID3D11VideoDevice, ID3D11VideoProcessor,
    ID3D11VideoProcessorEnumerator, ID3D11VideoProcessorEnumerator1, ID3D11VideoProcessorInputView, ID3D11VideoProcessorOutputView,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709, DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_NV12, DXGI_RATIONAL,
    DXGI_SAMPLE_DESC,
};
use windows::core::Interface;

use crate::hdr::HdrStage;
use crate::util::{Rotation, outputSizeFor};

pub(crate) const poolSize: usize = 6;
const maxCachedInputViews: usize = 8;

pub(crate) struct Converter {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    videoDevice: ID3D11VideoDevice,
    videoContext: ID3D11VideoContext1,
    enumerator: ID3D11VideoProcessorEnumerator,
    processor: ID3D11VideoProcessor,
    fps: u32,
    rotation: Rotation,
    targetHeight: u32,
    inputWidth: u32,
    inputHeight: u32,
    outputWidth: u32,
    outputHeight: u32,
    pool: Vec<ID3D11Texture2D>,
    outputViews: Vec<ID3D11VideoProcessorOutputView>,
    inputViews: Vec<(usize, ID3D11VideoProcessorInputView)>,
    copyTexture: Option<ID3D11Texture2D>,
    copyFallback: bool,
    black: Option<ID3D11Texture2D>,
    hdr: Option<HdrStage>,
}

fn rect(width: u32, height: u32) -> RECT {
    RECT { left: 0, top: 0, right: width as i32, bottom: height as i32 }
}

fn textureDesc(width: u32, height: u32, format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT) -> D3D11_TEXTURE2D_DESC {
    D3D11_TEXTURE2D_DESC {
        Width: width,
        Height: height,
        MipLevels: 1,
        ArraySize: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
        CPUAccessFlags: 0,
        MiscFlags: 0,
    }
}

fn createTexture(device: &ID3D11Device, desc: &D3D11_TEXTURE2D_DESC) -> Result<ID3D11Texture2D> {
    let mut texture = None;
    unsafe { device.CreateTexture2D(desc, None, Some(&mut texture)) }.context("CreateTexture2D")?;
    texture.context("CreateTexture2D returned no texture")
}

fn processorRotation(rotation: Rotation) -> D3D11_VIDEO_PROCESSOR_ROTATION {
    match rotation {
        Rotation::Identity => D3D11_VIDEO_PROCESSOR_ROTATION_IDENTITY,
        Rotation::Rotate90 => D3D11_VIDEO_PROCESSOR_ROTATION_90,
        Rotation::Rotate180 => D3D11_VIDEO_PROCESSOR_ROTATION_180,
        Rotation::Rotate270 => D3D11_VIDEO_PROCESSOR_ROTATION_270,
    }
}

fn canRotate(enumerator: &ID3D11VideoProcessorEnumerator) -> bool {
    let mut caps = D3D11_VIDEO_PROCESSOR_CAPS::default();
    unsafe { enumerator.GetVideoProcessorCaps(&mut caps) }.is_ok() && caps.FeatureCaps & D3D11_VIDEO_PROCESSOR_FEATURE_CAPS_ROTATION.0 as u32 != 0
}

fn createProcessor(videoDevice: &ID3D11VideoDevice, videoContext: &ID3D11VideoContext1, fps: u32, input: (u32, u32), output: (u32, u32), rotation: Rotation) -> Result<(ID3D11VideoProcessorEnumerator, ID3D11VideoProcessor)> {
    let rate = DXGI_RATIONAL { Numerator: fps, Denominator: 1 };
    let content = D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
        InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
        InputFrameRate: rate,
        InputWidth: input.0,
        InputHeight: input.1,
        OutputFrameRate: rate,
        OutputWidth: output.0,
        OutputHeight: output.1,
        Usage: D3D11_VIDEO_USAGE_OPTIMAL_SPEED,
    };
    let enumerator = unsafe { videoDevice.CreateVideoProcessorEnumerator(&content) }.context("CreateVideoProcessorEnumerator")?;
    let inputSupport = unsafe { enumerator.CheckVideoProcessorFormat(DXGI_FORMAT_B8G8R8A8_UNORM) }.unwrap_or(0);
    let outputSupport = unsafe { enumerator.CheckVideoProcessorFormat(DXGI_FORMAT_NV12) }.unwrap_or(0);
    if inputSupport & D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_INPUT.0 as u32 == 0 || outputSupport & D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_OUTPUT.0 as u32 == 0 {
        bail!("video processor cannot convert BGRA to NV12 on this adapter");
    }
    if let Ok(enumerator1) = enumerator.cast::<ID3D11VideoProcessorEnumerator1>() {
        let supported = unsafe { enumerator1.CheckVideoProcessorFormatConversion(DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709, DXGI_FORMAT_NV12, DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709) };
        if !supported.map(|b| b.as_bool()).unwrap_or(false) {
            log::warn!("video processor reports no BGRA sRGB -> NV12 BT.709 limited conversion support; continuing");
        }
    }
    if rotation != Rotation::Identity && !canRotate(&enumerator) {
        bail!("video processor cannot rotate the stream");
    }
    let processor = unsafe { videoDevice.CreateVideoProcessor(&enumerator, 0) }.context("CreateVideoProcessor")?;
    let source = rect(input.0, input.1);
    let target = rect(output.0, output.1);
    unsafe {
        videoContext.VideoProcessorSetStreamFrameFormat(&processor, 0, D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE);
        videoContext.VideoProcessorSetStreamOutputRate(&processor, 0, D3D11_VIDEO_PROCESSOR_OUTPUT_RATE_NORMAL, false, None);
        videoContext.VideoProcessorSetStreamAutoProcessingMode(&processor, 0, false);
        videoContext.VideoProcessorSetStreamSourceRect(&processor, 0, true, Some(&raw const source));
        videoContext.VideoProcessorSetStreamDestRect(&processor, 0, true, Some(&raw const target));
        videoContext.VideoProcessorSetOutputTargetRect(&processor, true, Some(&raw const target));
        videoContext.VideoProcessorSetStreamColorSpace1(&processor, 0, DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709);
        videoContext.VideoProcessorSetOutputColorSpace1(&processor, DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709);
        videoContext.VideoProcessorSetStreamRotation(&processor, 0, rotation != Rotation::Identity, processorRotation(rotation));
    }
    Ok((enumerator, processor))
}

type Processor = (ID3D11VideoProcessorEnumerator, ID3D11VideoProcessor, (u32, u32));

fn buildProcessor(videoDevice: &ID3D11VideoDevice, videoContext: &ID3D11VideoContext1, fps: u32, input: (u32, u32), rotation: Rotation, targetHeight: u32) -> Result<Processor> {
    let shown = rotation.apply(input);
    let output = outputSizeFor(shown.0, shown.1, targetHeight);
    match createProcessor(videoDevice, videoContext, fps, input, output, rotation) {
        Ok((enumerator, processor)) => Ok((enumerator, processor, output)),
        Err(e) if rotation != Rotation::Identity => {
            log::warn!("cannot rotate the {rotation:?} desktop in the video processor ({e:#}); recording it unrotated");
            let output = outputSizeFor(input.0, input.1, targetHeight);
            let (enumerator, processor) = createProcessor(videoDevice, videoContext, fps, input, output, Rotation::Identity)?;
            Ok((enumerator, processor, output))
        }
        Err(e) => Err(e),
    }
}

fn createOutputViews(videoDevice: &ID3D11VideoDevice, enumerator: &ID3D11VideoProcessorEnumerator, pool: &[ID3D11Texture2D]) -> Result<Vec<ID3D11VideoProcessorOutputView>> {
    let desc = D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC { ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D, Anonymous: D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_VPOV { MipSlice: 0 } } };
    let mut views = Vec::with_capacity(pool.len());
    for texture in pool {
        let mut view = None;
        unsafe { videoDevice.CreateVideoProcessorOutputView(texture, enumerator, &desc, Some(&mut view)) }.context("CreateVideoProcessorOutputView")?;
        views.push(view.context("CreateVideoProcessorOutputView returned no view")?);
    }
    Ok(views)
}

fn createPool(device: &ID3D11Device, width: u32, height: u32) -> Result<Vec<ID3D11Texture2D>> {
    let desc = textureDesc(width, height, DXGI_FORMAT_NV12);
    (0..poolSize).map(|_| createTexture(device, &desc)).collect()
}

impl Converter {
    pub fn new(device: &ID3D11Device, context: &ID3D11DeviceContext, fps: u32, input: (u32, u32), rotation: Rotation, targetHeight: u32) -> Result<Self> {
        let videoDevice: ID3D11VideoDevice = device.cast().context("ID3D11VideoDevice")?;
        let videoContext: ID3D11VideoContext1 = context.cast().context("ID3D11VideoContext1")?;
        let (enumerator, processor, output) = buildProcessor(&videoDevice, &videoContext, fps, input, rotation, targetHeight)?;
        let pool = createPool(device, output.0, output.1)?;
        let outputViews = createOutputViews(&videoDevice, &enumerator, &pool)?;
        Ok(Self {
            device: device.clone(),
            context: context.clone(),
            videoDevice,
            videoContext,
            enumerator,
            processor,
            fps,
            rotation,
            targetHeight,
            inputWidth: input.0,
            inputHeight: input.1,
            outputWidth: output.0,
            outputHeight: output.1,
            pool,
            outputViews,
            inputViews: Vec::with_capacity(maxCachedInputViews),
            copyTexture: None,
            copyFallback: false,
            black: None,
            hdr: None,
        })
    }

    pub fn inputSize(&self) -> (u32, u32) {
        (self.inputWidth, self.inputHeight)
    }

    pub fn outputSize(&self) -> (u32, u32) {
        (self.outputWidth, self.outputHeight)
    }

    pub fn rotation(&self) -> Rotation {
        self.rotation
    }

    pub fn texture(&self, index: usize) -> ID3D11Texture2D {
        self.pool[index].clone()
    }

    pub fn configure(&mut self, input: (u32, u32), rotation: Rotation) -> Result<bool> {
        if input == self.inputSize() && rotation == self.rotation {
            return Ok(false);
        }
        let (enumerator, processor, output) = buildProcessor(&self.videoDevice, &self.videoContext, self.fps, input, rotation, self.targetHeight)?;
        let poolChanged = output != self.outputSize();
        let pool = if poolChanged { createPool(&self.device, output.0, output.1)? } else { self.pool.clone() };
        let outputViews = createOutputViews(&self.videoDevice, &enumerator, &pool)?;
        self.enumerator = enumerator;
        self.processor = processor;
        self.pool = pool;
        self.outputViews = outputViews;
        self.inputViews.clear();
        self.copyTexture = None;
        self.black = None;
        self.rotation = rotation;
        (self.inputWidth, self.inputHeight) = input;
        (self.outputWidth, self.outputHeight) = output;
        Ok(poolChanged)
    }

    fn createInputView(&self, texture: &ID3D11Texture2D) -> Result<ID3D11VideoProcessorInputView> {
        let desc = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC { FourCC: 0, ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D, Anonymous: D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_VPIV { MipSlice: 0, ArraySlice: 0 } } };
        let mut view = None;
        let mut td = D3D11_TEXTURE2D_DESC::default();
        unsafe { texture.GetDesc(&mut td) };
        unsafe { self.videoDevice.CreateVideoProcessorInputView(texture, &self.enumerator, &desc, Some(&mut view)) }.with_context(|| format!("CreateVideoProcessorInputView {}x{} fmt {} bind {:#x} misc {:#x} usage {} enum {}x{}", td.Width, td.Height, td.Format.0, td.BindFlags, td.MiscFlags, td.Usage.0, self.inputWidth, self.inputHeight))?;
        view.context("CreateVideoProcessorInputView returned no view")
    }

    fn inputViewIndex(&mut self, texture: &ID3D11Texture2D) -> Result<usize> {
        let key = texture.as_raw() as usize;
        if let Some(i) = self.inputViews.iter().position(|(k, _)| *k == key) {
            return Ok(i);
        }
        let view = self.createInputView(texture)?;
        if self.inputViews.len() >= maxCachedInputViews {
            self.inputViews.clear();
        }
        self.inputViews.push((key, view));
        Ok(self.inputViews.len() - 1)
    }

    fn copySource(&mut self, source: &ID3D11Texture2D) -> Result<ID3D11Texture2D> {
        if self.copyTexture.is_none() {
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            unsafe { source.GetDesc(&mut desc) };
            let copyDesc = textureDesc(desc.Width, desc.Height, desc.Format);
            self.copyTexture = Some(createTexture(&self.device, &copyDesc)?);
        }
        let copy = self.copyTexture.clone().context("copy texture")?;
        unsafe { self.context.CopyResource(&copy, source) };
        Ok(copy)
    }

    fn sourceViewIndex(&mut self, source: &ID3D11Texture2D) -> Result<usize> {
        if !self.copyFallback {
            match self.inputViewIndex(source) {
                Ok(i) => return Ok(i),
                Err(e) => {
                    log::warn!("direct video processor input view failed ({e:#}); using an intermediate BGRA copy");
                    self.copyFallback = true;
                }
            }
        }
        let copy = self.copySource(source)?;
        self.inputViewIndex(&copy)
    }

    fn bltView(&self, viewIndex: usize, index: usize) -> Result<()> {
        let view = &self.inputViews[viewIndex].1;
        let stream = D3D11_VIDEO_PROCESSOR_STREAM { Enable: true.into(), pInputSurface: ManuallyDrop::new(unsafe { std::mem::transmute_copy(view) }), ..Default::default() };
        unsafe { self.videoContext.VideoProcessorBlt(&self.processor, &self.outputViews[index], 0, std::slice::from_ref(&stream)) }.context("VideoProcessorBlt")
    }

    pub fn blt(&mut self, source: &ID3D11Texture2D, index: usize) -> Result<()> {
        let viewIndex = self.sourceViewIndex(source)?;
        self.bltView(viewIndex, index)
    }

    pub fn forgetSources(&mut self) {
        self.inputViews.clear();
        self.copyTexture = None;
        if let Some(stage) = self.hdr.as_mut() {
            stage.forgetSources();
        }
    }

    pub fn bltHdr(&mut self, source: &ID3D11Texture2D, whiteScale: f32, index: usize) -> Result<()> {
        if self.hdr.is_none() {
            self.hdr = Some(HdrStage::new(&self.device, &self.context)?);
        }
        let (width, height) = (self.inputWidth, self.inputHeight);
        let stage = self.hdr.as_mut().context("hdr stage")?;
        let converted = stage.convert(source, width, height, whiteScale)?;
        let viewIndex = self.inputViewIndex(&converted)?;
        self.bltView(viewIndex, index)
    }

    pub fn bltBlack(&mut self, index: usize) -> Result<()> {
        if self.black.is_none() {
            let texture = createTexture(&self.device, &textureDesc(self.inputWidth, self.inputHeight, DXGI_FORMAT_B8G8R8A8_UNORM))?;
            let mut target: Option<ID3D11RenderTargetView> = None;
            unsafe { self.device.CreateRenderTargetView(&texture, None, Some(&mut target)) }.context("CreateRenderTargetView")?;
            let target = target.context("CreateRenderTargetView returned no view")?;
            unsafe { self.context.ClearRenderTargetView(&target, &[0.0, 0.0, 0.0, 1.0]) };
            self.black = Some(texture);
        }
        let black = self.black.clone().context("black texture")?;
        let viewIndex = self.inputViewIndex(&black)?;
        self.bltView(viewIndex, index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Direct3D11::{D3D11_QUERY, D3D11_QUERY_DATA_TIMESTAMP_DISJOINT, D3D11_QUERY_DESC, D3D11_QUERY_TIMESTAMP, D3D11_QUERY_TIMESTAMP_DISJOINT, ID3D11Query};
    use windows::Win32::Graphics::Direct3D11::{D3D11_CPU_ACCESS_READ, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE, D3D11_SUBRESOURCE_DATA, D3D11_USAGE_STAGING};
    use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R16G16B16A16_FLOAT;

    fn query(device: &ID3D11Device, kind: D3D11_QUERY) -> ID3D11Query {
        let mut q = None;
        unsafe { device.CreateQuery(&D3D11_QUERY_DESC { Query: kind, MiscFlags: 0 }, Some(&mut q)) }.unwrap();
        q.unwrap()
    }

    fn gpuMicros(device: &ID3D11Device, context: &ID3D11DeviceContext, mut work: impl FnMut(usize)) -> (f64, f64) {
        let mut samples = Vec::new();
        for i in 0..240 {
            let disjoint = query(device, D3D11_QUERY_TIMESTAMP_DISJOINT);
            let start = query(device, D3D11_QUERY_TIMESTAMP);
            let end = query(device, D3D11_QUERY_TIMESTAMP);
            unsafe {
                context.Begin(&disjoint);
                context.End(&start);
            }
            work(i);
            unsafe {
                context.End(&end);
                context.End(&disjoint);
                context.Flush();
            }
            let mut d = D3D11_QUERY_DATA_TIMESTAMP_DISJOINT::default();
            let (mut t0, mut t1) = (0u64, 0u64);
            for _ in 0..200 {
                unsafe {
                    let _ = context.GetData(&disjoint, Some((&raw mut d).cast()), size_of::<D3D11_QUERY_DATA_TIMESTAMP_DISJOINT>() as u32, 0);
                }
                if d.Frequency > 0 {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            unsafe {
                let _ = context.GetData(&start, Some((&raw mut t0).cast()), 8, 0);
                let _ = context.GetData(&end, Some((&raw mut t1).cast()), 8, 0);
            }
            if i >= 10 && d.Frequency > 0 && !d.Disjoint.as_bool() && t1 > t0 {
                samples.push((t1 - t0) as f64 * 1e6 / d.Frequency as f64);
            }
            std::thread::sleep(std::time::Duration::from_millis(4));
        }
        samples.sort_by(|a, b| a.partial_cmp(b).unwrap());
        (samples[samples.len() / 2], samples[0])
    }

    fn markedSource(device: &ID3D11Device, width: u32, height: u32) -> ID3D11Texture2D {
        let mut pixels = vec![0u32; (width * height) as usize];
        for y in 0..height / 2 {
            for x in 0..width / 2 {
                pixels[(y * width + x) as usize] = 0xFFFF_FFFF;
            }
        }
        let data = D3D11_SUBRESOURCE_DATA { pSysMem: pixels.as_ptr().cast(), SysMemPitch: width * 4, SysMemSlicePitch: 0 };
        let mut texture = None;
        unsafe { device.CreateTexture2D(&textureDesc(width, height, DXGI_FORMAT_B8G8R8A8_UNORM), Some(&data), Some(&mut texture)) }.unwrap();
        texture.unwrap()
    }

    fn lumaPlane(device: &ID3D11Device, context: &ID3D11DeviceContext, texture: &ID3D11Texture2D) -> (u32, u32, Vec<u8>) {
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        unsafe { texture.GetDesc(&mut desc) };
        let staging = D3D11_TEXTURE2D_DESC { Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, ..desc };
        let mut copy = None;
        unsafe { device.CreateTexture2D(&staging, None, Some(&mut copy)) }.unwrap();
        let copy = copy.unwrap();
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        unsafe {
            context.CopyResource(&copy, texture);
            context.Map(&copy, 0, D3D11_MAP_READ, 0, Some(&mut mapped)).unwrap();
        }
        let mut luma = Vec::with_capacity((desc.Width * desc.Height) as usize);
        for y in 0..desc.Height {
            let row = unsafe { std::slice::from_raw_parts((mapped.pData as *const u8).add((y * mapped.RowPitch) as usize), desc.Width as usize) };
            luma.extend_from_slice(row);
        }
        unsafe { context.Unmap(&copy, 0) };
        (desc.Width, desc.Height, luma)
    }

    #[test]
    fn rotatesDuplicationSurfaces() {
        let entry = crate::monitors::findOutput("").unwrap();
        let (device, context) = crate::device::createDevice(&entry.adapter).unwrap();
        let source = markedSource(&device, 256, 128);
        let cases = [(Rotation::Identity, (256, 128), (0.25, 0.25)), (Rotation::Rotate90, (128, 256), (0.75, 0.25)), (Rotation::Rotate180, (256, 128), (0.75, 0.75)), (Rotation::Rotate270, (128, 256), (0.25, 0.75))];
        for (rotation, size, bright) in cases {
            let mut converter = Converter::new(&device, &context, 60, (256, 128), Rotation::Identity, 0).unwrap();
            converter.configure((256, 128), rotation).unwrap();
            assert_eq!(converter.outputSize(), size, "{rotation:?}");
            converter.blt(&source, 0).unwrap();
            let (width, height, luma) = lumaPlane(&device, &context, &converter.texture(0));
            assert_eq!((width, height), size);
            for (fx, fy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                let value = luma[((fy * height as f64) as u32 * width + (fx * width as f64) as u32) as usize];
                let expectBright = (fx, fy) == bright;
                assert!(if expectBright { value > 200 } else { value < 40 }, "{rotation:?}: luma {value} at ({fx}, {fy})");
            }
        }
    }

    #[test]
    #[ignore]
    fn gpuCostOfConversion() {
        let entry = crate::monitors::findOutput("").unwrap();
        let (device, context) = crate::device::createDevice(&entry.adapter).unwrap();
        let bgra = createTexture(&device, &textureDesc(2560, 1440, DXGI_FORMAT_B8G8R8A8_UNORM)).unwrap();
        let fp16 = createTexture(&device, &textureDesc(2560, 1440, DXGI_FORMAT_R16G16B16A16_FLOAT)).unwrap();
        for (label, height) in [("2560x1440", 1440), ("1920x1080", 1080)] {
            let mut converter = Converter::new(&device, &context, 60, (2560, 1440), Rotation::Identity, height).unwrap();
            let (median, min) = gpuMicros(&device, &context, |i| converter.blt(&bgra, i % poolSize).unwrap());
            println!("BGRA 2560x1440 -> NV12 {label}: GPU median {median:.1} us, min {min:.1} us");
            let (median, min) = gpuMicros(&device, &context, |i| converter.bltHdr(&fp16, 0.2, i % poolSize).unwrap());
            println!("FP16 2560x1440 -> SDR -> NV12 {label}: GPU median {median:.1} us, min {min:.1} us");
        }
    }
}
