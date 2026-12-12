#![allow(deprecated)]

use super::utils::GlobalToast;
use crate::{
    client::jellyfin_client::JELLYFIN_CLIENT,
    ui::{
        models::{
            SETTINGS,
            jellyfin_cache_path,
        },
        mpv::danmaku_client::{
            DanmakuApiSource,
            load_api_sources,
            save_api_sources,
        },
        provider::descriptor::{
            Descriptor,
            DescriptorType,
        },
    },
    utils::{
        resolve_picture_file,
        spawn,
        spawn_tokio,
    },
};
use adw::{
    prelude::*,
    subclass::prelude::*,
};
use gettextrs::gettext;
use gtk::{
    CompositeTemplate,
    gdk::{
        DragAction,
        RGBA,
    },
    gio,
    glib,
    template_callbacks,
};

mod imp {
    use std::cell::{
        Cell,
        OnceCell,
        RefCell,
    };

    use glib::subclass::InitializingObject;

    use crate::Window;

    use super::*;

    #[derive(Debug, Default, CompositeTemplate, glib::Properties)]
    #[template(resource = "/moe/tsuna/tsukimi/ui/account_settings.ui")]
    #[properties(wrapper_type = super::AccountSettings)]
    pub struct AccountSettings {
        #[property(get, set, construct_only)]
        pub window: OnceCell<Window>,
        #[template_child]
        pub password_entry: TemplateChild<adw::PasswordEntryRow>,
        #[template_child]
        pub password_second_entry: TemplateChild<adw::PasswordEntryRow>,
        #[template_child]
        pub sidebarcontrol: TemplateChild<adw::SwitchRow>,
        #[template_child]
        pub backgroundspinrow: TemplateChild<adw::SpinRow>,
        #[template_child]
        pub threadspinrow: TemplateChild<adw::SpinRow>,
        #[template_child]
        pub image_concurrency_spinrow: TemplateChild<adw::SpinRow>,
        #[template_child]
        pub app_language_comborow: TemplateChild<adw::ComboRow>,
        #[template_child]
        pub danmaku_enabled_switchrow: TemplateChild<adw::SwitchRow>,
        #[template_child]
        pub danmaku_heatmap_switchrow: TemplateChild<adw::SwitchRow>,
        #[template_child]
        pub danmaku_remember_switchrow: TemplateChild<adw::SwitchRow>,
        #[template_child]
        pub danmaku_ch_convert_comborow: TemplateChild<adw::ComboRow>,
        #[template_child]
        pub danmaku_with_related_switchrow: TemplateChild<adw::SwitchRow>,
        #[template_child]
        pub danmaku_scroll_rows_spinrow: TemplateChild<adw::SpinRow>,
        #[template_child]
        pub danmaku_top_rows_spinrow: TemplateChild<adw::SpinRow>,
        #[template_child]
        pub danmaku_bottom_rows_spinrow: TemplateChild<adw::SpinRow>,
        #[template_child]
        pub danmaku_font_size_spinrow: TemplateChild<adw::SpinRow>,
        #[template_child]
        pub danmaku_speed_spinrow: TemplateChild<adw::SpinRow>,
        #[template_child]
        pub danmaku_opacity_spinrow: TemplateChild<adw::SpinRow>,
        #[template_child]
        pub danmaku_merge_dup_switchrow: TemplateChild<adw::SwitchRow>,
        #[template_child]
        pub danmaku_prevent_overlap_switchrow: TemplateChild<adw::SwitchRow>,
        #[template_child]
        pub danmaku_blacklist_entryrow: TemplateChild<adw::EntryRow>,
        #[template_child]
        pub danmaku_api_listbox: TemplateChild<gtk::ListBox>,
        #[template_child]
        pub danmaku_api_name_entry: TemplateChild<adw::EntryRow>,
        #[template_child]
        pub danmaku_api_url_entry: TemplateChild<adw::EntryRow>,
        #[template_child]
        pub refresh_control: TemplateChild<adw::SwitchRow>,
        #[template_child]
        pub merge_resume_next_up_control: TemplateChild<adw::SwitchRow>,
        #[template_child]
        pub auto_skip_intro_outro_control: TemplateChild<adw::SwitchRow>,
        #[template_child]
        pub selectlastcontrol: TemplateChild<adw::SwitchRow>,
        #[template_child]
        pub text_display_group: TemplateChild<adw::ToggleGroup>,
        #[template_child]
        pub card_style_group: TemplateChild<adw::ToggleGroup>,
        #[template_child]
        pub custom_accent_color_control: TemplateChild<adw::SwitchRow>,
        #[template_child]
        pub backgroundblurspinrow: TemplateChild<adw::SpinRow>,
        #[template_child]
        pub backgroundblurcontrol: TemplateChild<adw::SwitchRow>,
        #[template_child]
        pub backgroundcontrol: TemplateChild<gtk::Switch>,
        #[template_child]
        pub color: TemplateChild<gtk::ColorDialogButton>,
        #[template_child]
        pub config_switchrow: TemplateChild<adw::SwitchRow>,
        #[template_child]
        pub bt2020control: TemplateChild<adw::SwitchRow>,

