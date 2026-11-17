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

// Shell (S0)：外壳文案已迁入 `resource::text::shell`；「仓库」一词仍被仓库页面包屑引用，暂留。
pub const NAV_REPO: &str = "仓库";
