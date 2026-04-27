// General
pub const APP_TITLE: &str = "MeTool";
pub const BACK: &str = "返回";
pub const REFRESH: &str = "刷新";
pub const SAVE: &str = "保存";
pub const CANCEL: &str = "取消";
pub const EDIT: &str = "编辑";
pub const DELETE: &str = "删除";

// Home page
pub const ADB_INSTALLED: &str = "adb ✓";
pub const ADB_NOT_INSTALLED: &str = "adb ✗";
pub const KEYTOOL_INSTALLED: &str = "keytool ✓";
pub const KEYTOOL_NOT_INSTALLED: &str = "keytool ✗";
pub const DEVICE_PAGE: &str = "设备页";
pub const STARTUP_PAGE: &str = "启动页";

// Device page
pub const DEVICE_LABEL: &str = "设备";
pub const DEVICE_PLACEHOLDER: &str = "请选择设备";
pub const RELOAD_DEVICES: &str = "重新加载设备";
pub const LOADING_DEVICES: &str = "正在加载设备列表...";
pub const NO_CONNECTED_DEVICE: &str = "未检测到在线设备（adb devices）";
pub const SELECT_DEVICE_FIRST: &str = "请先选择设备";
pub const REFRESHING_SIGNATURE: &str = "正在获取系统签名...";
pub const SYSTEM_SIGNATURE_TITLE: &str = "系统签名（framework-res）";
pub const PULL_PATH_LABEL: &str = "拉取路径";
pub const SHA1_LABEL: &str = "SHA1";
pub const SHA256_LABEL: &str = "SHA256";

// Startup page
pub const ADD_LAUNCHER: &str = "添加启动器";
pub const EDIT_LAUNCHER: &str = "编辑启动器";
pub const LAUNCHER_NAME_PLACEHOLDER: &str = "请输入启动器名称";
pub const LAUNCHER_PATH_PLACEHOLDER: &str = "请选择或输入可执行文件路径";
pub const SELECT_FILE: &str = "选择文件";
pub const LAUNCH: &str = "启动";
pub const FILE_FILTER_EXECUTABLE: &str = "可执行文件";

// Platform errors
pub const ERR_RUN_ADB_DEVICES_FAILED: &str = "执行 `adb devices` 失败";
pub const ERR_ADB_DEVICES_NON_ZERO: &str = "`adb devices` 返回失败：{}";
pub const ERR_READ_CURRENT_DIR_FAILED: &str = "读取当前运行目录失败";
pub const ERR_CREATE_DIR_FAILED: &str = "创建目录失败：{}";
pub const ERR_PULL_FRAMEWORK_FAILED: &str = "拉取 framework-res.apk 失败（设备：{serial}）";
pub const ERR_PULL_FRAMEWORK_NON_ZERO: &str = "拉取 framework-res.apk 失败（设备：{}）：{}";
pub const ERR_RUN_KEYTOOL_FAILED: &str = "执行 keytool 失败，请确认 JDK 已安装且 `keytool` 可用";
pub const ERR_READ_SIGNATURE_FAILED: &str = "读取签名失败：{}";
pub const ERR_PARSE_SHA_FAILED: &str = "解析 SHA1/SHA256 失败";