        #[template_child]
        pub preferred_audio_language_comborow: TemplateChild<adw::ComboRow>,
        #[template_child]
        pub preferred_subtitle_language_comborow: TemplateChild<adw::ComboRow>,

        #[template_child]
        pub preferred_version_subpage: TemplateChild<adw::NavigationPage>,
        #[template_child]
        pub add_version_preferences_dialog: TemplateChild<adw::Dialog>,

        #[template_child]
        pub descriptor_string_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub descriptor_regex_label: TemplateChild<gtk::Label>,

        #[template_child]
        pub descriptor_string_label_edit: TemplateChild<gtk::Label>,
        #[template_child]
        pub descriptor_regex_label_edit: TemplateChild<gtk::Label>,

        #[template_child]
        pub descriptor_type_comborow: TemplateChild<adw::ComboRow>,
        #[template_child]
        pub descriptor_entryrow: TemplateChild<adw::EntryRow>,

        #[template_child]
        pub descriptor_type_comborow_edit: TemplateChild<adw::ComboRow>,
        #[template_child]
        pub descriptor_entryrow_edit: TemplateChild<adw::EntryRow>,

        #[template_child]
        pub descriptors_listbox: TemplateChild<gtk::ListBox>,

        #[template_child]
        pub preferred_version_list_stack: TemplateChild<gtk::Stack>,

        #[template_child]
        pub edit_descriptor_dialog: TemplateChild<adw::Dialog>,

        #[template_child]
        pub avatar: TemplateChild<adw::Avatar>,

        #[template_child]
        pub folder_dialog: TemplateChild<gtk::FileDialog>,

        #[template_child]
        pub folder_button_content: TemplateChild<adw::ButtonContent>,

        pub now_editing_descriptor: RefCell<Option<Descriptor>>,

        pub descriptor_grab_x: Cell<f64>,
        pub descriptor_grab_y: Cell<f64>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AccountSettings {
        const NAME: &'static str = "AccountSettings";
        type Type = super::AccountSettings;
        type ParentType = adw::PreferencesWindow;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
            klass.bind_template_instance_callbacks();
            klass.install_action_async(
                "setting.clear",
                None,
                |set, _action, _parameter| async move {
                    set.cacheclear().await;
                },
            );
            klass.install_action_async(
                "setting.rootpic",
                None,
                |set, _action, _parameter| async move {
                    set.set_rootpic().await;
                },
            );
            klass.install_action(
                "setting.backgroundclear",
                None,
                move |set, _action, _parameter| {
                    set.clearpic();
                },
            );
            klass.install_action(
                "version.add-prefer",
                None,
                move |set, _action, _parameter| {
                    set.add_preferred_version();
                },
            );
            klass.install_action(
                "version.edit-prefer",
                None,
                move |set, _action, _parameter| {
                    set.edit_preferred_version();
                },
            );
        }

        fn instance_init(obj: &InitializingObject<Self>) {
            obj.init_template();
        }
    }

    #[glib::derived_properties]
    impl ObjectImpl for AccountSettings {
        fn constructed(&self) {
            self.parent_constructed();
            let obj = self.obj();
            obj.set_sidebar();
            obj.set_picopactiy();
            obj.set_pic();
            obj.set_color();
            obj.bind_settings();
            obj.setup_language_and_concurrency_settings();
            obj.setup_danmaku_settings();
            obj.refresh_danmaku_api_sources();
            obj.refersh_descriptors();
        }
    }

