use gtk::glib;

#[derive(Clone, glib::Boxed)]
#[boxed_type(name = "TsukimiPictureSource", nullable)]
pub enum PictureSource {
    Item {
        id: String,
        tag: String,
        image_type: &'static str,
        image_index: Option<u8>,
    },
    User {
        id: String,
        tag: String,
    },
    Url {
        url: String,
    },
}

impl PictureSource {
    pub fn cache_key(&self) -> String {
        match self {
            Self::Item {
                id,
                tag,
                image_type,
                image_index,
            } => format!("{}-{}-{}-{}", id, image_type, image_index.unwrap_or(0), tag),
            Self::User { id, tag } => format!("{id}-Primary-0-{tag}"),
            Self::Url { .. } => unreachable!(),
        }
    }

    /// Returns `(max_width, max_height)` bounds used both for server query
    /// parameters and client-side downsampling.
    pub fn max_dimensions(&self) -> (u32, u32) {
        match self {
            Self::Item { image_type, .. } => match *image_type {
                "Backdrop" => (1280, 800),
                "Thumb" | "Banner" | "Logo" => (600, 400),
                _ => (400, 600),
            },
            Self::User { .. } => (96, 96),
            Self::Url { .. } => (1280, 800),
        }
    }
}
