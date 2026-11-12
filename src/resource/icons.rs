/// 应用内图标的单一来源：枚举 → `assets/image` 内的相对路径。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Add,
    Alert,
    App,
    Back,
    Clear,
    Close,
    Copy,
    Cpu,
    Disk,
    Git,
    Permissions,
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
    Wifi,
}

impl Icon {
    pub const fn path(self) -> &'static str {
        match self {
            Icon::Add => "icon_add.svg",
            Icon::Alert => "icon_alert.svg",
            Icon::App => "icon_app.svg",
            Icon::Back => "icon_back.svg",
            Icon::Clear => "icon_clear.svg",
            Icon::Close => "icon_close.svg",
            Icon::Copy => "icon_copy.svg",
            Icon::Cpu => "icon_cpu.svg",
            Icon::Disk => "icon_disk.svg",
            Icon::Git => "icon_git.svg",
            Icon::Permissions => "icon_permissions.svg",
            Icon::Phone => "icon_phone.svg",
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
            Icon::Wifi => "icon_wifi.svg",
        }
    }
}
