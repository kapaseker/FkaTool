use std::borrow::Cow;

use gpui_kit::gpui::{AssetSource, Result, SharedString};

use super::image;

/// `assets/image` 的字节常量经过 `build.rs` 生成为 `image::*`，这里按路径暴露给 GPUI。
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let bytes: Option<&'static [u8]> = match path {
            "app/icon_fkatool.png" => Some(image::APP_ICON_FKATOOL),
            "app/icon_fkatool_small.png" => Some(image::APP_ICON_FKATOOL_SMALL),
            // 预留的应用图标深浅两版（当前无调用点，见 docs/resource-inventory.md §5）。
            "app/icon_app.png" => Some(image::APP_ICON_APP),
            "app/icon_app_night.png" => Some(image::APP_ICON_APP_NIGHT),
            "icon_add.svg" => Some(image::ICON_ADD),
            "icon_alert.svg" => Some(image::ICON_ALERT),
            "icon_app.svg" => Some(image::ICON_APP),
            "icon_back.svg" => Some(image::ICON_BACK),
            "icon_caret-left.svg" => Some(image::ICON_CARET_LEFT),
            "icon_caret-right.svg" => Some(image::ICON_CARET_RIGHT),
            "icon_caret-down.svg" => Some(image::ICON_CARET_DOWN),
            "icon_caret-up.svg" => Some(image::ICON_CARET_UP),
            "icon_clear.svg" => Some(image::ICON_CLEAR),
            "icon_close.svg" => Some(image::ICON_CLOSE),
            "icon_input_clear.svg" => Some(image::ICON_INPUT_CLEAR),
            "icon_copy.svg" => Some(image::ICON_COPY),
            "icon_copy-path.svg" => Some(image::ICON_COPY_PATH),
            "icon_cpu.svg" => Some(image::ICON_CPU),
            "icon_database.svg" => Some(image::ICON_DATABASE),
            "icon_disk.svg" => Some(image::ICON_DISK),
            "icon_edit.svg" => Some(image::ICON_EDIT),
            "icon_folder.svg" => Some(image::ICON_FOLDER),
            "icon_file.svg" => Some(image::ICON_FILE),
            "icon_flask.svg" => Some(image::ICON_FLASK),
            "icon_loading.svg" => Some(image::ICON_LOADING),
            "icon_upload.svg" => Some(image::ICON_UPLOAD),
            "icon_download.svg" => Some(image::ICON_DOWNLOAD),
            "icon_forward.svg" => Some(image::ICON_FORWARD),
            "icon_git.svg" => Some(image::ICON_GIT),
            "icon_info.svg" => Some(image::ICON_INFO),
            "icon_more-vertical.svg" => Some(image::ICON_MORE_VERTICAL),
            "icon_permissions.svg" => Some(image::ICON_PERMISSIONS),
            "icon_phone.svg" => Some(image::ICON_PHONE),
            "icon_play.svg" => Some(image::ICON_PLAY),
            "icon_props.svg" => Some(image::ICON_PROPS),
            "icon_refresh.svg" => Some(image::ICON_REFRESH),
            "icon_rocket.svg" => Some(image::ICON_ROCKET),
            "icon_search.svg" => Some(image::ICON_SEARCH),
            "icon_setting.svg" => Some(image::ICON_SETTING),
            "icon_shield.svg" => Some(image::ICON_SHIELD),
            "icon_sort-down.svg" => Some(image::ICON_SORT_DOWN),
            "icon_sort-up.svg" => Some(image::ICON_SORT_UP),
            "icon_stop.svg" => Some(image::ICON_STOP),
            "icon_terminal.svg" => Some(image::ICON_TERMINAL),
            "icon_trash.svg" => Some(image::ICON_TRASH),
            "icon_wifi.svg" => Some(image::ICON_WIFI),
            "icon_win_minimize.svg" => Some(image::ICON_WIN_MINIMIZE),
            "icon_win_maximize.svg" => Some(image::ICON_WIN_MAXIMIZE),
            "icon_win_restore.svg" => Some(image::ICON_WIN_RESTORE),
            "icon_win_close.svg" => Some(image::ICON_WIN_CLOSE),
            _ => None,
        };
        Ok(bytes.map(Cow::Borrowed))
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::Assets;
    use crate::resource::icons::Icon;
    use gpui_kit::gpui::AssetSource;
    use std::path::Path;

    /// 资源清单一致性（工单 07）：`Assets` 的 match 分支、`Icon` 枚举与
    /// `assets/image` 目录三者必须互相覆盖——新加图标文件忘接分支、
    /// 或分支引用不存在的文件，都在 `cargo test` 期失败。
    #[test]
    fn assets_match_covers_icons_and_image_dir() {
        for icon in Icon::ALL {
            let loaded = Assets.load(icon.path()).unwrap();
            assert!(
                matches!(loaded, Some(b) if !b.is_empty()),
                "Assets 缺少图标分支或内容为空：{icon:?} -> {}",
                icon.path()
            );
        }
        for app_icon in ["app/icon_fkatool.png", "app/icon_fkatool_small.png"] {
            assert!(
                Assets.load(app_icon).unwrap().is_some(),
                "Assets 缺少应用图标分支：{app_icon}"
            );
        }
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join("image");
        let mut stack = vec![dir.clone()];
        let mut files = Vec::new();
        while let Some(d) = stack.pop() {
            for entry in std::fs::read_dir(&d).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    stack.push(path);
                } else {
                    files.push(
                        path.strip_prefix(&dir)
                            .unwrap()
                            .to_string_lossy()
                            .replace('\\', "/"),
                    );
                }
            }
        }
        for rel in &files {
            assert!(
                Assets.load(rel).unwrap().is_some(),
                "assets/image 存在文件但 Assets 无对应分支：{rel}"
            );
        }
    }
}
