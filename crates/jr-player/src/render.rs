use std::ffi::{CStr, CString, c_void};

use libmpv2::render::{OpenGLInitParams, RenderContext, RenderParam, RenderParamApiType};

use crate::{Player, Result};

/// Funktionszeiger-Lader des GUI-Toolkits, nur während des Anlegens gültig.
struct ProcLoader(*const (dyn Fn(&CStr) -> *const c_void + 'static));

fn get_proc_address(loader: &ProcLoader, name: &str) -> *mut c_void {
    let Ok(name) = CString::new(name) else {
        return std::ptr::null_mut();
    };
    // SAFETY: mpv ruft diese Funktion nur innerhalb von
    // `mpv_render_context_create` auf, solange der Lader noch lebt.
    unsafe { (*loader.0)(&name) as *mut c_void }
}

/// Zeichnet das aktuelle mpv-Bild in einen OpenGL-Framebuffer.
///
/// Muss im OpenGL-Kontext des Fensters angelegt, benutzt und wieder
/// freigegeben werden (also im Rendering-Callback der Oberfläche).
pub struct VideoRenderer {
    ctx: RenderContext<'static>,
}

impl VideoRenderer {
    /// Legt den Render-Kontext an.
    ///
    /// # Safety
    /// Der OpenGL-Kontext, aus dem `get_proc_address` stammt, muss aktuell sein
    /// und länger leben als der zurückgegebene `VideoRenderer`.
    pub unsafe fn new(
        player: &Player,
        get_proc_address_fn: &dyn Fn(&CStr) -> *const c_void,
    ) -> Result<Self> {
        // Lebensdauer verlängern: der Zeiger wird nur während des Aufrufs benutzt.
        type Loader<'a> = *const (dyn Fn(&CStr) -> *const c_void + 'a);
        let loader: Loader<'_> = get_proc_address_fn;
        let loader =
            ProcLoader(unsafe { std::mem::transmute::<Loader<'_>, Loader<'static>>(loader) });
        let ctx = player.mpv().create_render_context(vec![
            RenderParam::ApiType(RenderParamApiType::OpenGl),
            RenderParam::InitParams(OpenGLInitParams {
                get_proc_address,
                ctx: loader,
            }),
        ])?;
        Ok(Self { ctx })
    }

    /// Wird aufgerufen, wenn mpv ein neues Bild hat. Darf keine mpv-Funktionen
    /// aufrufen, sondern nur ein Neuzeichnen anstoßen.
    pub fn set_update_callback(&mut self, callback: impl Fn() + Send + 'static) {
        self.ctx.set_update_callback(callback);
    }

    /// Zeichnet das Bild in `fbo` (0 = Standard-Framebuffer) der Größe
    /// `width` × `height` Pixel.
    pub fn render(&self, fbo: i32, width: i32, height: i32) -> Result<()> {
        self.ctx.render::<ProcLoader>(fbo, width, height, true)?;
        Ok(())
    }

    /// Meldet mpv, dass das Bild angezeigt wurde (bessere Bildtaktung).
    pub fn report_swap(&self) {
        self.ctx.report_swap();
    }
}
