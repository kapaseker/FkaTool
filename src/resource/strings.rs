// General
pub const APP_TITLE: &str = "FkaTool";
pub const BACK: &str = "返回";
pub const REFRESH: &str = "刷新";
pub const GET_DEVICE_SIGNATURE: &str = "获取设备签名";
pub const OPEN_SYSTEM_SETTINGS: &str = "打开系统设置";
pub const OPEN_DEVELOPER_OPTIONS: &str = "打开开发者选项";
pub const SEND_HOME_KEY: &str = "HOME";
pub const SEND_BACK_KEY: &str = "BACK";
pub const SAVE: &str = "保存";
pub const CANCEL: &str = "取消";
pub const EDIT: &str = "编辑";
pub const DELETE: &str = "删除";

// Home page
pub const TOOL_ADB: &str = "adb";
pub const TOOL_KEYTOOL: &str = "keytool";
pub const TOOL_APKSIGNER: &str = "apksigner";
pub const TOOL_AAPT2: &str = "aapt2";
pub const INSTALLED: &str = " ✓";
pub const NOT_INSTALLED: &str = " ✗";
pub const DEVICE_PAGE: &str = "设备";
pub const STARTUP_PAGE: &str = "启动工具";
pub const APK_PAGE: &str = "APK";

// WiFi ADB
pub const WIFI_ADB_TITLE: &str = "WiFi ADB 连接";
pub const WIFI_IP_LABEL: &str = "设备 IP";
pub const WIFI_IP_PLACEHOLDER: &str = "请输入设备 IP 地址";
pub const CONNECT: &str = "连接";
pub const CONNECTING: &str = "正在连接...";
pub const ERR_WIFI_IP_EMPTY: &str = "IP 地址不能为空";
pub const ERR_ADB_CONNECT_FAILED: &str = "ADB 连接失败";
pub const TOOLTIP_WIFI_ADB: &str = "WiFi ADB 连接";

// Device page tooltips
pub const TOOLTIP_RUNTIME_INFO: &str = "运行时信息";
pub const TOOLTIP_DISK_INFO: &str = "磁盘信息";
pub const TOOLTIP_DEVICE_PROPS: &str = "设备属性";
pub const TOOLTIP_REFRESH: &str = "刷新";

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

// Startup page (S2)
pub const LAUNCHER_LIST_TITLE: &str = "启动器列表";
pub const NO_LAUNCHERS: &str = "暂无启动器";
pub const LOADING_LAUNCHERS: &str = "正在加载启动器...";
pub const FIELD_NAME: &str = "名称";
pub const FIELD_PATH: &str = "路径";
pub const FIELD_DIR: &str = "目录";
pub const DELETE_IRREVERSIBLE: &str = "删除后不可恢复。";
pub const FILE_FILTER_HINT: &str = "文件过滤：可执行文件（*.exe）";
pub const ERR_LOAD_LAUNCHERS: &str = "加载启动器失败：{}";
pub const ERR_LAUNCH_FAILED: &str = "启动失败：{}";
pub const LAUNCHER_SAVED: &str = "已保存启动器：{}";
pub const LAUNCHER_SAVE_FAILED: &str = "保存启动器失败：{}";
pub const LAUNCHER_DELETED: &str = "已删除启动器：{}";
pub const LAUNCHER_DELETE_FAILED: &str = "删除启动器失败：{}";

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

// Disk page
pub const DISK_INFO_TITLE: &str = "磁盘信息";
pub const DISK_FILESYSTEM: &str = "文件系统";
pub const DISK_SIZE: &str = "总容量";
pub const DISK_USED: &str = "已用";
pub const DISK_AVAILABLE: &str = "可用";
pub const DISK_USE_PERCENT: &str = "使用率";
pub const DISK_MOUNTED_ON: &str = "挂载点";
pub const LOADING_DISK_INFO: &str = "正在获取磁盘信息...";
pub const NO_DISK_INFO: &str = "未获取到磁盘信息";
pub const ERR_RUN_DF_FAILED: &str = "执行 `df -h` 失败";
pub const ERR_DF_NON_ZERO: &str = "`df -h` 返回失败：{}";

// Device props
pub const DEVICE_PROPS_TITLE: &str = "设备属性（getprop）";
pub const PROP_SEARCH_PLACEHOLDER: &str = "搜索属性名...";
pub const LOADING_PROPS: &str = "正在加载设备属性...";
pub const NO_PROPS: &str = "未获取到设备属性";
pub const NO_MATCHING_PROPS: &str = "没有匹配的属性";
pub const ERR_RUN_ADB_GETPROP_FAILED: &str = "执行 `adb getprop` 失败";
pub const ERR_ADB_GETPROP_NON_ZERO: &str = "`adb getprop` 返回失败：{}";

