//! macOS 定制原生菜单（票 169 S5）：完整保留 Tauri 默认菜单结构与预设项，
//! 仅将 Edit 子菜单的 Undo / Redo 替换为自定义菜单项，使 ⌘Z / ⇧⌘Z 经由
//! `durio-edit-history` 事件投递到前端，由 Monaco 或原生输入框各自按焦点处理。
use serde::Serialize;
use tauri::menu::{
    AboutMetadata, HELP_SUBMENU_ID, IsMenuItem, Menu, MenuEvent, MenuItem, MenuItemKind,
    PredefinedMenuItem, Submenu, WINDOW_SUBMENU_ID,
};
use tauri::{AppHandle, Emitter, Manager, Runtime};

pub const EVENT_EDIT_HISTORY: &str = "durio-edit-history";
pub const MENU_ID_UNDO: &str = "durio.edit.undo";
pub const MENU_ID_REDO: &str = "durio.edit.redo";
pub const ACCEL_UNDO: &str = "CmdOrCtrl+Z";
pub const ACCEL_REDO: &str = "CmdOrCtrl+Shift+Z";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum EditHistoryAction {
    Undo,
    Redo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct EditHistoryEvent {
    pub action: EditHistoryAction,
}

pub fn map_menu_id(id: &str) -> Option<EditHistoryAction> {
    match id {
        MENU_ID_UNDO => Some(EditHistoryAction::Undo),
        MENU_ID_REDO => Some(EditHistoryAction::Redo),
        _ => None,
    }
}

pub fn dispatch_menu_event(
    menu_id: &str,
    main_focused: bool,
    emit: impl FnOnce(&str, EditHistoryEvent),
) -> bool {
    if !main_focused {
        return false;
    }
    let Some(action) = map_menu_id(menu_id) else {
        return false;
    };
    emit(EVENT_EDIT_HISTORY, EditHistoryEvent { action });
    true
}

fn is_window_focused<E>(focused: Result<bool, E>) -> bool {
    focused.unwrap_or(false)
}

pub fn handle_event<R: Runtime>(app: &AppHandle<R>, event: MenuEvent) {
    let focused = app
        .get_webview_window("main")
        .is_some_and(|window| is_window_focused(window.is_focused()));
    let _ = dispatch_menu_event(event.id().as_ref(), focused, |name, payload| {
        let _ = app.emit_to("main", name, payload);
    });
}

fn about_metadata<R: Runtime>(app: &AppHandle<R>) -> AboutMetadata<'static> {
    let pkg_info = app.package_info();
    let config = app.config();
    AboutMetadata {
        name: Some(pkg_info.name.clone()),
        version: Some(pkg_info.version.to_string()),
        copyright: config.bundle.copyright.clone(),
        authors: config.bundle.publisher.clone().map(|p| vec![p]),
        ..Default::default()
    }
}

trait MenuFactory {
    type Item;
    type Submenu;
    type Menu;
    type Error;

    fn custom_item(
        &self,
        id: &str,
        text: &str,
        accelerator: Option<&str>,
    ) -> Result<Self::Item, Self::Error>;
    fn about(&self) -> Result<Self::Item, Self::Error>;
    fn separator(&self) -> Result<Self::Item, Self::Error>;
    #[cfg(target_os = "macos")]
    fn services(&self) -> Result<Self::Item, Self::Error>;
    #[cfg(target_os = "macos")]
    fn hide(&self) -> Result<Self::Item, Self::Error>;
    #[cfg(target_os = "macos")]
    fn hide_others(&self) -> Result<Self::Item, Self::Error>;
    fn quit(&self) -> Result<Self::Item, Self::Error>;
    fn close_window(&self) -> Result<Self::Item, Self::Error>;
    fn cut(&self) -> Result<Self::Item, Self::Error>;
    fn copy(&self) -> Result<Self::Item, Self::Error>;
    fn paste(&self) -> Result<Self::Item, Self::Error>;
    fn select_all(&self) -> Result<Self::Item, Self::Error>;
    #[cfg(target_os = "macos")]
    fn fullscreen(&self) -> Result<Self::Item, Self::Error>;
    fn minimize(&self) -> Result<Self::Item, Self::Error>;
    fn maximize(&self) -> Result<Self::Item, Self::Error>;
    fn submenu(&self, title: &str, items: &[Self::Item]) -> Result<Self::Submenu, Self::Error>;
    fn submenu_with_id(
        &self,
        id: &str,
        title: &str,
        items: &[Self::Item],
    ) -> Result<Self::Submenu, Self::Error>;
    fn menu(&self, submenus: &[Self::Submenu]) -> Result<Self::Menu, Self::Error>;
}

