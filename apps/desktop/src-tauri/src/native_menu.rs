//! 定制原生菜单（票 169 S5）：完整保留 Tauri 默认菜单结构与预设项，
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CustomItemSpec {
    id: &'static str,
    text: &'static str,
    accelerator: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
enum PredefinedItem {
    About,
    Separator,
    #[cfg(target_os = "macos")]
    Services,
    #[cfg(target_os = "macos")]
    Hide,
    #[cfg(target_os = "macos")]
    HideOthers,
    #[cfg(not(any(
        target_os = "linux",
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd"
    )))]
    Quit,
    CloseWindow,
    Cut,
    Copy,
    Paste,
    SelectAll,
    #[cfg(target_os = "macos")]
    Fullscreen,
    Minimize,
    Maximize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MenuItemSpec {
    Custom(CustomItemSpec),
    Predefined(PredefinedItem),
}

impl MenuItemSpec {
    const fn custom(
        id: &'static str,
        text: &'static str,
        accelerator: Option<&'static str>,
    ) -> Self {
        Self::Custom(CustomItemSpec {
            id,
            text,
            accelerator,
        })
    }

    fn into_parts(self) -> Result<CustomItemSpec, PredefinedItem> {
        match self {
            Self::Custom(custom) => Ok(custom),
            Self::Predefined(kind) => Err(kind),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SubmenuSpec {
    id: Option<&'static str>,
    title: String,
    items: Vec<MenuItemSpec>,
}

impl SubmenuSpec {
    fn new(title: impl Into<String>, items: Vec<MenuItemSpec>) -> Self {
        Self {
            id: None,
            title: title.into(),
            items,
        }
    }

    fn with_id(id: &'static str, title: impl Into<String>, items: Vec<MenuItemSpec>) -> Self {
        Self {
            id: Some(id),
            title: title.into(),
            items,
        }
    }
}

fn default_menu_spec(#[cfg(target_os = "macos")] app_name: &str) -> Vec<SubmenuSpec> {
    use MenuItemSpec::Predefined as Item;
    use PredefinedItem as Pre;

    vec![
        #[cfg(target_os = "macos")]
        SubmenuSpec::new(
            app_name,
            vec![
                Item(Pre::About),
                Item(Pre::Separator),
                Item(Pre::Services),
                Item(Pre::Separator),
                Item(Pre::Hide),
                Item(Pre::HideOthers),
                Item(Pre::Separator),
                Item(Pre::Quit),
            ],
        ),
        #[cfg(not(any(
            target_os = "linux",
            target_os = "dragonfly",
            target_os = "freebsd",
            target_os = "netbsd",
            target_os = "openbsd"
        )))]
        SubmenuSpec::new(
            "File",
            vec![
                Item(Pre::CloseWindow),
                #[cfg(not(target_os = "macos"))]
                Item(Pre::Quit),
            ],
        ),
        SubmenuSpec::new(
            "Edit",
            vec![
                MenuItemSpec::custom(MENU_ID_UNDO, "Undo", Some(ACCEL_UNDO)),
                MenuItemSpec::custom(MENU_ID_REDO, "Redo", Some(ACCEL_REDO)),
                Item(Pre::Separator),
                Item(Pre::Cut),
                Item(Pre::Copy),
                Item(Pre::Paste),
                Item(Pre::SelectAll),
            ],
        ),
        #[cfg(target_os = "macos")]
        SubmenuSpec::new("View", vec![Item(Pre::Fullscreen)]),
        SubmenuSpec::with_id(
            WINDOW_SUBMENU_ID,
            "Window",
            vec![
                Item(Pre::Minimize),
                Item(Pre::Maximize),
                #[cfg(target_os = "macos")]
                Item(Pre::Separator),
                Item(Pre::CloseWindow),
            ],
        ),
        SubmenuSpec::with_id(
            HELP_SUBMENU_ID,
            "Help",
            vec![
                #[cfg(not(target_os = "macos"))]
                Item(Pre::About),
            ],
        ),
    ]
}

type PredefinedBuilder<R> = fn(&AppHandle<R>) -> tauri::Result<PredefinedMenuItem<R>>;

struct PredefinedEntry<R: Runtime> {
    kind: PredefinedItem,
    build: PredefinedBuilder<R>,
}

