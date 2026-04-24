# 首页 ADB 检测页面计划

## 目标
在首页实现一个 ADB 工具检测功能，显示当前平台信息，并检测 adb 是否已安装。

## 实现步骤

### 1. 修改 `src/app.rs` - 添加平台检测和 ADB 检测逻辑

#### 1.1 定义平台枚举
```rust
#[derive(Debug, Clone)]
enum Platform {
    Windows,
    Linux,
    Mac,
}
```

#### 1.2 添加字段到 `App` 结构体
- `platform: Platform` - 当前平台
- `adb_installed: bool` - adb 是否安装（Mac 可为 false 或可选）

#### 1.3 实现平台检测
使用 `cfg!` 宏在编译期判断平台：
```rust
fn current_platform() -> Platform {
    if cfg!(target_os = "windows") {
        Platform::Windows
    } else if cfg!(target_os = "macos") {
        Platform::Mac
    } else {
        Platform::Linux
    }
}
```

#### 1.4 实现 ADB 检测函数
- Windows: 执行 `cmd /c where adb`
- Linux: 执行 `sh -c which adb`
- Mac: 直接返回 false（不执行检测）

#### 1.5 更新 `view()` 方法
显示两行内容：
- 第一行：平台名称（Windows / Linux / Mac）
- 第二行：
  - Windows/Linux: 
    - 已安装: "adb ✓"
    - 未安装: "adb ✗"
  - Mac: "NotSupport"

### 2. 依赖说明
- 使用 `std::process::Command` 执行命令检测，无需额外依赖
- 使用 `cfg!` 宏判断平台，编译期确定

### 3. 测试验证
- 编译检查：`cargo build`
- 运行验证：`cargo run`

## 技术细节

### ADB 检测方法
```rust
fn check_adb_installed(platform: &Platform) -> bool {
    match platform {
        Platform::Windows => {
            std::process::Command::new("cmd")
                .args(["/c", "where", "adb"])
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false)
        }
        Platform::Linux => {
            std::process::Command::new("sh")
                .args(["-c", "which adb"])
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false)
        }
        Platform::Mac => false, // NotSupport
    }
}
```

### UI 设计
- 居中垂直排列
- 第一行：平台名称（如 "Windows"）
- 第二行：adb 状态（如 "adb ✓" 或 "adb ✗" 或 "NotSupport"）
- 字体大小适中，清晰易读

## 文件修改清单
1. `src/app.rs` - 添加检测逻辑和 UI