struct TauriMenuFactory<'a, R: Runtime> {
    app: &'a AppHandle<R>,
}

impl<'a, R: Runtime> TauriMenuFactory<'a, R> {
    fn new(app: &'a AppHandle<R>) -> Self {
        Self { app }
    }
}

impl<R: Runtime> MenuFactory for TauriMenuFactory<'_, R> {
    type Item = MenuItemKind<R>;
    type Submenu = Submenu<R>;
    type Menu = Menu<R>;
    type Error = tauri::Error;

    fn custom_item(
        &self,
        id: &str,
        text: &str,
        accelerator: Option<&str>,
    ) -> tauri::Result<Self::Item> {
        MenuItem::with_id(self.app, id, text, true, accelerator).map(|item| item.kind())
    }

    fn about(&self) -> tauri::Result<Self::Item> {
        PredefinedMenuItem::about(self.app, None, Some(about_metadata(self.app)))
            .map(|item| item.kind())
    }

    fn separator(&self) -> tauri::Result<Self::Item> {
        PredefinedMenuItem::separator(self.app).map(|item| item.kind())
    }

    #[cfg(target_os = "macos")]
    fn services(&self) -> tauri::Result<Self::Item> {
        PredefinedMenuItem::services(self.app, None).map(|item| item.kind())
    }

    #[cfg(target_os = "macos")]
    fn hide(&self) -> tauri::Result<Self::Item> {
        PredefinedMenuItem::hide(self.app, None).map(|item| item.kind())
    }

    #[cfg(target_os = "macos")]
    fn hide_others(&self) -> tauri::Result<Self::Item> {
        PredefinedMenuItem::hide_others(self.app, None).map(|item| item.kind())
    }

    fn quit(&self) -> tauri::Result<Self::Item> {
        PredefinedMenuItem::quit(self.app, None).map(|item| item.kind())
    }

    fn close_window(&self) -> tauri::Result<Self::Item> {
        PredefinedMenuItem::close_window(self.app, None).map(|item| item.kind())
    }

    fn cut(&self) -> tauri::Result<Self::Item> {
        PredefinedMenuItem::cut(self.app, None).map(|item| item.kind())
    }

    fn copy(&self) -> tauri::Result<Self::Item> {
        PredefinedMenuItem::copy(self.app, None).map(|item| item.kind())
    }

    fn paste(&self) -> tauri::Result<Self::Item> {
        PredefinedMenuItem::paste(self.app, None).map(|item| item.kind())
    }

    fn select_all(&self) -> tauri::Result<Self::Item> {
        PredefinedMenuItem::select_all(self.app, None).map(|item| item.kind())
    }

    #[cfg(target_os = "macos")]
    fn fullscreen(&self) -> tauri::Result<Self::Item> {
        PredefinedMenuItem::fullscreen(self.app, None).map(|item| item.kind())
    }

    fn minimize(&self) -> tauri::Result<Self::Item> {
        PredefinedMenuItem::minimize(self.app, None).map(|item| item.kind())
    }

    fn maximize(&self) -> tauri::Result<Self::Item> {
        PredefinedMenuItem::maximize(self.app, None).map(|item| item.kind())
    }

    fn submenu(&self, title: &str, items: &[Self::Item]) -> tauri::Result<Self::Submenu> {
        Submenu::with_items(self.app, title, true, &as_menu_refs(items))
    }

    fn submenu_with_id(
        &self,
        id: &str,
        title: &str,
        items: &[Self::Item],
    ) -> tauri::Result<Self::Submenu> {
        Submenu::with_id_and_items(self.app, id, title, true, &as_menu_refs(items))
    }

    fn menu(&self, submenus: &[Self::Submenu]) -> tauri::Result<Self::Menu> {
        Menu::with_items(self.app, &as_menu_refs(submenus))
    }
}

fn as_menu_refs<R: Runtime, T: IsMenuItem<R>>(items: &[T]) -> Vec<&dyn IsMenuItem<R>> {
    items
        .iter()
        .map(|item| item as &dyn IsMenuItem<R>)
        .collect()
}