fn predefined_table<R: Runtime>() -> &'static [PredefinedEntry<R>] {
    use PredefinedItem as Pre;
    &[
        PredefinedEntry {
            kind: Pre::About,
            build: |a| PredefinedMenuItem::about(a, None, Some(about_metadata(a))),
        },
        PredefinedEntry {
            kind: Pre::Separator,
            build: |a| PredefinedMenuItem::separator(a),
        },
        #[cfg(target_os = "macos")]
        PredefinedEntry {
            kind: Pre::Services,
            build: |a| PredefinedMenuItem::services(a, None),
        },
        #[cfg(target_os = "macos")]
        PredefinedEntry {
            kind: Pre::Hide,
            build: |a| PredefinedMenuItem::hide(a, None),
        },
        #[cfg(target_os = "macos")]
        PredefinedEntry {
            kind: Pre::HideOthers,
            build: |a| PredefinedMenuItem::hide_others(a, None),
        },
        #[cfg(not(any(
            target_os = "linux",
            target_os = "dragonfly",
            target_os = "freebsd",
            target_os = "netbsd",
            target_os = "openbsd"
        )))]
        PredefinedEntry {
            kind: Pre::Quit,
            build: |a| PredefinedMenuItem::quit(a, None),
        },
        PredefinedEntry {
            kind: Pre::CloseWindow,
            build: |a| PredefinedMenuItem::close_window(a, None),
        },
        PredefinedEntry {
            kind: Pre::Cut,
            build: |a| PredefinedMenuItem::cut(a, None),
        },
        PredefinedEntry {
            kind: Pre::Copy,
            build: |a| PredefinedMenuItem::copy(a, None),
        },
        PredefinedEntry {
            kind: Pre::Paste,
            build: |a| PredefinedMenuItem::paste(a, None),
        },
        PredefinedEntry {
            kind: Pre::SelectAll,
            build: |a| PredefinedMenuItem::select_all(a, None),
        },
        #[cfg(target_os = "macos")]
        PredefinedEntry {
            kind: Pre::Fullscreen,
            build: |a| PredefinedMenuItem::fullscreen(a, None),
        },
        PredefinedEntry {
            kind: Pre::Minimize,
            build: |a| PredefinedMenuItem::minimize(a, None),
        },
        PredefinedEntry {
            kind: Pre::Maximize,
            build: |a| PredefinedMenuItem::maximize(a, None),
        },
    ]
}

fn predefined_builder<R: Runtime>(kind: PredefinedItem) -> PredefinedBuilder<R> {
    let entry = &predefined_table::<R>()[kind as usize];
    debug_assert_eq!(entry.kind, kind);
    entry.build
}

fn as_menu_refs<R: Runtime, T: IsMenuItem<R>>(items: &[T]) -> Vec<&dyn IsMenuItem<R>> {
    items
        .iter()
        .map(|item| item as &dyn IsMenuItem<R>)
        .collect()
}

fn materialize_item<R: Runtime>(
    app: &AppHandle<R>,
    spec: MenuItemSpec,
) -> tauri::Result<MenuItemKind<R>> {
    spec.into_parts().map_or_else(
        |kind| predefined_builder(kind)(app).map(MenuItemKind::Predefined),
        |custom| {
            MenuItem::with_id(app, custom.id, custom.text, true, custom.accelerator)
                .map(MenuItemKind::MenuItem)
        },
    )
}

fn build_submenu<R: Runtime>(
    app: &AppHandle<R>,
    id: Option<&str>,
    title: &str,
    items: &[&dyn IsMenuItem<R>],
) -> tauri::Result<Submenu<R>> {
    if let Some(id) = id {
        return Submenu::with_id_and_items(app, id, title, true, items);
    }
    Submenu::with_items(app, title, true, items)
}

fn materialize_submenu<R: Runtime>(
    app: &AppHandle<R>,
    spec: &SubmenuSpec,
) -> tauri::Result<Submenu<R>> {
    let items = spec
        .items
        .iter()
        .copied()
        .map(|item| materialize_item(app, item))
        .collect::<tauri::Result<Vec<_>>>()?;
    build_submenu(app, spec.id, &spec.title, &as_menu_refs(&items))
}

pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let specs = default_menu_spec(
        #[cfg(target_os = "macos")]
        &app.package_info().name,
    );
    let submenus = specs
        .iter()
        .map(|spec| materialize_submenu(app, spec))
        .collect::<tauri::Result<Vec<_>>>()?;
    Menu::with_items(app, &as_menu_refs(&submenus))
}

