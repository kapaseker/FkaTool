// General
// 外壳/共享组件文案（APP_TITLE/REFRESH/CLOSE/NAV_*/TOOLS_*/INSTALLED 等）
// 已迁入 `resource::text::{shell, common}`；设备页文案已迁入 `resource::text::device`。
// 以下为仍被页面引用的跨页共享条目。
pub const SAVE: &str = "保存";
pub const CANCEL: &str = "取消";
pub const EDIT: &str = "编辑";
pub const DELETE: &str = "删除";

// 工具可执行文件名：参与命令探测与执行，不随语言翻译。
pub const TOOL_ADB: &str = "adb";
pub const TOOL_KEYTOOL: &str = "keytool";
pub const TOOL_APKSIGNER: &str = "apksigner";
pub const TOOL_AAPT2: &str = "aapt2";

// 跨页共享：概览/APK 签名行、复制反馈、条目计数。
pub const SHA1_LABEL: &str = "SHA1";
pub const SHA256_LABEL: &str = "SHA256";
pub const COPIED: &str = "已复制";
pub const ITEM_COUNT: &str = "{} 项";

// Startup page 专属文案已迁入 `resource::text::startup`；以下为跨页共享条目。
pub const FIELD_NAME: &str = "名称";
pub const FIELD_DIR: &str = "目录";

// APK page 专属文案与 aapt2/dumpsys 错误已迁入 `resource::text::apk`；
// 设备页文案（含 keytool 签名与 framework-res 拉取错误）已迁入 `resource::text::device`。

// Repo page（工单 06：页面专属文案已迁入 `resource::text::repo`，此处仅留共享条目）
pub const CONFIRM_DELETE: &str = "确认";
pub const EDIT_MODE: &str = "编辑模式";

pub const TOOL_GIT: &str = "git";