// Device permissions
pub const TAB_PROPS: &str = "属性";
pub const TAB_PERMISSIONS: &str = "权限";
pub const PROP_KEY_LABEL: &str = "属性名";
pub const PROP_VALUE_LABEL: &str = "值";
pub const PERMISSION_NAME_LABEL: &str = "权限";
pub const PERMISSION_SEARCH_PLACEHOLDER: &str = "搜索权限名...";
pub const LOADING_PERMISSIONS: &str = "正在加载设备权限...";
pub const NO_PERMISSIONS: &str = "未获取到设备权限";
pub const NO_MATCHING_PERMISSIONS: &str = "没有匹配的权限";
pub const PERMISSION_PROTECTION_LEVEL: &str = "protectionLevel";
pub const FILTER_PROTECTION_LEVEL: &str = "保护级别过滤：";
pub const ERR_RUN_ADB_PERMISSIONS_FAILED: &str = "执行 `pm list permissions` 失败";
pub const ERR_ADB_PERMISSIONS_NON_ZERO: &str = "`pm list permissions` 返回失败：{}";
pub const ERR_OPEN_SYSTEM_SETTINGS_FAILED: &str = "打开系统设置失败";
pub const ERR_OPEN_SYSTEM_SETTINGS_NON_ZERO: &str = "打开系统设置失败：{}";
pub const ERR_OPEN_DEVELOPER_OPTIONS_FAILED: &str = "打开开发者选项失败";
pub const ERR_OPEN_DEVELOPER_OPTIONS_NON_ZERO: &str = "打开开发者选项失败：{}";

// Runtime page
pub const RUNTIME_INFO_TITLE: &str = "运行时信息";
pub const LOADING_RUNTIME_INFO: &str = "正在获取运行时信息...";
pub const NO_RUNTIME_INFO: &str = "未获取到运行时信息";
pub const CPU_USAGE_TITLE: &str = "CPU 使用率";
pub const MEM_USAGE_TITLE: &str = "内存使用率";
pub const CPU_USER_LABEL: &str = "用户";
pub const CPU_SYSTEM_LABEL: &str = "系统";
pub const CPU_IDLE_LABEL: &str = "空闲";
pub const MEM_USED_LABEL: &str = "已用";
pub const MEM_TOTAL_LABEL: &str = "总计";
pub const MEM_FREE_LABEL: &str = "空闲";
pub const ERR_RUN_TOP_FAILED: &str = "执行 `top` 失败";
pub const ERR_TOP_NON_ZERO: &str = "`top` 返回失败：{}";
pub const REFRESH_INTERVAL: &str = "刷新间隔";
pub const PROCESS_LIST_TITLE: &str = "进程列表";
pub const PROCESS_TABLE_HEADER_PID: &str = "PID";
pub const PROCESS_TABLE_HEADER_USER: &str = "USER";
pub const PROCESS_TABLE_HEADER_CPU: &str = "CPU%";
pub const PROCESS_TABLE_HEADER_MEM: &str = "MEM%";
pub const PROCESS_TABLE_HEADER_TIME: &str = "TIME";
pub const PROCESS_TABLE_HEADER_ARGS: &str = "ARGS";
pub const PROCESS_SEARCH_PLACEHOLDER: &str = "搜索 PID 或命令...";
pub const TOOLTIP_CLEAR_INPUT: &str = "清除输入";
pub const ERR_RUN_PM_LIST_FAILED: &str = "执行 `pm list packages` 失败";
pub const ERR_PM_LIST_NON_ZERO: &str = "`pm list packages` 返回失败：{}";
pub const ERR_RUN_AM_FORCE_STOP_FAILED: &str = "执行 `am force-stop` 失败";
pub const ERR_AM_FORCE_STOP_NON_ZERO: &str = "`am force-stop` 返回失败：{}";
pub const KILL_PROCESS_SUCCESS: &str = "已停止进程：{}";
pub const TOOLTIP_KILL_PROCESS: &str = "停止进程";
pub const KILL_PROCESS_FAILED: &str = "停止进程失败：{}";

