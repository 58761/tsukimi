use std::{
    cell::RefCell,
    collections::{
        HashMap,
        VecDeque,
    },
    sync::{
        Arc,
        LazyLock,
    },
};

use super::image_paintable::{
    ImagePaintable,
    paintable_from_file_bounded,
};
use crate::{
    client::picture_source::PictureSource,
    utils::{
        resolve_picture_file,
        spawn,
    },
};
use adw::{
    prelude::*,
    subclass::prelude::*,
};
use anyhow::{
    Result,
    bail,
};
use gtk::{
    CompositeTemplate,
    gdk,
    gio,
    glib,
};

const IMAGE_LOAD_DELAY: std::time::Duration = std::time::Duration::from_millis(35);
const TEXTURE_CACHE_MAX_BYTES: usize = 128 * 1024 * 1024;

static IMAGE_LOAD_SEMAPHORE: LazyLock<tokio::sync::Semaphore> = LazyLock::new(|| {
    tokio::sync::Semaphore::new(
        std::thread::available_parallelism()
            .map(|p| p.get().clamp(4, 6))
            .unwrap_or(4),
    )
});

struct CachedTexture {
    paintable: gdk::Paintable,
    bytes: usize,
}

#[derive(Default)]
struct TextureLruCache {
    entries: HashMap<String, CachedTexture>,
    order: VecDeque<String>,
    total_bytes: usize,
}

impl TextureLruCache {
    fn get(&mut self, key: &str) -> Option<gdk::Paintable> {
        let paintable = self.entries.get(key)?.paintable.clone();
        self.touch(key);
        Some(paintable)
    }

    fn insert(&mut self, key: String, paintable: gdk::Paintable) {
        let width = paintable.intrinsic_width().max(1) as usize;
        let height = paintable.intrinsic_height().max(1) as usize;
        let bytes = width.saturating_mul(height).saturating_mul(4);
        if bytes > TEXTURE_CACHE_MAX_BYTES / 4 {
            return;
        }

        if let Some(old) = self.entries.remove(&key) {
            self.total_bytes = self.total_bytes.saturating_sub(old.bytes);
            self.order.retain(|k| k != &key);
        }

        while self.total_bytes + bytes > TEXTURE_CACHE_MAX_BYTES {
            let Some(oldest_key) = self.order.pop_front() else {
                break;
            };
            if let Some(evicted) = self.entries.remove(&oldest_key) {
                self.total_bytes = self.total_bytes.saturating_sub(evicted.bytes);
            }
        }

        self.total_bytes += bytes;
        self.order.push_back(key.clone());
        self.entries.insert(key, CachedTexture { paintable, bytes });
    }

    fn touch(&mut self, key: &str) {
        if let Some(pos) = self.order.iter().position(|k| k == key) {
            self.order.remove(pos);
            self.order.push_back(key.to_string());
        }
    }
}

thread_local! {
    static TEXTURE_CACHE: RefCell<TextureLruCache> = RefCell::new(TextureLruCache::default());
}

fn texture_cache_key(source: &PictureSource) -> String {
    match source {
        PictureSource::Url { url } => format!("url:{url}"),
        _ => source.cache_key(),
    }
}

#[derive(Clone)]
struct LoadToken {
    cancellable: gio::Cancellable,
    generation: u64,
}

impl LoadToken {
    fn is_cancelled(&self) -> bool {
        self.cancellable.is_cancelled()
    }

    fn is_current_for(&self, loader: &PictureLoader) -> bool {
        !self.is_cancelled() && loader.imp().generation.get() == self.generation
    }
}

pub mod imp {
    use std::cell::{
        Cell,
        RefCell,
    };

    use glib::subclass::InitializingObject;

    use super::*;

    #[derive(CompositeTemplate, Default, glib::Properties)]
    #[template(resource = "/moe/tsuna/tsukimi/ui/picture_loader.ui")]
    #[properties(wrapper_type = super::PictureLoader)]
    pub struct PictureLoader {
        #[property(get, set)]
        pub id: RefCell<String>,
        pub imagetype: Cell<&'static str>,
        #[property(get, set)]
        pub tag: RefCell<String>,
        pub image_index: Cell<Option<u8>>,
        #[property(get, set, nullable)]
        pub url: RefCell<Option<String>>,
        #[template_child]
        pub revealer: TemplateChild<gtk::Revealer>,
        #[template_child]
        pub picture: TemplateChild<gtk::Picture>,
        #[template_child]
        pub spinner: TemplateChild<adw::Spinner>,
        #[template_child]
        pub broken: TemplateChild<gtk::Box>,
        pub cancellable: RefCell<Option<gio::Cancellable>>,
        pub generation: Cell<u64>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for PictureLoader {
        const NAME: &'static str = "PictureLoader";
        type Type = super::PictureLoader;
        type ParentType = adw::Bin;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &InitializingObject<Self>) {
            obj.init_template();
        }
    }