    impl WidgetImpl for AccountSettings {}
    impl WindowImpl for AccountSettings {}
    impl AdwWindowImpl for AccountSettings {}
    impl PreferencesWindowImpl for AccountSettings {}
}

glib::wrapper! {
    /// Preference Window to display preferences.
    pub struct AccountSettings(ObjectSubclass<imp::AccountSettings>)
    @extends gtk::ApplicationWindow, gtk::Window, gtk::Widget, adw::PreferencesWindow, adw::Window,
    @implements gio::ActionGroup, gio::ActionMap, gtk::Accessible, gtk::Buildable,
        gtk::ConstraintTarget, gtk::Native, gtk::Root, gtk::ShortcutManager;
}

#[template_callbacks]
impl AccountSettings {
    pub fn new(window: crate::Window) -> Self {
        glib::Object::builder().property("window", window).build()
    }

    #[template_callback]
    async fn on_change_password(&self, _button: gtk::Button) {
        let new_password = self.imp().password_entry.text();
        let new_password_second = self.imp().password_second_entry.text();
        if new_password.is_empty() || new_password_second.is_empty() {
            self.toast(gettext("Password cannot be empty!"));
            return;
        }
        if new_password != new_password_second {
            self.toast(gettext("Passwords do not match!"));
            return;
        }
        match spawn_tokio(async move { JELLYFIN_CLIENT.change_password(&new_password).await }).await
        {
            Ok(_) => {
                self.toast(gettext(
                    "Password changed successfully! Please login again.",
                ));
            }
            Err(e) => {
                self.toast(format!("{}: {}", gettext("Failed to change password"), e));
            }
        };
    }

    pub fn set_sidebar(&self) {
        let imp = self.imp();
        imp.sidebarcontrol.set_active(SETTINGS.overlay());
        imp.sidebarcontrol.connect_active_notify(glib::clone!(
            #[weak(rename_to = obj)]
            self,
            move |control| {
                let window = obj.window();
                window.overlay_sidebar(control.is_active());
                let _ = SETTINGS.set_overlay(control.is_active());
            }
        ));
    }

    pub fn set_color(&self) {
        let imp = self.imp();
        use std::str::FromStr;
        imp.color
            .set_rgba(&RGBA::from_str(&SETTINGS.accent_color_code()).unwrap());
        imp.color.connect_rgba_notify(move |control| {
            let _ = SETTINGS.set_accent_color_code(&control.rgba().to_string());
        });
    }

    pub async fn cacheclear(&self) {
        let path = jellyfin_cache_path().await;
        if path.exists() {
            std::fs::remove_dir_all(path).unwrap();
        }
        self.toast(gettext("Cache Cleared"))
    }

    pub async fn set_rootpic(&self) {
        let images_filter = gtk::FileFilter::new();
        images_filter.set_name(Some("Image"));
        images_filter.add_pixbuf_formats();
        let model = gio::ListStore::new::<gtk::FileFilter>();
        model.append(&images_filter);
        let window = self.window();
        let filedialog = gtk::FileDialog::builder()
            .modal(true)
            .title("Select a picture")
            .filters(&model)
            .build();
        match filedialog.open_future(Some(&window)).await {
            Ok(file) => {
                let file_path = file.path().unwrap().display().to_string();
                let _ = SETTINGS.set_root_pic(&file_path);
                window.set_rootpic(file);
            }
            Err(_) => self.toast(gettext("No file selected")),
        };
    }

    pub fn set_picopactiy(&self) {
        let imp = self.imp();
        imp.backgroundspinrow
            .set_value(SETTINGS.pic_opacity().into());
        imp.backgroundspinrow.connect_value_notify(glib::clone!(
            #[weak(rename_to = obj)]
            self,
            move |control| {
                let _ = SETTINGS.set_pic_opacity(control.value() as i32);
                let window = obj.window();
                window.set_picopacity(control.value() as i32);
            }
        ));
    }

