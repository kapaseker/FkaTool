/// 应用内图标的单一来源：枚举 → `assets/image` 内的相对路径。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Add,
    Alert,
    App,
    Back,
    CaretLeft,
    CaretRight,
    CaretDown,
    CaretUp,
    Clear,
    Close,
    InputClear,
    Copy,
    CopyPath,
    Cpu,
    Database,
    Disk,
    Edit,
    Folder,
    File,
    Flask,
    Loading,
    Upload,
    Download,
    Forward,
    Git,
    Info,
    MoreVertical,
    Permissions,
    Play,
    Phone,
    Props,
    Refresh,
    Rocket,
    Search,
    Setting,
    Shield,
    SortDown,
    SortUp,
    Stop,
    Terminal,
    Trash,
    Wifi,
    WinMinimize,
    WinMaximize,
    WinRestore,
    WinClose,
}

impl Icon {
    /// 全部变体，供图片缺失检查单测遍历。
    pub const ALL: &[Icon] = &[
        Icon::Add,
        Icon::Alert,
        Icon::App,
        Icon::Back,
        Icon::CaretLeft,
        Icon::CaretRight,
        Icon::CaretDown,
        Icon::CaretUp,
        Icon::Clear,
        Icon::Close,
        Icon::InputClear,
        Icon::Copy,
        Icon::CopyPath,
        Icon::Cpu,
        Icon::Database,
        Icon::Disk,
        Icon::Edit,
        Icon::Folder,
        Icon::File,
        Icon::Flask,
        Icon::Loading,
        Icon::Upload,
        Icon::Download,
        Icon::Forward,
        Icon::Git,
        Icon::Info,
        Icon::MoreVertical,
        Icon::Permissions,
        Icon::Play,
        Icon::Phone,
        Icon::Props,
        Icon::Refresh,
        Icon::Rocket,
        Icon::Search,
        Icon::Setting,
        Icon::Shield,
        Icon::SortDown,
        Icon::SortUp,
        Icon::Stop,
        Icon::Terminal,
        Icon::Trash,
        Icon::Wifi,
        Icon::WinMinimize,
        Icon::WinMaximize,
        Icon::WinRestore,
        Icon::WinClose,
    ];

    pub const fn path(self) -> &'static str {
        match self {
            Icon::Add => "icon_add.svg",
            Icon::Alert => "icon_alert.svg",
            Icon::App => "icon_app.svg",
            Icon::Back => "icon_back.svg",
            Icon::CaretLeft => "icon_caret-left.svg",
            Icon::CaretRight => "icon_caret-right.svg",
            Icon::CaretDown => "icon_caret-down.svg",
            Icon::CaretUp => "icon_caret-up.svg",
            Icon::Clear => "icon_clear.svg",
            Icon::Close => "icon_close.svg",
            Icon::InputClear => "icon_input_clear.svg",
            Icon::Copy => "icon_copy.svg",
            Icon::CopyPath => "icon_copy-path.svg",
            Icon::Cpu => "icon_cpu.svg",
            Icon::Database => "icon_database.svg",
            Icon::Disk => "icon_disk.svg",
            Icon::Edit => "icon_edit.svg",
            Icon::Loading => "icon_loading.svg",
            Icon::Upload => "icon_upload.svg",
            Icon::Download => "icon_download.svg",
            Icon::File => "icon_file.svg",
            Icon::Flask => "icon_flask.svg",
            Icon::Folder => "icon_folder.svg",
            Icon::Forward => "icon_forward.svg",
            Icon::Git => "icon_git.svg",
            Icon::Info => "icon_info.svg",
            Icon::MoreVertical => "icon_more-vertical.svg",
            Icon::Permissions => "icon_permissions.svg",
            Icon::Phone => "icon_phone.svg",
            Icon::Play => "icon_play.svg",
            Icon::Props => "icon_props.svg",
            Icon::Refresh => "icon_refresh.svg",
            Icon::Rocket => "icon_rocket.svg",
            Icon::Search => "icon_search.svg",
            Icon::Setting => "icon_setting.svg",
            Icon::Shield => "icon_shield.svg",
            Icon::SortDown => "icon_sort-down.svg",
            Icon::SortUp => "icon_sort-up.svg",
            Icon::Stop => "icon_stop.svg",
            Icon::Terminal => "icon_terminal.svg",
            Icon::Trash => "icon_trash.svg",
            Icon::Wifi => "icon_wifi.svg",
            Icon::WinMinimize => "icon_win_minimize.svg",
            Icon::WinMaximize => "icon_win_maximize.svg",
            Icon::WinRestore => "icon_win_restore.svg",
            Icon::WinClose => "icon_win_close.svg",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Icon;
    use std::path::Path;

    /// 图片缺失检查：每个 `Icon::path` 必须存在于 `assets/image`，测试期发现。
    #[test]
    fn every_icon_file_exists() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join("image");
        let missing: Vec<_> = Icon::ALL
            .iter()
            .map(|icon| (icon, dir.join(icon.path())))
            .filter(|(_, path)| !path.is_file())
            .map(|(icon, path)| format!("{icon:?} -> {}", path.display()))
            .collect();
        assert!(
            missing.is_empty(),
            "assets/image 缺少图标文件：\n{}",
            missing.join("\n")
        );
    }
}
