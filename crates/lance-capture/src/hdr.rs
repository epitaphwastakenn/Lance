use anyhow::{Context, Result, bail};
use windows::Win32::Graphics::Direct3D::Fxc::{D3DCOMPILE_ENABLE_STRICTNESS, D3DCOMPILE_OPTIMIZATION_LEVEL3, D3DCompile};
use windows::Win32::Graphics::Direct3D::{D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST, ID3DBlob, ID3DInclude};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_CONSTANT_BUFFER, D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_BUFFER_DESC, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
    D3D11_VIEWPORT, ID3D11Buffer, ID3D11Device, ID3D11DeviceContext, ID3D11InputLayout, ID3D11PixelShader, ID3D11RenderTargetView,
    ID3D11ShaderResourceView, ID3D11Texture2D, ID3D11VertexShader,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::core::{Interface, PCSTR, s};

const shaderSource: &str = include_str!("hdr.hlsl");
const maxCachedViews: usize = 8;

pub(crate) struct HdrStage {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    vertexShader: ID3D11VertexShader,
    pixelShader: ID3D11PixelShader,
    constants: ID3D11Buffer,
    whiteScale: f32,
    target: Option<(ID3D11Texture2D, ID3D11RenderTargetView, u32, u32)>,
    views: Vec<(usize, ID3D11ShaderResourceView)>,
    copy: Option<ID3D11Texture2D>,
    copyFallback: bool,
}

fn compile(entry: PCSTR, target: PCSTR) -> Result<Vec<u8>> {
    let mut code: Option<ID3DBlob> = None;
    let mut errors: Option<ID3DBlob> = None;
    let flags = D3DCOMPILE_OPTIMIZATION_LEVEL3 | D3DCOMPILE_ENABLE_STRICTNESS;
    let result = unsafe { D3DCompile(shaderSource.as_ptr().cast(), shaderSource.len(), s!("lance-hdr"), None, None::<&ID3DInclude>, entry, target, flags, 0, &mut code, Some(&mut errors)) };
    if let Err(e) = result {
        let message = errors.map(|b| unsafe { String::from_utf8_lossy(std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize())).into_owned() }).unwrap_or_default();
        bail!("D3DCompile failed: {e} {message}");
    }
    let code = code.context("D3DCompile returned no code")?;
    Ok(unsafe { std::slice::from_raw_parts(code.GetBufferPointer() as *const u8, code.GetBufferSize()) }.to_vec())
}

impl HdrStage {
    pub fn new(device: &ID3D11Device, context: &ID3D11DeviceContext) -> Result<Self> {
        let vsCode = compile(s!("vsMain"), s!("vs_5_0"))?;
        let psCode = compile(s!("psMain"), s!("ps_5_0"))?;
        let mut vertexShader = None;
        let mut pixelShader = None;
        unsafe { device.CreateVertexShader(&vsCode, None, Some(&mut vertexShader)) }.context("CreateVertexShader")?;
        unsafe { device.CreatePixelShader(&psCode, None, Some(&mut pixelShader)) }.context("CreatePixelShader")?;
        let desc = D3D11_BUFFER_DESC { ByteWidth: 16, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() };
        let mut constants = None;
        unsafe { device.CreateBuffer(&desc, None, Some(&mut constants)) }.context("CreateBuffer")?;
        Ok(Self {
            device: device.clone(),
            context: context.clone(),
            vertexShader: vertexShader.context("vertex shader")?,
            pixelShader: pixelShader.context("pixel shader")?,
            constants: constants.context("constant buffer")?,
            whiteScale: f32::NAN,
            target: None,
            views: Vec::with_capacity(maxCachedViews),
            copy: None,
            copyFallback: false,
        })
    }

    fn createTexture(&self, width: u32, height: u32, format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT) -> Result<ID3D11Texture2D> {
        let desc = D3D11_TEXTURE2D_DESC {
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
        };
        let mut texture = None;
        unsafe { self.device.CreateTexture2D(&desc, None, Some(&mut texture)) }.context("CreateTexture2D")?;
        texture.context("CreateTexture2D returned no texture")
    }

