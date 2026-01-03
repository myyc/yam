//! Lottie animation renderer for animated stickers (.tgs files).
//!
//! Uses rlottie library to render Lottie animations to RGBA buffers,
//! which are then converted to GTK textures for display.

use gtk::glib;
use gtk::prelude::*;
use std::cell::RefCell;
use std::io::Read;
use std::rc::Rc;

#[cfg(has_rlottie)]
mod ffi {
    use std::os::raw::c_char;

    #[repr(C)]
    pub struct LottieAnimation {
        _private: [u8; 0],
    }

    #[link(name = "rlottie")]
    extern "C" {
        pub fn lottie_animation_from_data(
            data: *const c_char,
            key: *const c_char,
            resource_path: *const c_char,
        ) -> *mut LottieAnimation;

        pub fn lottie_animation_destroy(animation: *mut LottieAnimation);

        pub fn lottie_animation_get_size(
            animation: *const LottieAnimation,
            width: *mut usize,
            height: *mut usize,
        );

        pub fn lottie_animation_get_totalframe(animation: *const LottieAnimation) -> usize;

        pub fn lottie_animation_get_framerate(animation: *const LottieAnimation) -> f64;

        pub fn lottie_animation_render(
            animation: *mut LottieAnimation,
            frame_num: usize,
            buffer: *mut u32,
            width: usize,
            height: usize,
            bytes_per_line: usize,
        );
    }
}

#[cfg(has_rlottie)]
pub struct LottieAnimation {
    ptr: *mut ffi::LottieAnimation,
    width: usize,
    height: usize,
    total_frames: usize,
    frame_rate: f64,
}

#[cfg(has_rlottie)]
impl LottieAnimation {
    /// Load a Lottie animation from a .tgs file (gzipped JSON).
    pub fn from_tgs_file(path: &str) -> Option<Self> {
        // Read and decompress the .tgs file
        let file = std::fs::File::open(path).ok()?;
        let mut decoder = flate2::read::GzDecoder::new(file);
        let mut json_data = String::new();
        if decoder.read_to_string(&mut json_data).is_err() {
            return None;
        }

        Self::from_json(&json_data, path)
    }

    /// Load a Lottie animation from JSON data.
    pub fn from_json(json: &str, cache_key: &str) -> Option<Self> {
        use std::ffi::CString;

        let data = CString::new(json).ok()?;
        let key = CString::new(cache_key).ok()?;
        let resource_path = CString::new("").ok()?;

        let ptr = unsafe {
            ffi::lottie_animation_from_data(
                data.as_ptr(),
                key.as_ptr(),
                resource_path.as_ptr(),
            )
        };

        if ptr.is_null() {
            return None;
        }

        let mut width: usize = 0;
        let mut height: usize = 0;
        unsafe {
            ffi::lottie_animation_get_size(ptr, &mut width, &mut height);
        }

        // Validate dimensions - must be non-zero
        if width == 0 || height == 0 {
            unsafe { ffi::lottie_animation_destroy(ptr); }
            return None;
        }

        let total_frames = unsafe { ffi::lottie_animation_get_totalframe(ptr) };
        let frame_rate = unsafe { ffi::lottie_animation_get_framerate(ptr) };

        // Must have at least one frame
        if total_frames == 0 {
            unsafe { ffi::lottie_animation_destroy(ptr); }
            return None;
        }

        Some(Self {
            ptr,
            width,
            height,
            total_frames,
            frame_rate,
        })
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn total_frames(&self) -> usize {
        self.total_frames
    }

    pub fn frame_rate(&self) -> f64 {
        self.frame_rate
    }

    /// Frame duration in milliseconds.
    pub fn frame_duration_ms(&self) -> u32 {
        if self.frame_rate > 0.0 {
            (1000.0 / self.frame_rate) as u32
        } else {
            33 // Default to ~30fps
        }
    }

    /// Render a specific frame to an RGBA buffer at specified size.
    /// rlottie can render at any size, not just native dimensions.
    pub fn render_frame_at_size(&mut self, frame: usize, width: usize, height: usize) -> Vec<u8> {
        let frame = frame % self.total_frames;
        let mut buffer = vec![0u32; width * height];

        unsafe {
            ffi::lottie_animation_render(
                self.ptr,
                frame,
                buffer.as_mut_ptr(),
                width,
                height,
                width * 4, // bytes per line
            );
        }

        // Convert u32 buffer to bytes (BGRA format from rlottie)
        // We need to convert to RGBA for GTK
        let mut rgba = Vec::with_capacity(width * height * 4);
        for pixel in buffer {
            let b = (pixel & 0xFF) as u8;
            let g = ((pixel >> 8) & 0xFF) as u8;
            let r = ((pixel >> 16) & 0xFF) as u8;
            let a = ((pixel >> 24) & 0xFF) as u8;
            rgba.push(r);
            rgba.push(g);
            rgba.push(b);
            rgba.push(a);
        }
        rgba
    }

    /// Render a frame and return it as a GTK texture at specified size.
    pub fn render_frame_texture_at_size(&mut self, frame: usize, width: usize, height: usize) -> gtk::gdk::Texture {
        let rgba = self.render_frame_at_size(frame, width, height);
        let bytes = glib::Bytes::from(&rgba);

        gtk::gdk::MemoryTexture::new(
            width as i32,
            height as i32,
            gtk::gdk::MemoryFormat::R8g8b8a8,
            &bytes,
            width * 4,
        )
        .upcast()
    }
}

#[cfg(has_rlottie)]
impl Drop for LottieAnimation {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            unsafe {
                ffi::lottie_animation_destroy(self.ptr);
            }
        }
    }
}