#[cfg(test)]
mod tests {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    use tauri::Listener;

    use super::*;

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
        }));
        assert!(dispatch_menu_event(MENU_ID_REDO, true, |name, payload| {
            emitted.push((name.to_owned(), payload))
        }));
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
        let app_received = Arc::new(AtomicUsize::new(0));
        let app_counter = Arc::clone(&app_received);
        app.listen(EVENT_EDIT_HISTORY, move |_| {
            app_counter.fetch_add(1, Ordering::SeqCst);
        });

        handle_event(
            app.handle(),
            MenuEvent {
                id: tauri::menu::MenuId::new(MENU_ID_UNDO),
            },
        );
        assert_eq!(app_received.load(Ordering::SeqCst), 0);

        let main = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        let main_received = Arc::new(AtomicUsize::new(0));
        let main_counter = Arc::clone(&main_received);
        main.listen(EVENT_EDIT_HISTORY, move |_| {
            main_counter.fetch_add(1, Ordering::SeqCst);
        });

        handle_event(
            app.handle(),
            MenuEvent {
                id: tauri::menu::MenuId::new(MENU_ID_REDO),
            },
        );
        assert_eq!(app_received.load(Ordering::SeqCst), 0);
        assert_eq!(main_received.load(Ordering::SeqCst), 0);

        app.emit_to(
            "main",
            EVENT_EDIT_HISTORY,
            EditHistoryEvent {
                action: EditHistoryAction::Undo,
            },
        )
        .unwrap();
        assert_eq!(main_received.load(Ordering::SeqCst), 1);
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
        use MenuItemSpec::Predefined as Item;
        use PredefinedItem as Pre;

        let menu = default_menu_spec("durio");
        assert_eq!(
            menu,
            vec![
                SubmenuSpec::new(
                    "durio",
                    vec![
                        Item(Pre::About),
                        Item(Pre::Separator),
                        Item(Pre::Services),
                        Item(Pre::Separator),
                        Item(Pre::Hide),
                        Item(Pre::HideOthers),
                        Item(Pre::Separator),
                        Item(Pre::Quit),
                    ],
                ),
                SubmenuSpec::new("File", vec![Item(Pre::CloseWindow)]),
                SubmenuSpec::new(
                    "Edit",
                    vec![
                        MenuItemSpec::custom("durio.edit.undo", "Undo", Some("CmdOrCtrl+Z")),
                        MenuItemSpec::custom("durio.edit.redo", "Redo", Some("CmdOrCtrl+Shift+Z")),
                        Item(Pre::Separator),
                        Item(Pre::Cut),
                        Item(Pre::Copy),
                        Item(Pre::Paste),
                        Item(Pre::SelectAll),
                    ],
                ),
                SubmenuSpec::new("View", vec![Item(Pre::Fullscreen)]),
                SubmenuSpec::with_id(
                    WINDOW_SUBMENU_ID,
                    "Window",
                    vec![
                        Item(Pre::Minimize),
                        Item(Pre::Maximize),
                        Item(Pre::Separator),
                        Item(Pre::CloseWindow),
                    ],
                ),
                SubmenuSpec::with_id(HELP_SUBMENU_ID, "Help", vec![]),
            ]
        );
    }

    #[test]
    fn resolves_every_menu_item_spec_and_predefined_table_order() {
        let table = predefined_table::<tauri::test::MockRuntime>();
        for (index, entry) in table.iter().enumerate() {
            assert_eq!(entry.kind as usize, index);
        }

        let specs = default_menu_spec(
            #[cfg(target_os = "macos")]
            "durio",
        );
        let mut custom_ids = Vec::new();
        let mut predefined_count = 0usize;

        for submenu in specs {
            for item in submenu.items {
                match item.into_parts() {
                    Ok(custom) => custom_ids.push((custom.id, custom.accelerator)),
                    Err(kind) => {
                        let _builder = predefined_builder::<tauri::test::MockRuntime>(kind);
                        predefined_count += 1;
                    }
                }
            }
        }

        assert_eq!(
            custom_ids,
            vec![
                (MENU_ID_UNDO, Some(ACCEL_UNDO)),
                (MENU_ID_REDO, Some(ACCEL_REDO)),
            ]
        );
        assert!(predefined_count > 0);
    }
}
