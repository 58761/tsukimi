use std::{
    rc::Rc,
    time::Duration,
};

use anyhow::{
    Result,
    bail,
};
use gtk::{
    gdk,
    gio,
    glib,
    graphene,
    prelude::*,
    subclass::prelude::*,
};
use tracing::warn;

use crate::utils::spawn;

const DEFAULT_ANIMATION_FRAME_DELAY: Duration = Duration::from_millis(100);

mod imp {
    use std::cell::RefCell;

    use super::*;

    #[derive(Default)]
    pub struct ImagePaintable {
        /// Glycin image handle used to asynchronously request subsequent animation frames.
        pub image: RefCell<Option<Rc<glycin::Image>>>,
        /// The currently displayed frame.
        pub frame: RefCell<Option<gdk::Texture>>,
        /// The source ID of the timeout to load the next frame, if any.
        pub timeout_source_id: RefCell<Option<glib::SourceId>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ImagePaintable {
        const NAME: &'static str = "ImagePaintable";
        type Type = super::ImagePaintable;
        type Interfaces = (gdk::Paintable,);
    }

    impl ObjectImpl for ImagePaintable {
        fn dispose(&self) {
            if let Some(source_id) = self.timeout_source_id.borrow_mut().take() {
                source_id.remove();
            }
            self.image.borrow_mut().take();
            self.frame.borrow_mut().take();
        }
    }

    impl PaintableImpl for ImagePaintable {
        fn intrinsic_height(&self) -> i32 {
            self.frame
                .borrow()
                .as_ref()
                .map(|texture| texture.height())
                .unwrap_or(-1)
        }

        fn intrinsic_width(&self) -> i32 {
            self.frame
                .borrow()
                .as_ref()
                .map(|texture| texture.width())
                .unwrap_or(-1)
        }

        fn snapshot(&self, snapshot: &gdk::Snapshot, width: f64, height: f64) {
            if let Some(texture) = &*self.frame.borrow() {
                texture.snapshot(snapshot, width, height);
            } else {
                let snapshot = snapshot.downcast_ref::<gtk::Snapshot>().unwrap();
                snapshot.append_color(
                    &gdk::RGBA::BLACK,
                    &graphene::Rect::new(0f32, 0f32, width as f32, height as f32),
                );
            }
        }

        fn flags(&self) -> gdk::PaintableFlags {
            gdk::PaintableFlags::STATIC_SIZE
        }