#[cfg(has_rlottie)]
unsafe impl Send for LottieAnimation {}

/// An animated sticker player widget.
/// Renders Lottie animations and displays them in a gtk::Picture.
#[cfg(has_rlottie)]
pub struct LottiePlayer {
    picture: gtk::Picture,
    animation: RefCell<Option<LottieAnimation>>,
    current_frame: RefCell<usize>,
    playing: RefCell<bool>,
    source_id: RefCell<Option<glib::SourceId>>,
    render_width: usize,
    render_height: usize,
}

#[cfg(has_rlottie)]
impl LottiePlayer {
    /// Create a new LottiePlayer with specified render size.
    pub fn new_with_size(width: usize, height: usize) -> Rc<Self> {
        let picture = gtk::Picture::new();
        picture.set_can_shrink(true);
        picture.set_content_fit(gtk::ContentFit::Contain);
        picture.set_size_request(width as i32, height as i32);

        Rc::new(Self {
            picture,
            animation: RefCell::new(None),
            current_frame: RefCell::new(0),
            playing: RefCell::new(false),
            source_id: RefCell::new(None),
            render_width: width,
            render_height: height,
        })
    }

    /// Create a new LottiePlayer with default size (200x200).
    pub fn new() -> Rc<Self> {
        Self::new_with_size(200, 200)
    }

    /// Load a .tgs file and prepare for playback.
    pub fn load_tgs(self: &Rc<Self>, path: &str) -> bool {
        self.stop();

        if let Some(mut anim) = LottieAnimation::from_tgs_file(path) {
            // Render first frame at target size immediately
            let texture = anim.render_frame_texture_at_size(0, self.render_width, self.render_height);
            self.picture.set_paintable(Some(&texture));

            // Verify paintable was set successfully
            if self.picture.paintable().is_none() {
                return false;
            }

            *self.animation.borrow_mut() = Some(anim);
            *self.current_frame.borrow_mut() = 0;

            true
        } else {
            false
        }
    }

    /// Get the GTK Picture widget.
    pub fn picture(&self) -> &gtk::Picture {
        &self.picture
    }

    /// Start playing the animation.
    pub fn play(self: &Rc<Self>) {
        if *self.playing.borrow() {
            return;
        }

        let frame_duration = self
            .animation
            .borrow()
            .as_ref()
            .map(|a| a.frame_duration_ms())
            .unwrap_or(33);

        *self.playing.borrow_mut() = true;

        let player = Rc::clone(self);
        let source_id = glib::timeout_add_local(
            std::time::Duration::from_millis(frame_duration as u64),
            move || {
                if !*player.playing.borrow() {
                    return glib::ControlFlow::Break;
                }

                player.advance_frame();
                player.render_current_frame();

                glib::ControlFlow::Continue
            },
        );

        *self.source_id.borrow_mut() = Some(source_id);
    }

    /// Stop playing the animation.
    pub fn stop(&self) {
        *self.playing.borrow_mut() = false;

        if let Some(source_id) = self.source_id.borrow_mut().take() {
            source_id.remove();
        }
    }

    /// Check if currently playing.
    pub fn is_playing(&self) -> bool {
        *self.playing.borrow()
    }

    fn advance_frame(&self) {
        let total = self
            .animation
            .borrow()
            .as_ref()
            .map(|a| a.total_frames())
            .unwrap_or(1);

        let mut frame = self.current_frame.borrow_mut();
        *frame = (*frame + 1) % total;
    }

    fn render_current_frame(&self) {
        let frame = *self.current_frame.borrow();

        if let Some(ref mut anim) = *self.animation.borrow_mut() {
            let texture = anim.render_frame_texture_at_size(frame, self.render_width, self.render_height);
            self.picture.set_paintable(Some(&texture));
        }
    }
}

#[cfg(has_rlottie)]
impl Drop for LottiePlayer {
    fn drop(&mut self) {
        self.stop();
    }
}

// Stub implementations when rlottie is not available
#[cfg(not(has_rlottie))]
pub struct LottieAnimation;

#[cfg(not(has_rlottie))]
impl LottieAnimation {
    pub fn from_tgs_file(_path: &str) -> Option<Self> {
        None
    }
}

#[cfg(not(has_rlottie))]
pub struct LottiePlayer {
    picture: gtk::Picture,
}

#[cfg(not(has_rlottie))]
impl LottiePlayer {
    pub fn new_with_size(_width: usize, _height: usize) -> Rc<Self> {
        Rc::new(Self {
            picture: gtk::Picture::new(),
        })
    }

    pub fn new() -> Rc<Self> {
        Self::new_with_size(200, 200)
    }

    pub fn load_tgs(self: &Rc<Self>, _path: &str) -> bool {
        false
    }

    pub fn picture(&self) -> &gtk::Picture {
        &self.picture
    }

    pub fn play(self: &Rc<Self>) {}

    pub fn stop(&self) {}

    pub fn is_playing(&self) -> bool {
        false
    }
}

/// Check if animated sticker support is available.
pub fn is_available() -> bool {
    cfg!(has_rlottie)
}