    pub fn set_pic(&self) {
        let imp = self.imp();
        imp.backgroundcontrol
            .set_active(SETTINGS.background_enabled());
        imp.backgroundcontrol.connect_active_notify(glib::clone!(
            #[weak(rename_to = obj)]
            self,
            move |control| {
                let _ = SETTINGS.set_background_enabled(control.is_active());
                if !control.is_active() {
                    let window = obj.window();
                    window.clear_pic();
                }
            }
        ));
    }

    pub fn clearpic(&self) {
        glib::spawn_future_local(glib::clone!(
            #[weak(rename_to = obj)]
            self,
            async move {
                let window = obj.window();
                window.clear_pic();
            }
        ));
        let _ = SETTINGS.set_root_pic("");
    }

    pub fn bind_settings(&self) {
        let imp = self.imp();
        SETTINGS
            .bind("is-blurenabled", &imp.backgroundblurcontrol.get(), "active")
            .build();
        SETTINGS
            .bind("pic-blur", &imp.backgroundblurspinrow.get(), "value")
            .build();
        SETTINGS
            .bind("mpv-config", &imp.config_switchrow.get(), "active")
            .build();
        SETTINGS
            .bind("is-rec2100-pq-enabled", &imp.bt2020control.get(), "active")
            .build();
        SETTINGS
            .bind(
                "mpv-audio-preferred-lang",
                &imp.preferred_audio_language_comborow.get(),
                "selected",
            )
            .build();
        SETTINGS
            .bind(
                "mpv-subtitle-preferred-lang",
                &imp.preferred_subtitle_language_comborow.get(),
                "selected",
            )
            .build();
        let renderer_action_group = gio::SimpleActionGroup::new();
        let renderer_action = gio::ActionEntry::builder("renderer")
            .parameter_type(Some(&i32::static_variant_type()))
            .state(SETTINGS.mpv_renderer().to_variant())
            .activate(|_, action, parameter| {
                let renderer = parameter
                    .expect("Could not get renderer parameter.")
                    .get::<i32>()
                    .expect("The renderer parameter must be an i32.");
                SETTINGS.set_mpv_renderer(renderer).unwrap();
                action.set_state(&renderer.to_variant());
            })
            .build();
        renderer_action_group.add_action_entries([renderer_action]);
        self.insert_action_group("settings", Some(&renderer_action_group));

        SETTINGS
            .bind(
                "is-auto-select-server",
                &imp.selectlastcontrol.get(),
                "active",
            )
            .build();
        SETTINGS
            .bind(
                "use-custom-accent-color",
                &imp.custom_accent_color_control.get(),
                "active",
            )
            .build();

        imp.text_display_group
            .set_active_name(Some(SETTINGS.item_text_display().as_str()));
        imp.card_style_group
            .set_active_name(Some(SETTINGS.item_card_style().as_str()));
        imp.text_display_group.connect_active_name_notify(|group| {
            if let Some(active_name) = group.active_name() {
                let _ = SETTINGS.set_item_text_display(&active_name);
            }
        });
        imp.card_style_group.connect_active_name_notify(|group| {
            if let Some(active_name) = group.active_name() {
                let _ = SETTINGS.set_item_card_style(&active_name);
            }
        });
        SETTINGS
            .bind("use-custom-accent-color", &imp.color.get(), "sensitive")
            .build();
        SETTINGS
            .bind("mpv-config-path", &imp.folder_button_content.get(), "label")
            .build();
        SETTINGS
            .bind("threads", &imp.threadspinrow.get(), "value")
            .build();
        SETTINGS
            .bind("is-refresh", &imp.refresh_control.get(), "active")
            .build();
        SETTINGS
            .bind(
                "merge-resume-and-next-up",
                &imp.merge_resume_next_up_control.get(),
                "active",
            )
            .build();
        SETTINGS
            .bind(
                "auto-skip-intro-outro",
                &imp.auto_skip_intro_outro_control.get(),
                "active",
            )
            .build();

        if JELLYFIN_CLIENT.session().account.user_id.is_empty() {
            return;
        }

        spawn(glib::clone!(
            #[weak(rename_to = obj)]
            self,
            async move {
                let source =
                    spawn_tokio(async move { JELLYFIN_CLIENT.get_user_avatar_source().await })
                        .await;
                let source = match source {
                    Ok(source) => source,
                    Err(e) => {
                        obj.toast(e.to_string());
                        return;
                    }
                };
                if let Some(source) = source
                    && let Ok(avatar) = resolve_picture_file(source).await
                    && let Ok(texture) = gtk::gdk::Texture::from_file(&avatar)
                {
                    obj.imp().avatar.set_custom_image(Some(&texture));
                }
            }
        ));
    }

