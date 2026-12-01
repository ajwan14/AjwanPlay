use egui_directx11::Renderer as EguiDx11Renderer;
use windows::core::Interface;
use windows::Win32::Foundation::{HMODULE, HWND};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;

pub struct D3d11Context {
    pub device: ID3D11Device,
    pub context: ID3D11DeviceContext,
    pub swap_chain: IDXGISwapChain,
    pub rtv: Option<ID3D11RenderTargetView>,
    pub egui_renderer: EguiDx11Renderer,
    pub width: u32,
    pub height: u32,
}

impl D3d11Context {
    pub fn new(hwnd: HWND, width: u32, height: u32) -> Result<Self, String> {
        let sd = DXGI_SWAP_CHAIN_DESC {
            BufferDesc: DXGI_MODE_DESC {
                Width: width.max(1),
                Height: height.max(1),
                RefreshRate: DXGI_RATIONAL {
                    Numerator: 0,
                    Denominator: 1,
                },
                Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                ScanlineOrdering: DXGI_MODE_SCANLINE_ORDER_UNSPECIFIED,
                Scaling: DXGI_MODE_SCALING_UNSPECIFIED,
            },
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            OutputWindow: hwnd,
            Windowed: true.into(),
            SwapEffect: DXGI_SWAP_EFFECT_DISCARD,
            Flags: 0,
        };

        let mut device: Option<ID3D11Device> = None;
        let mut context: Option<ID3D11DeviceContext> = None;
        let mut swap_chain: Option<IDXGISwapChain> = None;

        unsafe {
            D3D11CreateDeviceAndSwapChain(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&sd),
                Some(&mut swap_chain),
                Some(&mut device),
                None,
                Some(&mut context),
            )
            .map_err(|e| format!("D3D11CreateDeviceAndSwapChain failed: {e}"))?;
        }

        let device = device.ok_or("No D3D11Device")?;
        let context = context.ok_or("No D3D11DeviceContext")?;
        let swap_chain = swap_chain.ok_or("No IDXGISwapChain")?;
        let rtv = create_rtv(&device, &swap_chain)?;
        let egui_renderer = EguiDx11Renderer::new(&device)
            .map_err(|e| format!("egui-directx11 Renderer::new failed: {e}"))?;

        Ok(Self {
            device,
            context,
            swap_chain,
            rtv: Some(rtv),
            egui_renderer,
            width: width.max(1),
            height: height.max(1),
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        if self.width == width && self.height == height {
            return;
        }
        unsafe {
            self.context.OMSetRenderTargets(None, None);
            self.rtv = None;
            let _ = self.swap_chain.ResizeBuffers(
                0,
                width,
                height,
                DXGI_FORMAT_UNKNOWN,
                DXGI_SWAP_CHAIN_FLAG(0),
            );
            if let Ok(new_rtv) = create_rtv(&self.device, &self.swap_chain) {
                self.rtv = Some(new_rtv);
                self.width = width;
                self.height = height;
            }
        }
    }

    pub fn render_egui(&mut self, egui_ctx: &egui::Context, full_output: egui::FullOutput) {
        let Some(ref rtv) = self.rtv else {
            return;
        };
        let (renderer_output, _, _) = egui_directx11::split_output(full_output);
        unsafe {
            let vp = D3D11_VIEWPORT {
                TopLeftX: 0.0,
                TopLeftY: 0.0,
                Width: self.width as f32,
                Height: self.height as f32,
                MinDepth: 0.0,
                MaxDepth: 1.0,
            };
            self.context.RSSetViewports(Some(&[vp]));
            self.context
                .OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
            let clear_color = [0.059_f32, 0.067, 0.090, 1.0]; // #0F1117
            self.context.ClearRenderTargetView(rtv, &clear_color);
        }
        let _ = self
            .egui_renderer
            .render(&self.context, rtv, egui_ctx, renderer_output);
        unsafe {
            let _ = self.swap_chain.Present(0, DXGI_PRESENT(0));
        }
    }
}

fn create_rtv(
    device: &ID3D11Device,
    swap_chain: &IDXGISwapChain,
) -> Result<ID3D11RenderTargetView, String> {
    unsafe {
        let back_buffer: ID3D11Texture2D = swap_chain
            .GetBuffer(0)
            .map_err(|e| format!("GetBuffer(0) failed: {e}"))?;
        let mut rtv: Option<ID3D11RenderTargetView> = None;
        device
            .CreateRenderTargetView(&back_buffer.cast::<ID3D11Resource>().unwrap(), None, Some(&mut rtv))
            .map_err(|e| format!("CreateRenderTargetView failed: {e}"))?;
        rtv.ok_or_else(|| "RTV is null".to_string())
    }
}
