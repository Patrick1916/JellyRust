//! OpenGL-Ausgabe über die mpv-Render-API.
//!
//! Direkt auf `libmpv2-sys`, weil die Hülle in `libmpv2` beim Zeichnen
//! keine Parameter durchreicht: mpv wartet dann standardmäßig im
//! Zeichenaufruf bis zur Anzeigezeit des Bildes
//! (`MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME`). Da wir im UI-Thread zeichnen,
//! hätte das bei jedem Videobild die ganze Oberfläche angehalten.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr;

use libmpv2_sys as sys;

use crate::{Error, Player, Result};

/// Funktionszeiger-Lader des GUI-Toolkits, nur während des Anlegens gültig.
type Loader = *const (dyn Fn(&CStr) -> *const c_void + 'static);

unsafe extern "C" fn get_proc_address(ctx: *mut c_void, name: *const c_char) -> *mut c_void {
    if ctx.is_null() || name.is_null() {
        return ptr::null_mut();
    }
    // SAFETY: `ctx` zeigt auf den `Loader` in `VideoRenderer::new`; mpv ruft
    // diese Funktion nur innerhalb von `mpv_render_context_create` auf.
    unsafe {
        let loader = &*(ctx as *const Loader);
        (**loader)(CStr::from_ptr(name)) as *mut c_void
    }
}

type UpdateCallback = Box<dyn Fn() + Send + 'static>;

unsafe extern "C" fn on_update(ctx: *mut c_void) {
    if ctx.is_null() {
        return;
    }
    // SAFETY: zeigt auf den `UpdateCallback` in `VideoRenderer::callback`.
    unsafe { (*(ctx as *const UpdateCallback))() }
}

fn check(code: c_int, what: &str) -> Result<()> {
    if code < 0 {
        // SAFETY: mpv_error_string liefert immer einen statischen C-String.
        let msg = unsafe { CStr::from_ptr(sys::mpv_error_string(code)) };
        Err(Error::Mpv(format!("{what}: {}", msg.to_string_lossy())))
    } else {
        Ok(())
    }
}

fn param(type_: sys::mpv_render_param_type, data: *mut c_void) -> sys::mpv_render_param {
    sys::mpv_render_param { type_, data }
}

fn end() -> sys::mpv_render_param {
    param(
        sys::mpv_render_param_type_MPV_RENDER_PARAM_INVALID,
        ptr::null_mut(),
    )
}

/// Zeichnet das aktuelle mpv-Bild in einen OpenGL-Framebuffer.
///
/// Muss im OpenGL-Kontext des Fensters angelegt, benutzt und wieder
/// freigegeben werden (also im Rendering-Callback der Oberfläche).
pub struct VideoRenderer {
    ctx: *mut sys::mpv_render_context,
    callback: Option<Box<UpdateCallback>>,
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
        let loader: *const (dyn Fn(&CStr) -> *const c_void + '_) = get_proc_address_fn;
        let loader: Loader = unsafe { std::mem::transmute(loader) };
        let mut init = sys::mpv_opengl_init_params {
            get_proc_address: Some(get_proc_address),
            get_proc_address_ctx: &loader as *const Loader as *mut c_void,
        };
        let mut params = [
            param(
                sys::mpv_render_param_type_MPV_RENDER_PARAM_API_TYPE,
                sys::MPV_RENDER_API_TYPE_OPENGL.as_ptr() as *mut c_void,
            ),
            param(
                sys::mpv_render_param_type_MPV_RENDER_PARAM_OPENGL_INIT_PARAMS,
                &mut init as *mut _ as *mut c_void,
            ),
            end(),
        ];
        let mut ctx = ptr::null_mut();
        let code = unsafe {
            sys::mpv_render_context_create(&mut ctx, player.mpv().ctx.as_ptr(), params.as_mut_ptr())
        };
        check(code, "Render-Kontext")?;
        Ok(Self {
            ctx,
            callback: None,
        })
    }

    /// Wird aufgerufen, wenn mpv ein neues Bild hat. Darf keine mpv-Funktionen
    /// aufrufen, sondern nur ein Neuzeichnen anstoßen.
    pub fn set_update_callback(&mut self, callback: impl Fn() + Send + 'static) {
        let boxed: Box<UpdateCallback> = Box::new(Box::new(callback));
        let raw = &*boxed as *const UpdateCallback as *mut c_void;
        // Erst umhängen, dann den alten Callback freigeben.
        unsafe { sys::mpv_render_context_set_update_callback(self.ctx, Some(on_update), raw) };
        self.callback = Some(boxed);
    }

    /// Zeichnet das Bild in `fbo` (0 = Standard-Framebuffer) der Größe
    /// `width` × `height` Pixel, ohne auf die Anzeigezeit zu warten.
    pub fn render(&self, fbo: i32, width: i32, height: i32) -> Result<()> {
        self.render_flipped(fbo, width, height, true)
    }

    /// Wie [`render`](Self::render); `flip` legt fest, ob das Bild gespiegelt
    /// wird (für den Standard-Framebuffer nötig, für eigene Texturen je nach
    /// Ursprung).
    pub fn render_flipped(&self, fbo: i32, width: i32, height: i32, flip: bool) -> Result<()> {
        let mut target = sys::mpv_opengl_fbo {
            fbo,
            w: width,
            h: height,
            internal_format: 0,
        };
        let mut flip: c_int = c_int::from(flip);
        let mut block: c_int = 0;
        let mut params = [
            param(
                sys::mpv_render_param_type_MPV_RENDER_PARAM_OPENGL_FBO,
                &mut target as *mut _ as *mut c_void,
            ),
            param(
                sys::mpv_render_param_type_MPV_RENDER_PARAM_FLIP_Y,
                &mut flip as *mut _ as *mut c_void,
            ),
            param(
                sys::mpv_render_param_type_MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME,
                &mut block as *mut _ as *mut c_void,
            ),
            end(),
        ];
        let code = unsafe { sys::mpv_render_context_render(self.ctx, params.as_mut_ptr()) };
        check(code, "Zeichnen")
    }

    /// Meldet mpv, dass das Bild angezeigt wurde (bessere Bildtaktung).
    pub fn report_swap(&self) {
        unsafe { sys::mpv_render_context_report_swap(self.ctx) };
    }
}

impl Drop for VideoRenderer {
    fn drop(&mut self) {
        // Gibt auch den Callback frei, erst danach darf unser Box weg.
        unsafe { sys::mpv_render_context_free(self.ctx) };
        self.callback = None;
    }
}