    #[template_callback]
    fn preferred_subpage_activated_cb(&self) {
        let subpage = self.imp().preferred_version_subpage.get();
        self.push_subpage(&subpage);
    }

    #[template_callback]
    fn preferred_add_button_cb(&self) {
        let imp = self.imp();
        let dialog = imp.add_version_preferences_dialog.get();

        // Reset the dialog
        imp.descriptor_entryrow.set_text("");

        dialog.present(Some(self));
    }

    #[template_callback]
    pub fn on_mpvsub_font_dialog_button(
        &self, _param: glib::ParamSpec, button: gtk::FontDialogButton,
    ) {
        let font_desc = button.font_desc().unwrap();
        let _ = SETTINGS.set_mpv_subtitle_font(gtk::pango::FontDescription::to_string(&font_desc));
    }

    #[template_callback]
    async fn dir_cb(&self, _button: gtk::Button) {
        if let Ok(file) = self
            .imp()
            .folder_dialog
            .select_folder_future(Some(self))
            .await
        {
            self.imp().folder_button_content.set_label(
                &file
                    .path()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or("None".into()),
            );
        }
    }

    #[template_callback]
    fn on_descriptor_type_changed_comborow(&self, _param: glib::ParamSpec, combo: adw::ComboRow) {
        match combo.selected() {
            0 => {
                self.imp().descriptor_string_label.set_visible(true);
                self.imp().descriptor_regex_label.set_visible(false);
            }
            1 => {
                self.imp().descriptor_string_label.set_visible(false);
                self.imp().descriptor_regex_label.set_visible(true);
            }
            _ => unreachable!(),
        }
    }

    #[template_callback]
    fn on_descriptor_type_changed_comborow_edit(
        &self, _param: glib::ParamSpec, combo: adw::ComboRow,
    ) {
        match combo.selected() {
            0 => {
                self.imp().descriptor_string_label_edit.set_visible(true);
                self.imp().descriptor_regex_label_edit.set_visible(false);
            }
            1 => {
                self.imp().descriptor_string_label_edit.set_visible(false);
                self.imp().descriptor_regex_label_edit.set_visible(true);
            }
            _ => unreachable!(),
        }
    }

    pub fn add_preferred_version(&self) {
        let imp = self.imp();
        let descriptor = match imp.descriptor_type_comborow.selected() {
            0 => {
                let descriptor_content = imp.descriptor_entryrow.text();
                if descriptor_content.is_empty() {
                    self.toast(gettext("Descriptor cannot be empty!"));
                    return;
                }

                Descriptor::new(descriptor_content.to_string(), DescriptorType::String)
            }
            1 => {
                let descriptor_content = imp.descriptor_entryrow.text();
                if descriptor_content.is_empty() {
                    self.toast(gettext("Descriptor cannot be empty!"));
                    return;
                }
                match regex::Regex::new(&descriptor_content) {
                    Ok(_) => {}
                    Err(e) => self.toast(format!("{}: {}", gettext("Invalid regex"), e)),
                }

                Descriptor::new(descriptor_content.to_string(), DescriptorType::Regex)
            }
            _ => unreachable!(),
        };

        SETTINGS
            .add_preferred_version_descriptor(descriptor)
            .expect("Failed to add descriptor");
        self.refersh_descriptors();

        imp.add_version_preferences_dialog.close();
    }