    fn ensureTarget(&mut self, width: u32, height: u32) -> Result<(ID3D11Texture2D, ID3D11RenderTargetView)> {
        if let Some((texture, view, w, h)) = &self.target {
            if *w == width && *h == height {
                return Ok((texture.clone(), view.clone()));
            }
        }
        let texture = self.createTexture(width, height, DXGI_FORMAT_B8G8R8A8_UNORM)?;
        let mut view = None;
        unsafe { self.device.CreateRenderTargetView(&texture, None, Some(&mut view)) }.context("CreateRenderTargetView")?;
        let view = view.context("CreateRenderTargetView returned no view")?;
        self.target = Some((texture.clone(), view.clone(), width, height));
        Ok((texture, view))
    }

    fn viewFor(&mut self, texture: &ID3D11Texture2D) -> Result<ID3D11ShaderResourceView> {
        let key = texture.as_raw() as usize;
        if let Some((_, view)) = self.views.iter().find(|(k, _)| *k == key) {
            return Ok(view.clone());
        }
        let mut view = None;
        unsafe { self.device.CreateShaderResourceView(texture, None, Some(&mut view)) }.context("CreateShaderResourceView")?;
        let view = view.context("CreateShaderResourceView returned no view")?;
        if self.views.len() >= maxCachedViews {
            self.views.clear();
        }
        self.views.push((key, view.clone()));
        Ok(view)
    }

    fn sourceView(&mut self, source: &ID3D11Texture2D) -> Result<ID3D11ShaderResourceView> {
        if !self.copyFallback {
            match self.viewFor(source) {
                Ok(view) => return Ok(view),
                Err(e) => {
                    log::warn!("direct shader view on the HDR desktop texture failed ({e:#}); using an intermediate copy");
                    self.copyFallback = true;
                }
            }
        }
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        unsafe { source.GetDesc(&mut desc) };
        let reuse = self.copy.as_ref().is_some_and(|c| {
            let mut existing = D3D11_TEXTURE2D_DESC::default();
            unsafe { c.GetDesc(&mut existing) };
            existing.Width == desc.Width && existing.Height == desc.Height && existing.Format == desc.Format
        });
        if !reuse {
            self.copy = Some(self.createTexture(desc.Width, desc.Height, desc.Format)?);
        }
        let copy = self.copy.clone().context("copy texture")?;
        unsafe { self.context.CopyResource(&copy, source) };
        self.viewFor(&copy)
    }

    pub fn forgetSources(&mut self) {
        self.views.clear();
        self.copy = None;
    }

    pub fn convert(&mut self, source: &ID3D11Texture2D, width: u32, height: u32, whiteScale: f32) -> Result<ID3D11Texture2D> {
        let (target, targetView) = self.ensureTarget(width, height)?;
        let sourceView = self.sourceView(source)?;
        if whiteScale != self.whiteScale {
            let constants = [whiteScale, 0.0, 0.0, 0.0];
            unsafe { self.context.UpdateSubresource(&self.constants, 0, None, constants.as_ptr().cast(), 0, 0) };
            self.whiteScale = whiteScale;
        }
        let viewport = D3D11_VIEWPORT { TopLeftX: 0.0, TopLeftY: 0.0, Width: width as f32, Height: height as f32, MinDepth: 0.0, MaxDepth: 1.0 };
        unsafe {
            let context = &self.context;
            context.IASetInputLayout(None::<&ID3D11InputLayout>);
            context.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            context.VSSetShader(&self.vertexShader, None);
            context.PSSetShader(&self.pixelShader, None);
            context.PSSetShaderResources(0, Some(&[Some(sourceView)]));
            context.PSSetConstantBuffers(0, Some(&[Some(self.constants.clone())]));
            context.RSSetState(None);
            context.OMSetBlendState(None, None, u32::MAX);
            context.OMSetDepthStencilState(None, 0);
            context.RSSetViewports(Some(&[viewport]));
            context.OMSetRenderTargets(Some(&[Some(targetView)]), None);
            context.Draw(3, 0);
            context.OMSetRenderTargets(None, None);
            context.PSSetShaderResources(0, Some(&[None]));
        }
        Ok(target)
    }
}
