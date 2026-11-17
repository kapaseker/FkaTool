// 外壳/共享组件/跨页共享文案均已迁入 `resource::text`：
// `{shell, common, startup, device, apk, repo}` 各领域枚举；SAVE/CANCEL 等
// 跨页共享通用词收在 `text::common::CommonText`。
// 本模块只保留参与命令探测与执行、不随语言翻译的可执行文件标识。
pub const TOOL_ADB: &str = "adb";
pub const TOOL_KEYTOOL: &str = "keytool";
pub const TOOL_APKSIGNER: &str = "apksigner";
pub const TOOL_AAPT2: &str = "aapt2";
pub const TOOL_GIT: &str = "git";