    pub fn edit_preferred_version(&self) {
        let imp = self.imp();

        let old_descriptor = imp
            .now_editing_descriptor
            .borrow()
            .to_owned()
            .expect("No descriptor to edit");

        let descriptor = match imp.descriptor_type_comborow_edit.selected() {
            0 => {
                let descriptor_content = imp.descriptor_entryrow_edit.text();
                if descriptor_content.is_empty() {
                    self.toast(gettext("Descriptor cannot be empty!"));
                    return;
                }

                Descriptor::new(descriptor_content.to_string(), DescriptorType::String)
            }
            1 => {
                let descriptor_content = imp.descriptor_entryrow_edit.text();
                if descriptor_content.is_empty() {
                    self.toast(gettext("Descriptor cannot be empty!"));
                    return;
                }
                match regex::Regex::new(&descriptor_content) {
                    Ok(_) => {}
                    Err(e) => self.toast(format!("{}: {}", gettext("Invalid regex"), e)),
                }

                Descriptor::new(descriptor_content.to_string(), DescriptorType::Regex)
            }
            _ => unreachable!(),
        };

        SETTINGS
            .edit_preferred_version_descriptor(old_descriptor, descriptor)
            .expect("Failed to edit descriptor");
        self.refersh_descriptors();

        imp.edit_descriptor_dialog.close();
    }

    fn refersh_descriptors(&self) {
        let imp = self.imp();
        let group = imp.descriptors_listbox.get();
        let descriptors = SETTINGS.preferred_version_descriptors();

        if descriptors.is_empty() {
            imp.preferred_version_list_stack
                .set_visible_child_name("empty");
            return;
        } else {
            imp.preferred_version_list_stack
                .set_visible_child_name("list");
        }

        group.remove_all();

        for (index, descriptor) in descriptors.iter().enumerate() {
            let row = adw::ActionRow::builder()
                .subtitle(descriptor.type_.to_string())
                .title(&descriptor.content)
                .activatable(true)
                .build();

            let edit_button = gtk::Button::builder()
                .icon_name("document-edit-symbolic")
                .valign(gtk::Align::Center)
                .css_classes(["flat"])
                .build();

            edit_button.connect_clicked(glib::clone!(
                #[weak(rename_to = obj)]
                self,
                #[strong]
                descriptor,
                move |_| {
                    let dialog = obj.imp().edit_descriptor_dialog.get();
                    let imp = obj.imp();

                    imp.descriptor_entryrow_edit.set_text(&descriptor.content);
                    match descriptor.type_ {
                        DescriptorType::String => {
                            imp.descriptor_type_comborow_edit.set_selected(0);
                        }
                        DescriptorType::Regex => {
                            imp.descriptor_type_comborow_edit.set_selected(1);
                        }
                    }

                    imp.now_editing_descriptor
                        .replace(Some(descriptor.to_owned()));
                    dialog.present(Some(&obj));
                }
            ));

            let delete_button = gtk::Button::builder()
                .icon_name("user-trash-symbolic")
                .valign(gtk::Align::Center)
                .css_classes(["flat"])
                .build();

            delete_button.connect_clicked(glib::clone!(
                #[weak(rename_to = obj)]
                self,
                #[strong]
                descriptor,
                move |_| {
                    SETTINGS
                        .remove_preferred_version_descriptor(descriptor.to_owned())
                        .expect("Failed to remove descriptor");
                    obj.refersh_descriptors();
                }
            ));

            let prefix_image = gtk::Image::builder()
                .icon_name("list-drag-handle-symbolic")
                .build();

            row.add_suffix(&edit_button);
            row.add_suffix(&delete_button);
            row.add_prefix(&prefix_image);

            let drag_source = gtk::DragSource::builder()
                .name("descriptor-drag-format")
                .actions(DragAction::MOVE)
                .build();

            drag_source.connect_prepare(glib::clone!(
                #[weak(rename_to = obj)]
                self,
                #[weak(rename_to = widget)]
                row,
                #[strong]
                descriptor,
                #[upgrade_or]
                None,
                move |drag_context, _x, _y| {
                    obj.imp().descriptors_listbox.drag_highlight_row(&widget);
                    let icon = gtk::WidgetPaintable::new(Some(&widget));
                    drag_context.set_icon(Some(&icon), 0, 0);
                    let object = glib::BoxedAnyObject::new(descriptor.to_owned());
                    Some(gtk::gdk::ContentProvider::for_value(&object.to_value()))
                }
            ));

            let drop_target = gtk::DropTarget::builder()
                .name("descriptor-drag-format")
                .propagation_phase(gtk::PropagationPhase::Capture)
                .actions(gtk::gdk::DragAction::MOVE)
                .build();

            drop_target.set_types(&[glib::BoxedAnyObject::static_type()]);

            drop_target.connect_drop(glib::clone!(
                #[weak(rename_to = obj)]
                self,
                #[strong]
                descriptor,
                #[upgrade_or]
                false,
                move |_drop_target, value, _y, _data| {
                    let lr_descriptor = value
                        .get::<glib::BoxedAnyObject>()
                        .expect("Failed to get descriptor from drop data");
                    let lr_descriptor: std::cell::Ref<Descriptor> = lr_descriptor.borrow();

                    if descriptor == *lr_descriptor {
                        return false;
                    }

                    let mut descriptors = SETTINGS.preferred_version_descriptors();
                    let lr_index = descriptors
                        .iter()
                        .position(|d| *d == *lr_descriptor)
                        .unwrap();
                    descriptors.remove(lr_index);
                    descriptors.insert(index, lr_descriptor.to_owned());
                    let _ = SETTINGS.set_preferred_version_descriptors(descriptors);
                    obj.refersh_descriptors();

                    true
                }
            ));

            row.add_controller(drag_source);
            row.add_controller(drop_target);

            group.append(&row);
        }
    }

