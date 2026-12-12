use gtk::{
    glib,
    prelude::*,
    subclass::prelude::*,
};

use mutsumi::*;

mod imp {
    use std::cell::{
        Cell,
        RefCell,
    };

    use gtk::{
        glib,
        graphene,
        prelude::*,
        subclass::prelude::*,
    };

    use crate::ui::mpv::sink::MPVPlaySink;

    #[derive(Default, glib::Properties)]
    #[properties(wrapper_type = super::VideoScale)]
    pub struct VideoScale {
        #[property(get, set = Self::set_player, explicit_notify, nullable)]
        pub player: glib::WeakRef<MPVPlaySink>,

        pub is_dragging: Cell<bool>,
        pub heatmap: RefCell<Vec<f32>>,
        pub show_heatmap: Cell<bool>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for VideoScale {
        const NAME: &'static str = "VideoScale";
        type Type = super::VideoScale;
        type ParentType = gtk::Scale;
    }

    #[glib::derived_properties]
    impl ObjectImpl for VideoScale {
        fn constructed(&self) {
            self.parent_constructed();

            // new GestureClick with add_controller is doesn't work for connect_released
            //
            // so we need to iterate through the controllers to get the GestureClick
            // and then connect the signals
            let mut gesture = gtk::GestureClick::new();
            self.obj()
                .observe_controllers()
                .into_iter()
                .for_each(|collection| {
                    if let Ok(event) = collection
                        && event.type_() == gtk::GestureClick::static_type()
                    {
                        gesture = event.downcast::<gtk::GestureClick>().unwrap();
                    }
                });

            gesture.connect_pressed(glib::clone!(
                #[weak(rename_to = imp)]
                self,
                move |_, _, _, _| {
                    imp.on_click_pressed();
                }
            ));

            gesture.connect_released(glib::clone!(
                #[weak(rename_to = imp)]
                self,
                move |_, _, _, _| {
                    imp.on_click_released();
                }
            ));
        }
    }
    impl WidgetImpl for VideoScale {
        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            if self.show_heatmap.get() {
                let points = self.heatmap.borrow();
                if points.len() >= 2 {
                    let obj = self.obj();
                    let width = obj.width() as f64;
                    let height = obj.height() as f64;
                    if width > 16.0 && height > 4.0 {
                        let pad_x = 10.0;
                        let draw_w = (width - pad_x * 2.0).max(1.0);
                        let baseline_y = height * 0.55;
                        let max_peak_h = (height * 0.45).max(4.0);
                        let rect = graphene::Rect::new(0.0, 0.0, width as f32, height as f32);
                        let cr = snapshot.append_cairo(&rect);
                        let step = draw_w / (points.len() - 1) as f64;

                        cr.move_to(pad_x, baseline_y);
                        for (i, &val) in points.iter().enumerate() {
                            let x = pad_x + i as f64 * step;
                            let y = baseline_y - f64::from(val.clamp(0.0, 1.0)) * max_peak_h;
                            cr.line_to(x, y);
                        }
                        cr.line_to(pad_x + draw_w, baseline_y);
                        cr.close_path();
                        cr.set_source_rgba(0.68, 0.71, 0.98, 0.28);
                        let _ = cr.fill();

                        for (i, &val) in points.iter().enumerate() {
                            let x = pad_x + i as f64 * step;
                            let y = baseline_y - f64::from(val.clamp(0.0, 1.0)) * max_peak_h;
                            if i == 0 {
                                cr.move_to(x, y);
                            } else {
                                cr.line_to(x, y);
                            }
                        }
                        cr.set_source_rgba(0.68, 0.71, 0.98, 0.65);
                        cr.set_line_width(1.25);
                        let _ = cr.stroke();
                    }
                }
            }
            self.parent_snapshot(snapshot);
        }
    }
    impl RangeImpl for VideoScale {}
    impl ScaleImpl for VideoScale {}

    impl VideoScale {
        fn set_player(&self, player: Option<MPVPlaySink>) {
            if self.player.upgrade() == player {
                return;
            }
            self.player.set(player.as_ref());
        }

        fn on_click_pressed(&self) {
            self.is_dragging.set(true);
        }

        fn on_click_released(&self) {
            let obj = self.obj();
            self.on_seek_finished(obj.value());
            self.is_dragging.set(false);
        }

        fn on_seek_finished(&self, value: f64) {
            self.player.upgrade().unwrap().set_position(value);
        }
    }
}

glib::wrapper! {
    pub struct VideoScale(ObjectSubclass<imp::VideoScale>)
        @extends gtk::Widget, gtk::Scale, gtk::Range, @implements gtk::Accessible, gtk::Buildable, gtk::Orientable, gtk::ConstraintTarget;
}

impl Default for VideoScale {
    fn default() -> Self {
        Self::new()
    }
}

impl VideoScale {
    pub fn new() -> Self {
        glib::Object::builder().build()
    }

    pub fn update_position_callback(&self) -> glib::ControlFlow {
        let position = &self.player().unwrap().position();
        if *position > 0.0 {
            self.set_value(*position);
        }
        glib::ControlFlow::Continue
    }

    pub fn set_cache_end_time(&self, end_time: i64) {
        self.set_fill_level(end_time as f64);
    }

    pub fn reset_scale(&self) {
        self.set_value(0.0);
        self.set_fill_level(0.0);
        self.clear_danmaku_heatmap();
    }

    pub fn set_danmaku_heatmap(&self, points: Vec<f32>) {
        self.imp().heatmap.replace(points);
        self.queue_draw();
    }

    pub fn clear_danmaku_heatmap(&self) {
        self.imp().heatmap.borrow_mut().clear();
        self.queue_draw();
    }

    pub fn set_show_heatmap(&self, show: bool) {
        self.imp().show_heatmap.set(show);
        self.queue_draw();
    }

    pub fn is_dragging(&self) -> bool {
        self.imp().is_dragging.get()
    }

    pub fn set_chapter_list(&self, chapter_list: ChapterList) {
        self.clear_marks();

        for chapter in chapter_list {
            self.add_mark(chapter.time, gtk::PositionType::Top, None);
        }
    }
}