// APK page
pub const APK_FILE_PLACEHOLDER: &str = "请选择 APK 文件";
pub const APK_SIGNATURE_TITLE: &str = "APK 签名信息";
pub const SELECT_APK_FILE: &str = "选择 APK 文件";
pub const FILE_FILTER_APK: &str = "APK 文件";
pub const READING_SIGNATURE: &str = "正在读取签名...";
pub const APK_PATH_LABEL: &str = "APK 路径";
pub const APK_FILTER_HINT: &str = "文件过滤：APK 文件";
pub const APK_COMPONENTS_TITLE: &str = "组件与入口";
pub const APK_PERMISSIONS_TITLE: &str = "声明权限";
pub const APK_MANIFEST_META: &str = "AndroidManifest.xml · {}";
pub const COMPONENT_COL: &str = "组件";
pub const COMPONENT_TYPE_COL: &str = "类型";
pub const COMPONENT_EXPORTED_COL: &str = "导出";
pub const PERMISSION_COL: &str = "权限";
pub const PERMISSION_STATE_COL: &str = "授予状态";
pub const COMPONENT_ENTRY_TAG: &str = "入口";
pub const EXPORTED_YES: &str = "是";
pub const EXPORTED_NO: &str = "否";
pub const GRANTED: &str = "已授予";
pub const NOT_GRANTED: &str = "未授予";
pub const NOT_INSTALLED_ON_DEVICE: &str = "未在该设备安装";
pub const NO_COMPONENTS: &str = "未声明组件";
pub const NO_DECLARED_PERMISSIONS: &str = "未声明权限";
pub const READING_MANIFEST: &str = "正在解析 AndroidManifest...";
pub const PERMISSION_GRANTED_SUMMARY: &str = "已授予 {} / {}";
pub const PERMISSION_COUNT: &str = "{} 项";
pub const NO_DEVICE_CONNECTED: &str = "未连接设备";

// APK manifest / permission errors
pub const ERR_AAPT2_NOT_FOUND: &str = "未找到 aapt2，请确认 Android build-tools 已加入 PATH";
pub const ERR_RUN_AAPT2_FAILED: &str = "执行 aapt2 失败";
pub const ERR_AAPT2_NON_ZERO: &str = "aapt2 返回失败：{}";
pub const ERR_MANIFEST_UNPARSABLE: &str = "无法解析 AndroidManifest.xml";
pub const ERR_RUN_DUMPSYS_FAILED: &str = "执行 dumpsys package 失败";
pub const ERR_DUMPSYS_NON_ZERO: &str = "dumpsys package 返回失败：{}";

// Repo page
pub const REPO_LIST_TITLE: &str = "仓库列表";
pub const NO_REPOS: &str = "暂无仓库";
pub const LOADING_REPOS: &str = "正在加载仓库...";
pub const ERR_LOAD_REPOS: &str = "加载仓库失败：{}";
pub const OPEN_DIR: &str = "打开目录";
pub const ENTER_DETAIL: &str = "进入详情";
pub const REPO_PATH_HINT: &str = "目录需为 Git 仓库根，否则保存后标记「不是仓库目录」。";
pub const DELETE_REPO_NOTE: &str = "仅删除登记项，不影响磁盘文件。";
pub const REPO_SAVED: &str = "已保存仓库：{}";
pub const REPO_SAVE_FAILED: &str = "保存仓库失败：{}";
pub const REPO_DELETED: &str = "已删除仓库：{}";
pub const REPO_DELETE_FAILED: &str = "删除仓库失败：{}";
pub const ERR_OPEN_DIR_FAILED: &str = "打开目录失败：{}";
pub const REPO_PAGE: &str = "Repo 管理";
pub const TOOL_GIT: &str = "git";
pub const ADD_REPO: &str = "添加仓库";
pub const REPO_NAME_PLACEHOLDER: &str = "请输入仓库名称";
pub const REPO_PATH_PLACEHOLDER: &str = "请选择 Git 仓库目录";
pub const SELECT_FOLDER: &str = "选择目录";
pub const NOT_REPO_DIR: &str = "不是仓库目录";
pub const CONFIRM_DELETE: &str = "确认";
pub const EDIT_MODE: &str = "编辑模式";
pub const EDIT_REPO: &str = "编辑仓库";
pub const TOOLTIP_EDIT_MODE: &str = "编辑模式";