fn collect_submenu<F: MenuFactory, const N: usize>(
    factory: &F,
    id: Option<&str>,
    title: &str,
    results: [Result<F::Item, F::Error>; N],
) -> Result<F::Submenu, F::Error> {
    let items: Vec<F::Item> = results.into_iter().collect::<Result<Vec<_>, _>>()?;
    match id {
        Some(id) => factory.submenu_with_id(id, title, &items),
        None => factory.submenu(title, &items),
    }
}

#[cfg(target_os = "macos")]
fn build_app_submenu<F: MenuFactory>(factory: &F, app_name: &str) -> Result<F::Submenu, F::Error> {
    collect_submenu(
        factory,
        None,
        app_name,
        [
            factory.about(),
            factory.separator(),
            factory.services(),
            factory.separator(),
            factory.hide(),
            factory.hide_others(),
            factory.separator(),
            factory.quit(),
        ],
    )
}

#[cfg(not(any(
    target_os = "linux",
    target_os = "dragonfly",
    target_os = "freebsd",
    target_os = "netbsd",
    target_os = "openbsd"
)))]
fn build_file_submenu<F: MenuFactory>(factory: &F) -> Result<F::Submenu, F::Error> {
    collect_submenu(
        factory,
        None,
        "File",
        [
            factory.close_window(),
            #[cfg(not(target_os = "macos"))]
            factory.quit(),
        ],
    )
}

fn build_edit_submenu<F: MenuFactory>(factory: &F) -> Result<F::Submenu, F::Error> {
    collect_submenu(
        factory,
        None,
        "Edit",
        [
            factory.custom_item(MENU_ID_UNDO, "Undo", Some(ACCEL_UNDO)),
            factory.custom_item(MENU_ID_REDO, "Redo", Some(ACCEL_REDO)),
            factory.separator(),
            factory.cut(),
            factory.copy(),
            factory.paste(),
            factory.select_all(),
        ],
    )
}

#[cfg(target_os = "macos")]
fn build_view_submenu<F: MenuFactory>(factory: &F) -> Result<F::Submenu, F::Error> {
    collect_submenu(factory, None, "View", [factory.fullscreen()])
}

fn build_window_submenu<F: MenuFactory>(factory: &F) -> Result<F::Submenu, F::Error> {
    collect_submenu(
        factory,
        Some(WINDOW_SUBMENU_ID),
        "Window",
        [
            factory.minimize(),
            factory.maximize(),
            #[cfg(target_os = "macos")]
            factory.separator(),
            factory.close_window(),
        ],
    )
}

fn build_help_submenu<F: MenuFactory>(factory: &F) -> Result<F::Submenu, F::Error> {
    collect_submenu(
        factory,
        Some(HELP_SUBMENU_ID),
        "Help",
        [
            #[cfg(not(target_os = "macos"))]
            factory.about(),
        ],
    )
}

fn build_menu<F: MenuFactory>(factory: &F, app_name: &str) -> Result<F::Menu, F::Error> {
    let submenus = [
        #[cfg(target_os = "macos")]
        build_app_submenu(factory, app_name),
        #[cfg(not(any(
            target_os = "linux",
            target_os = "dragonfly",
            target_os = "freebsd",
            target_os = "netbsd",
            target_os = "openbsd"
        )))]
        build_file_submenu(factory),
        build_edit_submenu(factory),
        #[cfg(target_os = "macos")]
        build_view_submenu(factory),
        build_window_submenu(factory),
        build_help_submenu(factory),
    ]
    .into_iter()
    .collect::<Result<Vec<_>, _>>()?;
    factory.menu(&submenus)
}

pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let factory = TauriMenuFactory::new(app);
    build_menu(&factory, &app.package_info().name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum FakeItem {
        Custom {
            id: String,
            text: String,
            accelerator: Option<String>,
        },
        About,
        Separator,
        Services,
        Hide,
        HideOthers,
        Quit,
        CloseWindow,
        Cut,
        Copy,
        Paste,
        SelectAll,
        Fullscreen,
        Minimize,
        Maximize,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    struct FakeSubmenu {
        id: Option<String>,
        title: String,
        items: Vec<FakeItem>,
    }

    #[derive(Default)]
    struct FakeMenuFactory {
        fail_on: Option<&'static str>,
    }

    impl FakeMenuFactory {
        fn check(&self, step: &'static str) -> Result<(), &'static str> {
            if self.fail_on == Some(step) {
                Err(step)
            } else {
                Ok(())
            }
        }
    }

    impl MenuFactory for FakeMenuFactory {
        type Item = FakeItem;
        type Submenu = FakeSubmenu;
        type Menu = Vec<FakeSubmenu>;
        type Error = &'static str;

        fn custom_item(
            &self,
            id: &str,
            text: &str,
            accelerator: Option<&str>,
        ) -> Result<Self::Item, Self::Error> {
            self.check("custom_item")?;
            Ok(FakeItem::Custom {
                id: id.to_owned(),
                text: text.to_owned(),
                accelerator: accelerator.map(str::to_owned),
            })
        }

        fn about(&self) -> Result<Self::Item, Self::Error> {
            self.check("about")?;
            Ok(FakeItem::About)
        }

        fn separator(&self) -> Result<Self::Item, Self::Error> {
            self.check("separator")?;
            Ok(FakeItem::Separator)
        }

        #[cfg(target_os = "macos")]
        fn services(&self) -> Result<Self::Item, Self::Error> {
            self.check("services")?;
            Ok(FakeItem::Services)
        }

        #[cfg(target_os = "macos")]
        fn hide(&self) -> Result<Self::Item, Self::Error> {
            self.check("hide")?;
            Ok(FakeItem::Hide)
        }

        #[cfg(target_os = "macos")]
        fn hide_others(&self) -> Result<Self::Item, Self::Error> {
            self.check("hide_others")?;
            Ok(FakeItem::HideOthers)
        }

        fn quit(&self) -> Result<Self::Item, Self::Error> {
            self.check("quit")?;
            Ok(FakeItem::Quit)
        }

        fn close_window(&self) -> Result<Self::Item, Self::Error> {
            self.check("close_window")?;
            Ok(FakeItem::CloseWindow)
        }

        fn cut(&self) -> Result<Self::Item, Self::Error> {
            self.check("cut")?;
            Ok(FakeItem::Cut)
        }

        fn copy(&self) -> Result<Self::Item, Self::Error> {
            self.check("copy")?;
            Ok(FakeItem::Copy)
        }

        fn paste(&self) -> Result<Self::Item, Self::Error> {
            self.check("paste")?;
            Ok(FakeItem::Paste)
        }

        fn select_all(&self) -> Result<Self::Item, Self::Error> {
            self.check("select_all")?;
            Ok(FakeItem::SelectAll)
        }

        #[cfg(target_os = "macos")]
        fn fullscreen(&self) -> Result<Self::Item, Self::Error> {
            self.check("fullscreen")?;
            Ok(FakeItem::Fullscreen)
        }

        fn minimize(&self) -> Result<Self::Item, Self::Error> {
            self.check("minimize")?;
            Ok(FakeItem::Minimize)
        }

        fn maximize(&self) -> Result<Self::Item, Self::Error> {
            self.check("maximize")?;
            Ok(FakeItem::Maximize)
        }

        fn submenu(&self, title: &str, items: &[Self::Item]) -> Result<Self::Submenu, Self::Error> {
            self.check("submenu")?;
            Ok(FakeSubmenu {
                id: None,
                title: title.to_owned(),
                items: items.to_vec(),
            })
        }

        fn submenu_with_id(
            &self,
            id: &str,
            title: &str,
            items: &[Self::Item],
        ) -> Result<Self::Submenu, Self::Error> {
            self.check("submenu_with_id")?;
            Ok(FakeSubmenu {
                id: Some(id.to_owned()),
                title: title.to_owned(),
                items: items.to_vec(),
            })
        }

        fn menu(&self, submenus: &[Self::Submenu]) -> Result<Self::Menu, Self::Error> {
            self.check("menu")?;
            Ok(submenus.to_vec())
        }
    }

    #[test]
    fn maps_edit_history_menu_ids_and_ignores_unknown_ids() {
        assert_eq!(
            map_menu_id("durio.edit.undo"),
            Some(EditHistoryAction::Undo)
        );
        assert_eq!(
            map_menu_id("durio.edit.redo"),
            Some(EditHistoryAction::Redo)
        );
        assert_eq!(map_menu_id("durio.edit.cut"), None);
        assert_eq!(map_menu_id(""), None);
    }

    #[test]
    fn dispatches_edit_history_event_only_when_main_window_is_focused() {
        let mut emitted = Vec::new();
        assert!(dispatch_menu_event(MENU_ID_UNDO, true, |name, payload| {
            emitted.push((name.to_owned(), payload))
        },));
        assert!(dispatch_menu_event(MENU_ID_REDO, true, |name, payload| {
            emitted.push((name.to_owned(), payload))
        },));
        assert_eq!(
            emitted,
            vec![
                (
                    "durio-edit-history".to_owned(),
                    EditHistoryEvent {
                        action: EditHistoryAction::Undo,
                    },
                ),
                (
                    "durio-edit-history".to_owned(),
                    EditHistoryEvent {
                        action: EditHistoryAction::Redo,
                    },
                ),
            ]
        );
        assert_eq!(
            serde_json::to_value(emitted[0].1).unwrap(),
            serde_json::json!({ "action": "undo" })
        );
        assert_eq!(
            serde_json::to_value(emitted[1].1).unwrap(),
            serde_json::json!({ "action": "redo" })
        );

        let mut blocked = Vec::new();
        assert!(!dispatch_menu_event(
            MENU_ID_UNDO,
            false,
            |name, payload| {
                blocked.push((name.to_owned(), payload));
            }
        ));
        assert!(!dispatch_menu_event("other.id", true, |name, payload| {
            blocked.push((name.to_owned(), payload));
        }));
        assert!(blocked.is_empty());
    }

    #[test]
    fn handle_event_ignores_missing_or_unfocused_main_window() {
        assert!(is_window_focused::<()>(Ok(true)));
        assert!(!is_window_focused::<()>(Ok(false)));
        assert!(!is_window_focused(Err("window closed")));
        let app = tauri::test::mock_app();
        handle_event(
            app.handle(),
            MenuEvent {
                id: tauri::menu::MenuId::new(MENU_ID_UNDO),
            },
        );
        let _main = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        handle_event(
            app.handle(),
            MenuEvent {
                id: tauri::menu::MenuId::new(MENU_ID_REDO),
            },
        );
    }

    #[test]
    fn about_metadata_copies_package_info_and_bundle_config() {
        let app = tauri::test::mock_app();
        let meta = about_metadata(app.handle());
        assert_eq!(meta.name.as_deref(), Some(app.package_info().name.as_str()));
        assert_eq!(
            meta.version.as_deref(),
            Some(app.package_info().version.to_string().as_str())
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn builds_macos_default_menu_with_custom_undo_and_redo_items() {
        let menu = build_menu(&FakeMenuFactory::default(), "durio").unwrap();
        assert_eq!(
            menu,
            vec![
                FakeSubmenu {
                    id: None,
                    title: "durio".to_owned(),
                    items: vec![
                        FakeItem::About,
                        FakeItem::Separator,
                        FakeItem::Services,
                        FakeItem::Separator,
                        FakeItem::Hide,
                        FakeItem::HideOthers,
                        FakeItem::Separator,
                        FakeItem::Quit,
                    ],
                },
                FakeSubmenu {
                    id: None,
                    title: "File".to_owned(),
                    items: vec![FakeItem::CloseWindow],
                },
                FakeSubmenu {
                    id: None,
                    title: "Edit".to_owned(),
                    items: vec![
                        FakeItem::Custom {
                            id: "durio.edit.undo".to_owned(),
                            text: "Undo".to_owned(),
                            accelerator: Some("CmdOrCtrl+Z".to_owned()),
                        },
                        FakeItem::Custom {
                            id: "durio.edit.redo".to_owned(),
                            text: "Redo".to_owned(),
                            accelerator: Some("CmdOrCtrl+Shift+Z".to_owned()),
                        },
                        FakeItem::Separator,
                        FakeItem::Cut,
                        FakeItem::Copy,
                        FakeItem::Paste,
                        FakeItem::SelectAll,
                    ],
                },
                FakeSubmenu {
                    id: None,
                    title: "View".to_owned(),
                    items: vec![FakeItem::Fullscreen],
                },
                FakeSubmenu {
                    id: Some(WINDOW_SUBMENU_ID.to_owned()),
                    title: "Window".to_owned(),
                    items: vec![
                        FakeItem::Minimize,
                        FakeItem::Maximize,
                        FakeItem::Separator,
                        FakeItem::CloseWindow,
                    ],
                },
                FakeSubmenu {
                    id: Some(HELP_SUBMENU_ID.to_owned()),
                    title: "Help".to_owned(),
                    items: vec![],
                },
            ]
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn propagates_menu_construction_errors() {
        for step in [
            "about",
            "close_window",
            "custom_item",
            "fullscreen",
            "minimize",
            "submenu",
            "submenu_with_id",
            "menu",
        ] {
            let err = build_menu(
                &FakeMenuFactory {
                    fail_on: Some(step),
                },
                "durio",
            )
            .unwrap_err();
            assert_eq!(err, step);
        }
    }
}