    #[glib::derived_properties]
    impl ObjectImpl for PictureLoader {
        fn constructed(&self) {
            self.parent_constructed();

            // Wait until builder properties are applied; actual loading waits for map().
            glib::idle_add_local_once(glib::clone!(
                #[weak(rename_to = obj)]
                self.obj(),
                move || {
                    if obj.is_mapped() {
                        obj.ensure_loaded();
                    }
                }
            ));
        }

        fn dispose(&self) {
            self.obj().cancel_current_request();
            self.picture.set_paintable(None::<&gdk::Paintable>);
        }
    }

    impl WidgetImpl for PictureLoader {
        fn map(&self) {
            self.parent_map();
            self.obj().ensure_loaded();
        }

        fn unmap(&self) {
            let obj = self.obj();
            obj.cancel_current_request();
            self.picture.set_paintable(None::<&gdk::Paintable>);
            self.revealer.set_reveal_child(false);
            self.parent_unmap();
        }
    }
    impl BinImpl for PictureLoader {}
}

glib::wrapper! {
    pub struct PictureLoader(ObjectSubclass<imp::PictureLoader>)
        @extends gtk::Widget, adw::Bin, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl PictureLoader {
    pub fn new_for_url(url: &str) -> Self {
        Self::new_for_source(PictureSource::Url {
            url: url.to_string(),
        })
    }

    pub(crate) fn new_for_source(source: PictureSource) -> Self {
        let obj: Self = match source {
            PictureSource::Item {
                id,
                tag,
                image_type,
                image_index,
            } => {
                let obj: Self = glib::Object::builder()
                    .property("id", id)
                    .property("tag", tag)
                    .build();
                obj.imp().imagetype.set(image_type);
                obj.imp().image_index.replace(image_index);
                obj
            }
            PictureSource::Url { url } => glib::Object::builder()
                .property("id", "")
                .property("url", url)
                .build(),
            PictureSource::User { .. } => unreachable!(),
        };
        obj
    }

    pub fn reload_for_url(&self, url: &str) {
        self.reload_source(PictureSource::Url {
            url: url.to_string(),
        });
    }

    pub fn reload_source(&self, source: PictureSource) {
        self.reset_view();
        match &source {
            PictureSource::Item {
                id,
                tag,
                image_type,
                image_index,
            } => {
                self.set_id(id.as_str());
                self.imp().imagetype.set(image_type);
                self.set_tag(tag.as_str());
                self.imp().image_index.replace(*image_index);
                self.set_url(None::<String>);
            }
            PictureSource::Url { url } => {
                self.set_id("");
                self.imp().image_index.replace(None);
                self.set_url(Some(url.as_str()));
            }
            PictureSource::User { .. } => unreachable!(),
        }
        if self.is_mapped() {
            self.load_source(source);
        }
    }

    pub fn ensure_loaded(&self) {
        let imp = self.imp();
        if imp.picture.paintable().is_some() || imp.cancellable.borrow().is_some() {
            return;
        }
        let source = self.image_source();
        let has_source = match &source {
            PictureSource::Item { id, .. } => !id.is_empty(),
            PictureSource::Url { url } => !url.is_empty(),
            PictureSource::User { id, .. } => !id.is_empty(),
        };
        if has_source {
            self.load_source(source);
        }
    }

    pub fn reset(&self) {
        self.cancel_current_request();
        self.reset_view();
    }

    fn reset_view(&self) {
        let imp = self.imp();
        imp.revealer.set_reveal_child(false);
        imp.broken.set_visible(false);
        imp.spinner.set_visible(true);
        imp.picture.set_paintable(None::<&gdk::Paintable>);
    }

    pub fn reset_in(widget: &gtk::Widget) {
        if let Some(picture_loader) = widget.downcast_ref::<Self>() {
            picture_loader.reset();
            return;
        }

        if let Some(bin) = widget.downcast_ref::<adw::Bin>()
            && let Some(child) = bin.child()
        {
            Self::reset_in(&child);
        }
    }

    fn load_source(&self, source: PictureSource) {
        let load_token = self.new_request();
        let cache_key = texture_cache_key(&source);
        if let Some(cached) = TEXTURE_CACHE.with(|cache| cache.borrow_mut().get(&cache_key)) {
            self.show_paintable(&cached, &load_token);
            return;
        }

        let weak_self = self.downgrade();
        spawn(async move {
            let paintable = Self::load_paintable(load_token.clone(), source).await;
            let Some(obj) = weak_self.upgrade() else {
                return;
            };
            if !load_token.is_current_for(&obj) {
                return;
            }
            if let Ok(paintable) = paintable {
                if paintable.downcast_ref::<ImagePaintable>().is_none() {
                    TEXTURE_CACHE.with(|cache| {
                        cache.borrow_mut().insert(cache_key, paintable.clone());
                    });
                }
                obj.show_paintable(&paintable, &load_token);
            } else {
                obj.show_broken(&load_token);
            }
        });
    }

    fn new_request(&self) -> LoadToken {
        let generation = self.cancel_current_request();
        let cancellable = gio::Cancellable::new();
        self.imp().cancellable.replace(Some(cancellable.clone()));
        LoadToken {
            cancellable,
            generation,
        }
    }

    fn cancel_current_request(&self) -> u64 {
        if let Some(cancellable) = self.imp().cancellable.borrow_mut().take() {
            cancellable.cancel();
        }
        let generation = self.imp().generation.get().wrapping_add(1);
        self.imp().generation.set(generation);
        generation
    }

    async fn load_paintable(
        load_token: LoadToken, source: PictureSource,
    ) -> Result<gdk::Paintable> {
        if load_token.is_cancelled() {
            bail!("image load cancelled");
        }

        let max_size = source.max_dimensions();

        // Fast-path: if the image is already cached on disk, skip debounce delay immediately.
        if matches!(&source, PictureSource::Item { .. } | PictureSource::User { .. }) {
            let mut cached_path = crate::ui::jellyfin_cache_path().await;
            cached_path.push(source.cache_key());
            if cached_path.is_file() {
                if load_token.is_cancelled() {
                    bail!("image load cancelled");
                }
                return Self::load_file(gio::File::for_path(cached_path), &load_token, max_size)
                    .await;
            }
        }

        if matches!(&source, PictureSource::Item { .. }) {
            glib::timeout_future(IMAGE_LOAD_DELAY).await;
            if load_token.is_cancelled() {
                bail!("image load cancelled");
            }
        }

        let cancel_notify = Arc::new(tokio::sync::Notify::new());
        let cancel_notify_clone = cancel_notify.clone();
        let cancel_handler = load_token.cancellable.connect_cancelled(move |_| {
            cancel_notify_clone.notify_waiters();
        });

        let file_result = if load_token.is_cancelled() {
            Err(anyhow::anyhow!("image load cancelled"))
        } else {
            tokio::select! {
                res = resolve_picture_file(source) => res,
                _ = cancel_notify.notified() => Err(anyhow::anyhow!("image load cancelled")),
            }
        };
        if let Some(cancel_handler) = cancel_handler {
            load_token.cancellable.disconnect_cancelled(cancel_handler);
        }

        let file = file_result?;
        if load_token.is_cancelled() {
            bail!("image load cancelled");
        }
        Self::load_file(file, &load_token, max_size).await
    }

    async fn load_file(
        file: gio::File, load_token: &LoadToken, max_size: (u32, u32),
    ) -> Result<gdk::Paintable> {
        let _permit = IMAGE_LOAD_SEMAPHORE.acquire().await?;
        paintable_from_file_bounded(file, Some(load_token.cancellable.clone()), Some(max_size))
            .await
    }

    fn image_source(&self) -> PictureSource {
        if let Some(url) = self.url() {
            PictureSource::Url { url }
        } else {
            PictureSource::Item {
                id: self.id(),
                tag: self.tag(),
                image_type: self.imp().imagetype.get(),
                image_index: self.imp().image_index.get(),
            }
        }
    }

    fn show_paintable(&self, paintable: &gdk::Paintable, load_token: &LoadToken) {
        if !load_token.is_current_for(self) {
            return;
        }
        let imp = self.imp();
        imp.picture.set_paintable(Some(paintable));
        imp.spinner.set_visible(false);
        imp.revealer.set_reveal_child(true);
    }

    fn show_broken(&self, load_token: &LoadToken) {
        if !load_token.is_current_for(self) {
            return;
        }
        let imp = self.imp();
        imp.broken.set_visible(true);
        imp.spinner.set_visible(false);
        imp.revealer.set_reveal_child(true);
    }
}