// Repo detail page
pub const MANIFEST_CHIP: &str = "Manifest";
pub const MANIFEST_PROJECTS_TITLE: &str = "Manifest 项目";
pub const MANIFEST_META: &str = "default.xml · {} 项 · L/R/W = 本地/远端实际/Manifest 分支";
pub const MANIFEST_FILE: &str = ".repo/manifests/default.xml";
pub const NO_PROJECTS: &str = "Manifest 中没有项目";
pub const SCAN_PROGRESS: &str = "{} / {} 个项目";
pub const PROJECT_PATH: &str = "路径";
pub const PROJECT_NAME: &str = "名称";
pub const LOADING_MANIFEST: &str = "正在解析 Manifest...";
pub const LOADING_BRANCHES: &str = "正在扫描分支信息...";
pub const ERR_MANIFEST_PARSE: &str = "解析 Manifest 失败：{}";
pub const ERR_MANIFEST_LINE: &str = "default.xml 第 {} 行";
pub const NO_MANIFEST_FILE: &str = "未找到 .repo/manifests/default.xml";
pub const BRANCH_LOCAL: &str = "L";
pub const BRANCH_REMOTE_ACTUAL: &str = "R";
pub const BRANCH_REMOTE_XML: &str = "W";
pub const BRANCH_UNKNOWN: &str = "-";
pub const GIT_STATUS_TITLE: &str = "git status";
pub const GIT_STATUS_COMMAND: &str = "git status -s";
pub const GIT_STATUS_LOADING: &str = "Loading git status...";
pub const GIT_STATUS_CLEAN: &str = "Working tree clean";
pub const GIT_IGNORE_SYMLINK: &str = "忽略 symlink";
pub const ERR_RUN_GIT_STATUS: &str = "执行 `git status` 失败";
pub const ERR_GIT_STATUS_NON_ZERO: &str = "`git status` 返回失败：{}";

// Shell (S0)
pub const NAV_DEVICE: &str = "设备";
pub const NAV_STARTUP: &str = "启动";
pub const NAV_APK: &str = "APK";
pub const NAV_REPO: &str = "仓库";
pub const TOOLS_TITLE: &str = "工具可用性";
pub const TOOLS_LOADING: &str = "正在检测工具...";
pub const TOOLS_DETECTED: &str = "检测完成：";
pub const ERR_ADB_MISSING: &str = "未检测到 adb，请检查环境变量";
pub const WIP_PLACEHOLDER: &str = "该页面将在后续切片实现";
pub const TOOLTIP_MINIMIZE: &str = "最小化";
pub const TOOLTIP_MAXIMIZE: &str = "最大化";
pub const TOOLTIP_CLOSE: &str = "关闭";
pub const CLOSE: &str = "关闭";
pub const TOOLTIP_TOOL_STATUS: &str = "工具可用性";

// Device page (S1)
pub const TAB_OVERVIEW: &str = "概览";
pub const TAB_DISK: &str = "磁盘";
pub const TAB_RUNTIME: &str = "性能";
pub const DEVICE_SEARCH_PLACEHOLDER: &str = "搜索序列号或型号...";
pub const DEVICE_ONLINE_COUNT: &str = "{} 台设备在线";
pub const DEVICE_STATUS_ONLINE: &str = "在线";
pub const DEVICE_STATUS_OFFLINE: &str = "离线";
pub const DEVICE_STATUS_UNAUTHORIZED: &str = "未授权";
pub const NO_MATCHING_DEVICES: &str = "没有匹配的设备";
pub const DEVICE_INFO_TITLE: &str = "设备信息";
pub const DEVICE_INFO_META: &str = "adb shell getprop · 节选";
pub const DEVICE_INFO_TRANSPORT: &str = "传输方式";
pub const TRANSPORT_USB: &str = "USB";
pub const TRANSPORT_WIFI: &str = "WiFi (adb tcp)";
pub const SIGNATURE_EMPTY_HINT: &str = "未获取系统签名，点击右上角按钮拉取 framework-res 证书";
pub const COPY: &str = "复制";
pub const COPIED: &str = "已复制";
pub const ITEM_COUNT: &str = "{} 项";
pub const PROTECTION_ALL: &str = "全部";
pub const PACKAGES_LOADING: &str = "正在加载包列表...";
pub const NO_MATCHING_PROCESS: &str = "没有匹配的进程";
pub const KILL_CONFIRM_TITLE: &str = "结束进程";
pub const KILL_CONFIRM_MESSAGE: &str = "确定要结束该进程吗？";
pub const KILL_CONFIRM_RISK: &str = "强制结束进程可能导致系统异常。";
pub const KILL_CONFIRM_ACTION: &str = "确认结束";
pub const WIFI_HISTORY_TITLE: &str = "历史 IP";
pub const WIFI_CONNECTED: &str = "已连接：{}";
pub const CPU_TOTAL: &str = "总使用率";
pub const SECONDS: &str = "{} 秒";
pub const DISK_META: &str = "df -h · 点击表头排序";
