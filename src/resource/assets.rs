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
            "icon_copy.svg" => Some(image::ICON_COPY),
            "icon_cpu.svg" => Some(image::ICON_CPU),
            "icon_disk.svg" => Some(image::ICON_DISK),
            "icon_edit.svg" => Some(image::ICON_EDIT),
            "icon_folder.svg" => Some(image::ICON_FOLDER),
            "icon_forward.svg" => Some(image::ICON_FORWARD),
            "icon_git.svg" => Some(image::ICON_GIT),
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
            _ => None,
        };
        Ok(bytes.map(Cow::Borrowed))
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}
