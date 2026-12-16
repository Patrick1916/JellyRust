//! mpv-Video unter der Slint-Oberfläche (OpenGL-Underlay).
//!
//! Slint ruft vor jedem Bild `BeforeRendering` auf, nachdem der Hintergrund
//! gelöscht wurde. Dort zeichnet mpv das aktuelle Videobild in denselben
//! Framebuffer; anschließend zeichnet Slint die Bedienelemente darüber.

use std::cell::Cell;
use std::rc::Rc;

use glow::HasContext;
use jr_player::{Player, VideoRenderer};
use slint::ComponentHandle;

use crate::AppWindow;

struct Underlay {
    gl: glow::Context,
    renderer: VideoRenderer,
}

/// Von mpv veränderter OpenGL-Zustand, der für Slint wiederhergestellt wird.
struct SavedGlState {
    program: i32,
    vao: i32,
    array_buffer: i32,
    active_texture: i32,
    texture_2d: i32,
    viewport: [i32; 4],
    scissor_box: [i32; 4],
    blend: bool,
    scissor: bool,
    depth: bool,
    stencil: bool,
    cull: bool,
    blend_src_rgb: i32,
    blend_dst_rgb: i32,
    blend_src_alpha: i32,
    blend_dst_alpha: i32,
    unpack_alignment: i32,
}

impl SavedGlState {
    unsafe fn save(gl: &glow::Context) -> Self {
        unsafe {
            let mut viewport = [0; 4];
            gl.get_parameter_i32_slice(glow::VIEWPORT, &mut viewport);
            let mut scissor_box = [0; 4];
            gl.get_parameter_i32_slice(glow::SCISSOR_BOX, &mut scissor_box);
            Self {
                program: gl.get_parameter_i32(glow::CURRENT_PROGRAM),
                vao: gl.get_parameter_i32(glow::VERTEX_ARRAY_BINDING),
                array_buffer: gl.get_parameter_i32(glow::ARRAY_BUFFER_BINDING),
                active_texture: gl.get_parameter_i32(glow::ACTIVE_TEXTURE),
                texture_2d: gl.get_parameter_i32(glow::TEXTURE_BINDING_2D),
                viewport,
                scissor_box,
                blend: gl.is_enabled(glow::BLEND),
                scissor: gl.is_enabled(glow::SCISSOR_TEST),
                depth: gl.is_enabled(glow::DEPTH_TEST),
                stencil: gl.is_enabled(glow::STENCIL_TEST),
                cull: gl.is_enabled(glow::CULL_FACE),
                blend_src_rgb: gl.get_parameter_i32(glow::BLEND_SRC_RGB),
                blend_dst_rgb: gl.get_parameter_i32(glow::BLEND_DST_RGB),
                blend_src_alpha: gl.get_parameter_i32(glow::BLEND_SRC_ALPHA),
                blend_dst_alpha: gl.get_parameter_i32(glow::BLEND_DST_ALPHA),
                unpack_alignment: gl.get_parameter_i32(glow::UNPACK_ALIGNMENT),
            }
        }
    }

    unsafe fn restore(&self, gl: &glow::Context, fbo: i32) {
        let set = |cap, on: bool| unsafe { if on { gl.enable(cap) } else { gl.disable(cap) } };
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, native(fbo).map(glow::NativeFramebuffer));
            gl.use_program(native(self.program).map(glow::NativeProgram));
            gl.bind_vertex_array(native(self.vao).map(glow::NativeVertexArray));
            gl.bind_buffer(
                glow::ARRAY_BUFFER,
                native(self.array_buffer).map(glow::NativeBuffer),
            );
            gl.active_texture(self.active_texture as u32);
            gl.bind_texture(
                glow::TEXTURE_2D,
                native(self.texture_2d).map(glow::NativeTexture),
            );
            let [x, y, w, h] = self.viewport;
            gl.viewport(x, y, w, h);
            let [x, y, w, h] = self.scissor_box;
            gl.scissor(x, y, w, h);
            gl.blend_func_separate(
                self.blend_src_rgb as u32,
                self.blend_dst_rgb as u32,
                self.blend_src_alpha as u32,
                self.blend_dst_alpha as u32,
            );
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, self.unpack_alignment);
        }
        set(glow::BLEND, self.blend);
        set(glow::SCISSOR_TEST, self.scissor);
        set(glow::DEPTH_TEST, self.depth);
        set(glow::STENCIL_TEST, self.stencil);
        set(glow::CULL_FACE, self.cull);
    }
}