    fn setup_language_and_concurrency_settings(&self) {
        let imp = self.imp();

        let current_lang = SETTINGS.app_language();
        let selected_idx = match current_lang.as_str() {
            "zh_CN" => 1,
            "zh_Hant" => 2,
            "en" => 3,
            "ja" => 4,
            _ => 0,
        };
        imp.app_language_comborow.set_selected(selected_idx);
        imp.app_language_comborow.connect_selected_notify(glib::clone!(
            #[weak(rename_to = obj)]
            self,
            move |combo| {
                let code = match combo.selected() {
                    1 => "zh_CN",
                    2 => "zh_Hant",
                    3 => "en",
                    4 => "ja",
                    _ => "",
                };
                if SETTINGS.app_language() != code {
                    let _ = SETTINGS.set_app_language(code);
                    obj.toast(gettext(
                        "Language updated. Please restart Tsukimi to take effect.",
                    ));
                }
            }
        ));

        imp.image_concurrency_spinrow
            .set_value(f64::from(SETTINGS.image_concurrency().clamp(1, 12)));
        imp.image_concurrency_spinrow
            .connect_value_notify(|spin| {
                let value = spin.value().round().clamp(1.0, 12.0) as i32;
                let _ = SETTINGS.set_image_concurrency(value);
                JELLYFIN_CLIENT.set_image_concurrency(value as usize);
            });
    }

    fn setup_danmaku_settings(&self) {
        let imp = self.imp();

        SETTINGS.bind_mpv_danmaku_enabled(&imp.danmaku_enabled_switchrow.get(), "active");
        SETTINGS.bind_mpv_danmaku_show_heatmap(&imp.danmaku_heatmap_switchrow.get(), "active");
        SETTINGS.bind_mpv_danmaku_remember_manual(&imp.danmaku_remember_switchrow.get(), "active");
        SETTINGS.bind_mpv_danmaku_with_related(&imp.danmaku_with_related_switchrow.get(), "active");
        SETTINGS.bind_mpv_danmaku_scroll_max_rows(&imp.danmaku_scroll_rows_spinrow.get(), "value");
        SETTINGS.bind_mpv_danmaku_top_max_rows(&imp.danmaku_top_rows_spinrow.get(), "value");
        SETTINGS.bind_mpv_danmaku_bottom_max_rows(&imp.danmaku_bottom_rows_spinrow.get(), "value");
        SETTINGS.bind_mpv_danmaku_font_size(&imp.danmaku_font_size_spinrow.get(), "value");
        SETTINGS.bind_mpv_danmaku_speed_factor(&imp.danmaku_speed_spinrow.get(), "value");
        SETTINGS.bind_mpv_danmaku_opacity(&imp.danmaku_opacity_spinrow.get(), "value");
        SETTINGS.bind_mpv_danmaku_merge_duplicate(&imp.danmaku_merge_dup_switchrow.get(), "active");
        SETTINGS.bind_mpv_danmaku_prevent_overlap(
            &imp.danmaku_prevent_overlap_switchrow.get(),
            "active",
        );

        let ch_convert = SETTINGS.mpv_danmaku_ch_convert().clamp(0, 2) as u32;
        imp.danmaku_ch_convert_comborow.set_selected(ch_convert);
        imp.danmaku_ch_convert_comborow
            .connect_selected_notify(|combo| {
                let _ = SETTINGS.set_mpv_danmaku_ch_convert(combo.selected().min(2) as i32);
            });

        imp.danmaku_blacklist_entryrow
            .set_text(&SETTINGS.mpv_danmaku_blacklist_words());
        imp.danmaku_blacklist_entryrow.connect_apply(glib::clone!(
            #[weak(rename_to = obj)]
            self,
            move |entry| {
                let _ = SETTINGS.set_mpv_danmaku_blacklist_words(entry.text().as_str());
                obj.toast(gettext("Danmaku blacklist saved"));
            }
        ));
    }