        fn current_image(&self) -> gdk::Paintable {
            self.frame
                .borrow()
                .to_owned()
                .map(|frame| frame.upcast())
                .or_else(|| {
                    let snapshot = gtk::Snapshot::new();
                    self.obj().snapshot(&snapshot, 1.0, 1.0);

                    snapshot.to_paintable(None)
                })
                .expect("there should be a fallback paintable")
        }
    }
}

glib::wrapper! {
    /// A paintable that displays an animated image decoded by glycin.
    ///
    /// `gtk::Picture` displays paintables but does not drive animation itself;
    /// this object owns the animation timer, requests the next glycin frame, and
    /// invalidates its contents when the current frame changes.
    pub struct ImagePaintable(ObjectSubclass<imp::ImagePaintable>)
        @implements gdk::Paintable;
}

pub async fn paintable_from_file(
    file: gio::File, cancellable: Option<gio::Cancellable>,
) -> Result<gdk::Paintable> {
    paintable_from_file_bounded(file, cancellable, None).await
}

pub async fn paintable_from_file_bounded(
    file: gio::File, cancellable: Option<gio::Cancellable>, max_size: Option<(u32, u32)>,
) -> Result<gdk::Paintable> {
    if cancellable.as_ref().is_some_and(|c| c.is_cancelled()) {
        bail!("image load cancelled");
    }

    let mut loader = glycin::Loader::new(file);
    if let Some(cancellable) = cancellable {
        loader.cancellable(cancellable);
    }

    let image = loader.load().await?;
    let frame = image.next_frame().await?;

    if frame.delay().is_some() {
        Ok(ImagePaintable::new(image, frame).upcast())
    } else {
        let texture = frame.texture();
        drop(frame);
        drop(image);

        let src_w = texture.width().max(1) as u32;
        let src_h = texture.height().max(1) as u32;
        let stride = (src_w as usize) * 4;
        let mut buf = vec![0u8; stride * (src_h as usize)];
        // `gdk::Texture::download` always writes B8G8R8A8_PREMULTIPLIED pixels.
        texture.download(&mut buf, stride);
        drop(texture);

        let (dst_w, dst_h, pixels) = if let Some((max_w, max_h)) = max_size {
            let (tw, th) = compute_target_size(src_w, src_h, max_w, max_h);
            if tw < src_w || th < src_h {
                let scaled = downsample_bgra(&buf, src_w, src_h, tw, th);
                (tw, th, scaled)
            } else {
                (src_w, src_h, buf)
            }
        } else {
            (src_w, src_h, buf)
        };

        let bytes = glib::Bytes::from_owned(pixels);
        let mem_texture = gdk::MemoryTexture::new(
            dst_w as i32,
            dst_h as i32,
            gdk::MemoryFormat::B8g8r8a8Premultiplied,
            &bytes,
            (dst_w as usize) * 4,
        );
        Ok(mem_texture.upcast())
    }
}

pub(crate) fn compute_target_size(src_w: u32, src_h: u32, max_w: u32, max_h: u32) -> (u32, u32) {
    if src_w == 0 || src_h == 0 || max_w == 0 || max_h == 0 {
        return (src_w.max(1), src_h.max(1));
    }
    if src_w <= max_w && src_h <= max_h {
        return (src_w, src_h);
    }
    let scale_w = max_w as f64 / src_w as f64;
    let scale_h = max_h as f64 / src_h as f64;
    let scale = scale_w.min(scale_h);
    let dst_w = ((src_w as f64 * scale).round() as u32).clamp(1, max_w);
    let dst_h = ((src_h as f64 * scale).round() as u32).clamp(1, max_h);
    (dst_w, dst_h)
}

pub(crate) fn downsample_bgra(src: &[u8], src_w: u32, src_h: u32, dst_w: u32, dst_h: u32) -> Vec<u8> {
    let mut dst = vec![0u8; (dst_w as usize) * (dst_h as usize) * 4];
    if src_w == 0 || src_h == 0 || dst_w == 0 || dst_h == 0 {
        return dst;
    }

    let x_ratio = src_w as f32 / dst_w as f32;
    let y_ratio = src_h as f32 / dst_h as f32;
    let src_stride = (src_w as usize) * 4;

    for dy in 0..dst_h {
        let sy_f = (dy as f32 + 0.5) * y_ratio - 0.5;
        let y0 = (sy_f.floor().max(0.0) as u32).min(src_h - 1);
        let y1 = (y0 + 1).min(src_h - 1);
        let wy = (sy_f - y0 as f32).clamp(0.0, 1.0);
        let wy_inv = 1.0 - wy;

        let row0 = (y0 as usize) * src_stride;
        let row1 = (y1 as usize) * src_stride;
        let dst_row = (dy as usize) * (dst_w as usize) * 4;

        for dx in 0..dst_w {
            let sx_f = (dx as f32 + 0.5) * x_ratio - 0.5;
            let x0 = (sx_f.floor().max(0.0) as u32).min(src_w - 1);
            let x1 = (x0 + 1).min(src_w - 1);
            let wx = (sx_f - x0 as f32).clamp(0.0, 1.0);
            let wx_inv = 1.0 - wx;

            let i00 = row0 + (x0 as usize) * 4;
            let i01 = row0 + (x1 as usize) * 4;
            let i10 = row1 + (x0 as usize) * 4;
            let i11 = row1 + (x1 as usize) * 4;
            let out = dst_row + (dx as usize) * 4;

            let w00 = wx_inv * wy_inv;
            let w01 = wx * wy_inv;
            let w10 = wx_inv * wy;
            let w11 = wx * wy;

            for (c, out_px) in dst[out..out + 4].iter_mut().enumerate() {
                let v = src[i00 + c] as f32 * w00
                    + src[i01 + c] as f32 * w01
                    + src[i10 + c] as f32 * w10
                    + src[i11 + c] as f32 * w11;
                *out_px = v.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    dst
}

impl ImagePaintable {
    fn new(image: glycin::Image, frame: glycin::Frame) -> Self {
        let obj = glib::Object::new::<Self>();
        obj.imp().image.replace(Some(Rc::new(image)));
        obj.set_frame(frame);
        obj
    }

    fn set_frame(&self, frame: glycin::Frame) {
        let delay = frame
            .delay()
            .filter(|d| !d.is_zero())
            .unwrap_or(DEFAULT_ANIMATION_FRAME_DELAY);
        self.imp().frame.replace(Some(frame.texture()));
        self.invalidate_contents();
        self.schedule_next_frame(delay);
    }

    fn schedule_next_frame(&self, delay: Duration) {
        let imp = self.imp();
        if let Some(source_id) = imp.timeout_source_id.borrow_mut().take() {
            source_id.remove();
        }

        let source_id = glib::timeout_add_local_once(
            delay,
            glib::clone!(
                #[weak(rename_to = obj)]
                self,
                move || {
                    obj.imp().timeout_source_id.borrow_mut().take();
                    obj.load_next_frame();
                }
            ),
        );
        imp.timeout_source_id.replace(Some(source_id));
    }

    fn load_next_frame(&self) {
        let Some(image) = self.imp().image.borrow().as_ref().cloned() else {
            return;
        };

        spawn(glib::clone!(
            #[weak(rename_to = obj)]
            self,
            async move {
                match image.next_frame().await {
                    Ok(frame) => obj.set_frame(frame),
                    Err(error) => warn!("Failed to load animated image frame with glycin: {error}"),
                }
            }
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compute_target_size() {
        assert_eq!(compute_target_size(2000, 3000, 400, 600), (400, 600));
        assert_eq!(compute_target_size(1920, 1080, 1280, 800), (1280, 720));
        assert_eq!(compute_target_size(300, 450, 400, 600), (300, 450));
    }

    #[test]
    fn test_downsample_bgra_dimensions_and_uniform_color() {
        let src = [10u8, 20, 30, 255].repeat(4 * 4);
        let dst = downsample_bgra(&src, 4, 4, 2, 2);
        assert_eq!(dst.len(), 2 * 2 * 4);
        assert_eq!(&dst[0..4], &[10, 20, 30, 255]);
    }
}