/// Neutraler Zustand für mpv: Slint kann z. B. noch einen Scissor-Bereich
/// vom letzten Zuschneiden aktiv haben, der das Video sonst abschneidet.
unsafe fn reset_for_mpv(gl: &glow::Context, width: i32, height: i32) {
    unsafe {
        gl.disable(glow::SCISSOR_TEST);
        gl.disable(glow::STENCIL_TEST);
        gl.disable(glow::DEPTH_TEST);
        gl.disable(glow::CULL_FACE);
        gl.disable(glow::BLEND);
        gl.use_program(None);
        gl.bind_vertex_array(None);
        gl.bind_buffer(glow::ARRAY_BUFFER, None);
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, None);
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
        gl.pixel_store_i32(glow::UNPACK_ROW_LENGTH, 0);
        gl.color_mask(true, true, true, true);
        gl.viewport(0, 0, width, height);
    }
}

fn native(id: i32) -> Option<std::num::NonZeroU32> {
    std::num::NonZeroU32::new(id as u32)
}

/// Verbindet mpv mit dem Fenster. `active` steuert, ob gerade Video gezeigt wird.
pub fn install(
    ui: &AppWindow,
    player: Player,
    active: Rc<Cell<bool>>,
) -> Result<(), slint::SetRenderingNotifierError> {
    let weak = ui.as_weak();
    let mut underlay: Option<Underlay> = None;

    ui.window()
        .set_rendering_notifier(move |state, api| match state {
            slint::RenderingState::RenderingSetup => {
                let slint::GraphicsAPI::NativeOpenGL { get_proc_address } = api else {
                    tracing::error!("Kein OpenGL verfügbar, Video kann nicht angezeigt werden");
                    return;
                };
                let gl =
                    unsafe { glow::Context::from_loader_function_cstr(|s| get_proc_address(s)) };
                match unsafe { VideoRenderer::new(&player, get_proc_address) } {
                    Ok(mut renderer) => {
                        let weak = weak.clone();
                        renderer.set_update_callback(move || {
                            let weak = weak.clone();
                            let _ = slint::invoke_from_event_loop(move || {
                                if let Some(ui) = weak.upgrade() {
                                    ui.window().request_redraw();
                                }
                            });
                        });
                        tracing::info!("mpv-Renderer bereit");
                        underlay = Some(Underlay { gl, renderer });
                    }
                    Err(e) => tracing::error!("mpv-Renderer konnte nicht angelegt werden: {e}"),
                }
            }
            slint::RenderingState::BeforeRendering => {
                let (Some(u), Some(ui)) = (underlay.as_ref(), weak.upgrade()) else {
                    return;
                };
                if !active.get() {
                    return;
                }
                let size = ui.window().size();
                unsafe {
                    let fbo = u.gl.get_parameter_i32(glow::DRAW_FRAMEBUFFER_BINDING);
                    let saved = SavedGlState::save(&u.gl);
                    reset_for_mpv(&u.gl, size.width as i32, size.height as i32);
                    if let Err(e) = u
                        .renderer
                        .render(fbo, size.width as i32, size.height as i32)
                    {
                        tracing::warn!("mpv-Bild nicht gezeichnet: {e}");
                    }
                    saved.restore(&u.gl, fbo);
                }
            }
            slint::RenderingState::AfterRendering => {
                if let Some(u) = underlay.as_ref()
                    && active.get()
                {
                    u.renderer.report_swap();
                }
            }
            slint::RenderingState::RenderingTeardown => {
                underlay = None;
            }
            _ => {}
        })
}