    #[template_callback]
    fn on_add_danmaku_api(&self) {
        let imp = self.imp();
        let name = imp.danmaku_api_name_entry.text().to_string();
        let url = imp.danmaku_api_url_entry.text().trim().to_string();
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            self.toast(gettext("API URL must start with http:// or https://"));
            return;
        }

        let mut sources = load_api_sources();
        sources.push(DanmakuApiSource::custom(name, url));
        if let Err(err) = save_api_sources(&sources) {
            self.toast(format!("{}: {err}", gettext("Failed to save API source")));
            return;
        }

        imp.danmaku_api_name_entry.set_text("");
        imp.danmaku_api_url_entry.set_text("");
        self.refresh_danmaku_api_sources();
        self.toast(gettext("Danmaku API added"));
    }

    fn refresh_danmaku_api_sources(&self) {
        let listbox = self.imp().danmaku_api_listbox.get();
        while let Some(child) = listbox.first_child() {
            listbox.remove(&child);
        }

        let sources = load_api_sources();
        let total = sources.len();
        for (index, source) in sources.into_iter().enumerate() {
            let row = adw::ActionRow::builder()
                .title(&source.name)
                .subtitle(&source.base_url)
                .build();

            let enable_switch = gtk::Switch::builder()
                .active(source.enabled)
                .valign(gtk::Align::Center)
                .build();
            enable_switch.connect_active_notify(move |sw| {
                let mut list = load_api_sources();
                if let Some(item) = list.get_mut(index) {
                    item.enabled = sw.is_active();
                    let _ = save_api_sources(&list);
                }
            });
            row.add_suffix(&enable_switch);

            let up_btn = gtk::Button::builder()
                .icon_name("go-up-symbolic")
                .valign(gtk::Align::Center)
                .sensitive(index > 0)
                .build();
            up_btn.add_css_class("flat");
            up_btn.connect_clicked(glib::clone!(
                #[weak(rename_to = obj)]
                self,
                move |_| {
                    let mut list = load_api_sources();
                    if index > 0 && index < list.len() {
                        list.swap(index - 1, index);
                        let _ = save_api_sources(&list);
                        obj.refresh_danmaku_api_sources();
                    }
                }
            ));
            row.add_suffix(&up_btn);

            let down_btn = gtk::Button::builder()
                .icon_name("go-down-symbolic")
                .valign(gtk::Align::Center)
                .sensitive(index + 1 < total)
                .build();
            down_btn.add_css_class("flat");
            down_btn.connect_clicked(glib::clone!(
                #[weak(rename_to = obj)]
                self,
                move |_| {
                    let mut list = load_api_sources();
                    if index + 1 < list.len() {
                        list.swap(index, index + 1);
                        let _ = save_api_sources(&list);
                        obj.refresh_danmaku_api_sources();
                    }
                }
            ));
            row.add_suffix(&down_btn);

            if !source.is_official {
                let del_btn = gtk::Button::builder()
                    .icon_name("user-trash-symbolic")
                    .valign(gtk::Align::Center)
                    .build();
                del_btn.add_css_class("flat");
                del_btn.add_css_class("destructive-action");
                del_btn.connect_clicked(glib::clone!(
                    #[weak(rename_to = obj)]
                    self,
                    move |_| {
                        let mut list = load_api_sources();
                        if index < list.len() {
                            list.remove(index);
                            let _ = save_api_sources(&list);
                            obj.refresh_danmaku_api_sources();
                        }
                    }
                ));
                row.add_suffix(&del_btn);
            }

            listbox.append(&row);
        }
    }
}
